use pluto_core::i18n::t;
mod notifications;
mod power;
mod storage;
mod timer;

use chrono::{Local, TimeZone};
use pluto_core::{Command, Mode, TimerState, Today};
use std::{
    fs::File,
    io,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use tokio::sync::watch;

enum Request {
    Command {
        command: Command,
        reply: mpsc::SyncSender<Result<(), String>>,
    },
    Shutdown,
}

/// An in-process connection. Clones do not create another timer.
#[derive(Clone)]
pub struct Handle {
    tx: mpsc::Sender<Request>,
    updates: watch::Receiver<Result<TimerState, String>>,
}
impl Handle {
    pub fn command(&self, command: Command) -> io::Result<Result<(), String>> {
        let (reply, result) = mpsc::sync_channel(1);
        self.tx
            .send(Request::Command { command, reply })
            .map_err(|_| io::Error::other(t("error.backend_stopped")))?;
        result
            .recv()
            .map_err(|_| io::Error::other(t("error.backend_stopped")))
    }
    pub fn subscribe(&self) -> watch::Receiver<Result<TimerState, String>> {
        self.updates.clone()
    }
}

/// Owns the worker and the exclusive lock. Drop saves and stops the worker.
pub struct Backend {
    handle: Handle,
    worker: Option<thread::JoinHandle<io::Result<()>>>,
}

pub fn data_dir() -> io::Result<PathBuf> {
    if let Some(path) = std::env::var_os("PLUTO_DATA_DIR") {
        return Ok(path.into());
    }
    directories::ProjectDirs::from("", "Pluto", "Pluto")
        .map(|d| d.data_local_dir().to_owned())
        .ok_or_else(|| io::Error::other(t("error.data_directory")))
}

impl Backend {
    pub fn open(directory: impl AsRef<Path>) -> io::Result<Self> {
        std::fs::create_dir_all(directory.as_ref())?;
        let lock = File::options()
            .create(true)
            .read(true)
            .append(true)
            .open(directory.as_ref().join("timer.lock"))?;
        lock.try_lock().map_err(|error| match error {
            std::fs::TryLockError::Error(error) => error,
            std::fs::TryLockError::WouldBlock => {
                io::Error::new(io::ErrorKind::AlreadyExists, t("error.already_open"))
            }
        })?;
        let path = directory.as_ref().join("pluto.sqlite");
        let (tx, rx) = mpsc::channel();
        let (ready, start) = mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("pluto-backend".into())
            .spawn(move || {
                let _lock = lock;
                let mut engine = match Engine::open(&path) {
                    Ok(engine) => engine,
                    Err(error) => {
                        let _ = ready.send(Err(error));
                        return Ok(());
                    }
                };
                let (updates, state) = watch::channel(Ok(engine.snapshot()));
                if ready.send(Ok(state)).is_err() {
                    return Ok(());
                }
                let result: io::Result<()> = (|| {
                    let publish = |engine: &Engine| {
                        let snapshot = Ok(engine.snapshot());
                        updates.send_if_modified(|old| {
                            if *old == snapshot {
                                false
                            } else {
                                *old = snapshot;
                                true
                            }
                        });
                    };
                    loop {
                        match rx.recv_timeout(engine.next_wait()) {
                            Ok(Request::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                                break;
                            }
                            Ok(Request::Command { command, reply }) => {
                                engine.tick()?;
                                let outcome = engine.command(command);
                                publish(&engine);
                                let _ = reply.send(outcome);
                                continue;
                            }
                            Err(mpsc::RecvTimeoutError::Timeout) => engine.tick()?,
                        }
                        publish(&engine);
                    }
                    Ok(())
                })();
                if let Err(error) = &result {
                    let _ = updates.send_replace(Err(error.to_string()));
                }
                let saved = engine.stop();
                result.and(saved)
            })?;
        match start.recv() {
            Ok(Ok(updates)) => Ok(Self {
                handle: Handle { tx, updates },
                worker: Some(worker),
            }),
            Ok(Err(error)) => {
                let _ = worker.join();
                Err(error)
            }
            Err(_) => {
                let _ = worker.join();
                Err(io::Error::other(t("error.start_backend")))
            }
        }
    }

    pub fn handle(&self) -> Handle {
        self.handle.clone()
    }
    pub fn shutdown(mut self) -> io::Result<()> {
        self.finish()
    }
    fn finish(&mut self) -> io::Result<()> {
        let Some(worker) = self.worker.take() else {
            return Ok(());
        };
        let _ = self.handle.tx.send(Request::Shutdown);
        worker
            .join()
            .map_err(|_| io::Error::other(t("error.backend_panicked")))?
    }
}
impl Drop for Backend {
    fn drop(&mut self) {
        if let Err(error) = self.finish() {
            tracing::error!(%error,"Cannot save timer on exit");
        }
    }
}

struct Engine {
    timer: timer::Timer,
    db: storage::Storage,
    clock: power::Clock,
    day: String,
    stats: Today,
    checkpoint: Instant,
}
fn day() -> String {
    chrono::Local::now().date_naive().to_string()
}
impl Engine {
    fn next_wait(&self) -> Duration {
        // Recheck local time periodically even when idle, to notice clock/time-zone changes.
        let now = Local::now();
        let midnight = now
            .date_naive()
            .succ_opt()
            .and_then(|date| date.and_hms_opt(0, 0, 0))
            .and_then(|date| Local.from_local_datetime(&date).earliest())
            .and_then(|next| (next - now).to_std().ok())
            .unwrap_or(Duration::from_secs(60));
        let mut wait = midnight.min(Duration::from_secs(60));
        if let Some(update) = self.timer.next_update() {
            wait = wait.min(update);
            wait = wait.min(Duration::from_secs(5).saturating_sub(self.checkpoint.elapsed()));
        }
        wait.max(Duration::from_millis(1))
    }

    fn open(path: &Path) -> io::Result<Self> {
        let mut db = storage::Storage::open(path)?;
        let mut timer = db.load()?;
        if timer.settings.start_at_launch && timer.mode != Mode::Running {
            let command = if timer.mode == Mode::Paused {
                Command::Resume
            } else {
                Command::Start
            };
            timer.command(command).map_err(io::Error::other)?;
        }
        let day = day();
        let stats = db.stats(&day)?;
        db.save(&timer, None, &day)?;
        Ok(Self {
            timer,
            db,
            day,
            stats,
            clock: power::Clock::new(),
            checkpoint: Instant::now(),
        })
    }
    fn snapshot(&self) -> TimerState {
        self.timer.snapshot(self.stats)
    }
    fn tick(&mut self) -> io::Result<()> {
        let today = day();
        if self.day != today {
            self.stats = self.db.stats(&today)?;
            self.day = today;
        }
        let (elapsed, interrupted) = self.clock.sample();
        let change = self.timer.tick(elapsed, interrupted);
        if change.notify.is_some()
            || interrupted
            || (self.timer.mode == Mode::Running
                && self.checkpoint.elapsed() >= Duration::from_secs(5))
        {
            self.db.save(&self.timer, change.session, &self.day)?;
            self.checkpoint = Instant::now();
        }
        if let Some(duration) = change.session {
            self.stats.sessions += 1;
            self.stats.seconds += duration;
        }
        if let Some(phase) = change.notify {
            notifications::emit(phase, self.timer.settings);
        }
        Ok(())
    }
    fn command(&mut self, command: Command) -> Result<(), String> {
        let mut next = self.timer.clone();
        next.command(command)?;
        self.db
            .save(&next, None, &self.day)
            .map_err(|e| e.to_string())?;
        self.timer = next;
        Ok(())
    }
    fn stop(&mut self) -> io::Result<()> {
        // Full exit freezes every phase. No intervals elapse while no app is running.
        self.tick()?;
        if self.timer.mode == Mode::Running {
            self.timer
                .command(Command::Pause)
                .map_err(io::Error::other)?;
        }
        self.db.save(&self.timer, None, &self.day)
    }
}
