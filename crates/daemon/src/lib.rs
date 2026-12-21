use interprocess::local_socket::{
    ListenerOptions,
    tokio::{Listener, Stream, prelude::*},
};
use pluto_backend::Backend;
use pluto_core::Command;
use pluto_ipc::{Request, Response, endpoint, receive, send};
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::AsyncWriteExt,
    sync::{mpsc, watch},
    time::{sleep, timeout},
};

pub const HOST_FLAG: &str = "--pluto-daemon";
const STARTUP_GRACE: Duration = Duration::from_secs(5);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(2);
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);
const ERROR_REPORT_TIME: Duration = Duration::from_secs(2);

pub fn run(directory: impl AsRef<Path>) -> io::Result<()> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(serve(directory.as_ref().to_owned()))
}

pub fn run_if_host() -> Option<io::Result<()>> {
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == HOST_FLAG {
            let directory = match args.next() {
                Some(path) => Ok(PathBuf::from(path)),
                None => pluto_backend::data_dir(),
            };
            return Some(directory.and_then(run));
        }
    }
    None
}

enum Event {
    Register {
        id: u64,
        outbound: mpsc::UnboundedSender<Response>,
    },
    Command {
        id: u64,
        command_id: u64,
        command: Command,
    },
    Disconnected(u64),
    Detach {
        id: u64,
        request_id: u64,
    },
}

async fn serve(directory: PathBuf) -> io::Result<()> {
    let listener = ListenerOptions::new()
        .name(endpoint(&directory)?)
        .create_tokio()?;
    let backend = match Backend::open(&directory) {
        Ok(backend) => backend,
        Err(error) => {
            report_unavailable(listener, error.to_string()).await;
            return Ok(());
        }
    };
    let handle = backend.handle();
    let updates = handle.subscribe();
    let (events_tx, mut events_rx) = mpsc::unbounded_channel();
    let mut clients = HashMap::new();
    let mut seen_client = false;
    let mut detached = false;
    let mut next_id = 0_u64;
    let grace = sleep(STARTUP_GRACE);
    tokio::pin!(grace);

    loop {
        tokio::select! {
            accepted = listener.accept() => {
                let stream = accepted?;
                next_id = next_id.wrapping_add(1);
                tokio::spawn(handle_connection(
                    next_id,
                    stream,
                    events_tx.clone(),
                    updates.clone(),
                ));
            }
            event = events_rx.recv() => {
                let Some(event) = event else { break };
                match event {
                    Event::Register { id, outbound } => {
                        clients.insert(id, outbound);
                        seen_client = true;
                        detached = false;
                    }
                    Event::Command { id, command_id, command } => {
                        if !clients.contains_key(&id) {
                            continue;
                        }
                        match handle.command(command) {
                            Ok(Ok(())) => {}
                            Ok(Err(message)) => {
                                if let Some(outbound) = clients.get(&id) {
                                    let _ = outbound.send(Response::Rejected {
                                        id: command_id,
                                        message,
                                    });
                                }
                            }
                            Err(error) => {
                                let message = error.to_string();
                                for outbound in clients.values() {
                                    let _ = outbound.send(Response::Fatal {
                                        message: message.clone(),
                                    });
                                }
                            }
                        }
                    }
                    Event::Detach { id, request_id } => {
                        if let Some(outbound) = clients.get(&id) {
                            detached = true;
                            let _ = outbound.send(Response::Detached { id: request_id });
                        }
                    }
                    Event::Disconnected(id) => {
                        let removed = clients.remove(&id).is_some();
                        if removed && clients.is_empty() && !detached {
                            break;
                        }
                    }
                }
            }
            _ = &mut grace, if !seen_client => break,
        }
    }

    drop(clients);
    let saved = backend.shutdown();
    drop(listener);
    saved
}

async fn report_unavailable(listener: Listener, message: String) {
    let deadline = sleep(ERROR_REPORT_TIME);
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            _ = &mut deadline => break,
            accepted = listener.accept() => {
                let Ok(mut stream) = accepted else { continue };
                let message = message.clone();
                tokio::spawn(async move {
                    let hello = timeout(
                        HANDSHAKE_TIMEOUT,
                        receive::<Request>(&mut stream),
                    ).await;
                    if matches!(hello, Ok(Ok(Request::Hello))) {
                        let _ = timeout(
                            WRITE_TIMEOUT,
                            send(&mut stream, &Response::Unavailable { message }),
                        ).await;
                    }
                });
            }
        }
    }
}

async fn handle_connection(
    client_id: u64,
    mut stream: Stream,
    events: mpsc::UnboundedSender<Event>,
    mut updates: watch::Receiver<Result<pluto_core::TimerState, String>>,
) {
    let hello = timeout(HANDSHAKE_TIMEOUT, receive::<Request>(&mut stream)).await;
    if !matches!(hello, Ok(Ok(Request::Hello))) {
        return;
    }
    let (mut reader, mut writer) = tokio::io::split(stream);
    let (outbound_tx, mut outbound_rx) = mpsc::unbounded_channel::<Response>();
    if events
        .send(Event::Register {
            id: client_id,
            outbound: outbound_tx,
        })
        .is_err()
    {
        return;
    }
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let shutdown_tx = Arc::new(shutdown_tx);

    let reader_events = events.clone();
    let reader_shutdown = shutdown_rx.clone();
    let reader_signal = shutdown_tx.clone();
    let reader_task = tokio::spawn(async move {
        let mut shutdown = reader_shutdown;
        loop {
            tokio::select! {
                changed = shutdown.changed() => {
                    if changed.is_err() || *shutdown.borrow() {
                        break;
                    }
                }
                message = receive::<Request>(&mut reader) => {
                    match message {
                        Ok(Request::Detach { id }) => {
                            if reader_events.send(Event::Detach {
                                id: client_id,
                                request_id: id,
                            }).is_err() {
                                break;
                            }
                        }
                        Ok(Request::Command { id, command }) => {
                            if reader_events
                                .send(Event::Command {
                                    id: client_id,
                                    command_id: id,
                                    command,
                                })
                                .is_err()
                            {
                                break;
                            }
                        }
                        _ => break,
                    }
                }
            }
        }
        let _ = reader_signal.send(true);
        let _ = reader_events.send(Event::Disconnected(client_id));
    });

    let initial = updates.borrow_and_update().clone();
    let write_failed = match initial {
        Ok(state) => write_response(&mut writer, &Response::State(state))
            .await
            .is_err(),
        Err(message) => {
            let _ = write_response(&mut writer, &Response::Fatal { message }).await;
            true
        }
    };

    let mut shutdown = shutdown_rx;
    if !write_failed {
        loop {
            tokio::select! {
                changed = shutdown.changed() => {
                    if changed.is_err() || *shutdown.borrow() {
                        break;
                    }
                }
                changed = updates.changed() => {
                    if changed.is_err() {
                        break;
                    }
                    let update = updates.borrow_and_update().clone();
                    let message = match update {
                        Ok(state) => Response::State(state),
                        Err(message) => {
                            let _ = write_response(
                                &mut writer,
                                &Response::Fatal { message },
                            ).await;
                            break;
                        }
                    };
                    if write_response(&mut writer, &message).await.is_err() {
                        break;
                    }
                }
                message = outbound_rx.recv() => {
                    let Some(message) = message else { break };
                    if write_response(&mut writer, &message).await.is_err() {
                        break;
                    }
                }
            }
        }
    }

    let _ = shutdown_tx.send(true);
    let _ = events.send(Event::Disconnected(client_id));
    let _ = reader_task.await;
}

async fn write_response(
    writer: &mut (impl AsyncWriteExt + Unpin),
    message: &Response,
) -> io::Result<()> {
    match timeout(WRITE_TIMEOUT, send(writer, message)).await {
        Ok(result) => result,
        Err(_) => Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "Timed out writing to a client",
        )),
    }
}
