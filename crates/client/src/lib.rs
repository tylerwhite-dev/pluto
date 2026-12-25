use interprocess::local_socket::{ConnectOptions, Name};
use interprocess::local_socket::tokio::{Stream, prelude::*};
use pluto_core::i18n::t;
use pluto_core::{Command, TimerState};
use pluto_daemon::HOST_FLAG;
use pluto_ipc::{Request, Response, data_directory, endpoint, receive, send};
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc as sync_mpsc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use tokio::{
    sync::{mpsc, watch},
    time::{Instant, sleep, timeout},
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(1);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(2);
const WRITE_TIMEOUT: Duration = Duration::from_secs(1);
const LAUNCH_INTERVAL: Duration = Duration::from_secs(1);
const DETACH_TIMEOUT: Duration = Duration::from_secs(3);
const DAEMON_STARTUP_TIMEOUT: Duration = Duration::from_secs(5);
const DAEMON_POLL_INTERVAL: Duration = Duration::from_millis(50);

enum ClientCommand {
    Timer(Command),
    Detach(sync_mpsc::Sender<()>),
}

pub struct Client {
    commands: Option<mpsc::UnboundedSender<ClientCommand>>,
    updates: watch::Receiver<Result<TimerState, String>>,
    notices: watch::Receiver<Option<String>>,
    connected: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Client {
    pub fn open(directory: impl AsRef<Path>) -> io::Result<Self> {
        Self::start(directory.as_ref(), true)
    }

    pub fn connect(directory: impl AsRef<Path>) -> io::Result<Self> {
        Self::start(directory.as_ref(), false)
    }

    fn start(directory: &Path, autostart: bool) -> io::Result<Self> {
        let directory = data_directory(directory)?;
        if autostart {
            let _ = ensure_daemon_running(&directory);
        }
        let (commands, command_rx) = mpsc::unbounded_channel();
        let (update_tx, updates) = watch::channel(Err(t("status.loading").to_owned()));
        let (notice_tx, notices) = watch::channel(None);
        let connected = Arc::new(AtomicBool::new(false));
        let thread_connected = connected.clone();
        let thread = thread::Builder::new()
            .name("pluto-client".into())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        let _ = update_tx.send_replace(Err(error.to_string()));
                        return;
                    }
                };
                runtime.block_on(run_loop(
                    directory,
                    autostart,
                    command_rx,
                    update_tx,
                    notice_tx,
                    thread_connected,
                ));
            })?;
        Ok(Self {
            commands: Some(commands),
            updates,
            notices,
            connected,
            thread: Some(thread),
        })
    }

    pub fn send(&self, command: Command) -> io::Result<()> {
        if !self.connected.load(Ordering::Acquire) {
            return Err(io::Error::other(t("error.backend_stopped")));
        }
        self.commands
            .as_ref()
            .ok_or_else(|| io::Error::other(t("error.backend_stopped")))?
            .send(ClientCommand::Timer(command))
            .map_err(|_| io::Error::other(t("error.backend_stopped")))
    }

    pub fn detach(&self) -> io::Result<()> {
        if !self.connected.load(Ordering::Acquire) {
            return Err(io::Error::other(t("error.connection_lost")));
        }
        let (reply, confirmation) = sync_mpsc::channel();
        self.commands
            .as_ref()
            .ok_or_else(|| io::Error::other(t("error.backend_stopped")))?
            .send(ClientCommand::Detach(reply))
            .map_err(|_| io::Error::other(t("error.connection_lost")))?;
        confirmation
            .recv_timeout(DETACH_TIMEOUT)
            .map_err(|error| match error {
                sync_mpsc::RecvTimeoutError::Timeout => {
                    io::Error::new(io::ErrorKind::TimedOut, t("error.detach_timeout"))
                }
                sync_mpsc::RecvTimeoutError::Disconnected => {
                    io::Error::other(t("error.connection_lost"))
                }
            })
    }

    pub fn subscribe(&self) -> watch::Receiver<Result<TimerState, String>> {
        self.updates.clone()
    }

    pub fn notices(&self) -> watch::Receiver<Option<String>> {
        self.notices.clone()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.connected.store(false, Ordering::Release);
        self.commands.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

async fn run_loop(
    directory: PathBuf,
    autostart: bool,
    mut commands: mpsc::UnboundedReceiver<ClientCommand>,
    updates: watch::Sender<Result<TimerState, String>>,
    notices: watch::Sender<Option<String>>,
    connected: Arc<AtomicBool>,
) {
    let mut backoff = Duration::from_millis(100);
    let mut last_launch: Option<Instant> = None;

    loop {
        match connect_once(&directory).await {
            Ok((stream, initial)) => {
                connected.store(true, Ordering::Release);
                let _ = updates.send_replace(Ok(initial));
                let _ = notices.send_replace(None);
                backoff = Duration::from_millis(100);

                let lost = session(stream, &mut commands, &updates, &notices).await;
                connected.store(false, Ordering::Release);
                while commands.try_recv().is_ok() {}

                let Some(message) = lost else {
                    return;
                };
                let _ = updates.send_replace(Err(message));
            }
            Err(Failure::Unavailable(message)) => {
                let _ = updates.send_replace(Err(message));
            }
            Err(Failure::Other(error)) => {
                let _ = updates.send_replace(Err(error.to_string()));
                if autostart && last_launch.is_none_or(|last| last.elapsed() >= LAUNCH_INTERVAL) {
                    last_launch = Some(Instant::now());
                    let _ = launch(&directory);
                }
            }
        }

        if !pause(backoff, &mut commands).await {
            return;
        }
        backoff = (backoff * 2).min(Duration::from_secs(1));
    }
}

async fn pause(delay: Duration, commands: &mut mpsc::UnboundedReceiver<ClientCommand>) -> bool {
    let deadline = Instant::now() + delay;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return true;
        }
        tokio::select! {
            _ = sleep(remaining) => return true,
            command = commands.recv() => if command.is_none() {
                return false;
            },
        }
    }
}

enum Failure {
    Unavailable(String),
    Other(io::Error),
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Other(error)
    }
}

async fn connect_once(directory: &Path) -> Result<(Stream, TimerState), Failure> {
    let name = endpoint(directory)?;
    let mut stream = timeout(CONNECT_TIMEOUT, Stream::connect(name))
        .await
        .map_err(|_| {
            Failure::Other(io::Error::new(
                io::ErrorKind::TimedOut,
                t("error.connect_timeout"),
            ))
        })??;
    timeout(HANDSHAKE_TIMEOUT, send(&mut stream, &Request::Hello))
        .await
        .map_err(|_| {
            Failure::Other(io::Error::new(
                io::ErrorKind::TimedOut,
                t("error.handshake_timeout"),
            ))
        })??;
    let response = timeout(HANDSHAKE_TIMEOUT, receive::<Response>(&mut stream))
        .await
        .map_err(|_| {
            Failure::Other(io::Error::new(
                io::ErrorKind::TimedOut,
                t("error.handshake_timeout"),
            ))
        })??;
    match response {
        Response::State(state) => Ok((stream, state)),
        Response::Unavailable { message } | Response::Fatal { message } => {
            Err(Failure::Unavailable(message))
        }
        _ => Err(Failure::Other(io::Error::new(
            io::ErrorKind::InvalidData,
            t("error.unexpected_reply"),
        ))),
    }
}

async fn session(
    stream: Stream,
    commands: &mut mpsc::UnboundedReceiver<ClientCommand>,
    updates: &watch::Sender<Result<TimerState, String>>,
    notices: &watch::Sender<Option<String>>,
) -> Option<String> {
    let (mut reader, mut writer) = tokio::io::split(stream);
    let (incoming_tx, mut incoming) = mpsc::unbounded_channel();
    let reader_task = tokio::spawn(async move {
        loop {
            match receive::<Response>(&mut reader).await {
                Ok(message) => {
                    if incoming_tx.send(Ok(message)).is_err() {
                        break;
                    }
                }
                Err(error) => {
                    let _ = incoming_tx.send(Err(error.to_string()));
                    break;
                }
            }
        }
    });

    let mut next_id = 1_u64;
    let mut pending_detach: HashMap<u64, sync_mpsc::Sender<()>> = HashMap::new();
    let lost = loop {
        tokio::select! {
            message = incoming.recv() => {
                match message {
                    Some(Ok(Response::Detached { id })) => {
                        if let Some(reply) = pending_detach.remove(&id) {
                            let _ = reply.send(());
                        }
                    }
                    Some(Ok(Response::State(state))) => {
                        let _ = updates.send_replace(Ok(state));
                        let _ = notices.send_replace(None);
                    }
                    Some(Ok(Response::Rejected { message, .. })) => {
                        let _ = notices.send_replace(Some(message));
                    }
                    Some(Ok(Response::Unavailable { message }))
                    | Some(Ok(Response::Fatal { message })) => break Some(message),
                    Some(Err(message)) => break Some(message),
                    None => break Some(t("error.connection_lost").to_owned()),
                }
            }
            command = commands.recv() => {
                let Some(command) = command else { break None };
                let id = next_id;
                next_id = next_id.wrapping_add(1);
                let request = match command {
                    ClientCommand::Timer(command) => Request::Command { id, command },
                    ClientCommand::Detach(reply) => {
                        pending_detach.insert(id, reply);
                        Request::Detach { id }
                    }
                };
                let sent = timeout(WRITE_TIMEOUT, send(&mut writer, &request)).await;
                if !matches!(sent, Ok(Ok(()))) {
                    break Some(match sent {
                        Ok(Err(error)) => error.to_string(),
                        Err(_) => t("error.command_timeout").to_owned(),
                        Ok(Ok(())) => unreachable!(),
                    });
                }
            }
        }
    };
    reader_task.abort();
    lost
}

fn launch(directory: &Path) -> io::Result<()> {
    let mut command = std::process::Command::new(std::env::current_exe()?);
    command
        .arg(HOST_FLAG)
        .arg(directory)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000 | 0x00000200);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn()?;
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

fn ensure_daemon_running(directory: &Path) -> io::Result<()> {
    let name = endpoint(directory)?;
    if try_connect(&name).is_ok() {
        return Ok(());
    }
    launch(directory)?;
    let deadline = Instant::now() + DAEMON_STARTUP_TIMEOUT;
    loop {
        thread::sleep(DAEMON_POLL_INTERVAL);
        if try_connect(&name).is_ok() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                t("error.connect_timeout"),
            ));
        }
    }
}

fn try_connect(name: &Name<'static>) -> io::Result<()> {
    ConnectOptions::new()
        .name(name.clone())
        .connect_sync()
        .map(drop)
}
