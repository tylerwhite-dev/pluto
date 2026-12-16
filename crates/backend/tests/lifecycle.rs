use flowster_backend::Backend;
use flowster_core::{Command, Mode, Phase, Settings};
use std::time::{Duration, Instant};

fn wait(
    handle: &flowster_backend::Handle,
    test: impl Fn(&flowster_core::TimerState) -> bool,
) -> flowster_core::TimerState {
    let updates = handle.subscribe();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let snapshot = updates.borrow().clone().unwrap();
        if test(&snapshot) {
            return snapshot;
        }
        assert!(
            Instant::now() < deadline,
            "Timed out, last state {snapshot:?}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn exit_freezes_work_and_releases_lock() {
    let dir = tempfile::tempdir().unwrap();
    let backend = Backend::open(dir.path()).unwrap();
    let handle = backend.handle();
    assert!(
        matches!(Backend::open(dir.path()),Err(e) if e.kind()==std::io::ErrorKind::AlreadyExists)
    );
    let settings = Settings {
        work: 30,
        notifications: false,
        sound: false,
        ..Default::default()
    };
    handle.send(Command::UpdateSettings(settings)).unwrap();
    wait(&handle, |s| s.settings == settings);
    handle.send(Command::Start).unwrap();
    let running = wait(&handle, |s| s.remaining_seconds < 30);
    assert_eq!(running.mode, Mode::Running);
    backend.shutdown().unwrap();
    let stopped = Backend::open(dir.path()).unwrap();
    let saved = stopped.handle().subscribe().borrow().clone().unwrap();
    assert_eq!(saved.mode, Mode::Paused);
    assert_eq!(saved.remaining_seconds, running.remaining_seconds);
    assert_eq!(saved.settings, settings);
    stopped.shutdown().unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    let reopened = Backend::open(dir.path()).unwrap();
    assert_eq!(
        reopened
            .handle()
            .subscribe()
            .borrow()
            .as_ref()
            .unwrap()
            .remaining_seconds,
        saved.remaining_seconds
    );
    // Drop also stops the worker when the GUI cannot finish startup.
    drop(reopened);
    assert!(Backend::open(dir.path()).is_ok());
}

#[test]
#[cfg(debug_assertions)]
fn debug_skips_advance_intervals_without_recording_work() {
    let dir = tempfile::tempdir().unwrap();
    let backend = Backend::open(dir.path()).unwrap();
    let h = backend.handle();
    let settings = Settings {
        notifications: false,
        sound: false,
        ..Default::default()
    };
    h.send(Command::UpdateSettings(settings)).unwrap();
    wait(&h, |s| s.settings == settings);
    h.send(Command::Start).unwrap();
    wait(&h, |s| s.mode == Mode::Running);
    h.send(Command::Skip).unwrap();
    let rest = wait(&h, |s| s.phase == Phase::ShortBreak);
    assert_eq!(rest.interval, 1);
    h.send(Command::Skip).unwrap();
    let next = wait(&h, |s| s.phase == Phase::Work);
    assert_eq!(next.interval, 2);
    assert_eq!(next.remaining_seconds, settings.work);
    assert_eq!(next.today.sessions, 0);
    assert_eq!(next.today.seconds, 0);
    backend.shutdown().unwrap();
    let reopened = Backend::open(dir.path()).unwrap();
    let saved = reopened.handle().subscribe().borrow().clone().unwrap();
    assert_eq!(saved.interval, 2);
    assert_eq!(saved.today, next.today);
}

#[test]
fn completed_session_persists_and_break_freezes_on_exit() {
    let dir = tempfile::tempdir().unwrap();
    let backend = Backend::open(dir.path()).unwrap();
    let h = backend.handle();
    let settings = Settings {
        work: 1,
        short_break: 20,
        notifications: false,
        sound: false,
        ..Default::default()
    };
    h.send(Command::UpdateSettings(settings)).unwrap();
    wait(&h, |s| s.settings == settings);
    h.send(Command::Start).unwrap();
    let rest = wait(&h, |s| s.phase == Phase::ShortBreak);
    assert_eq!(rest.today.sessions, 1);
    assert_eq!(rest.today.seconds, 1);
    backend.shutdown().unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    let backend = Backend::open(dir.path()).unwrap();
    let saved = backend.handle().subscribe().borrow().clone().unwrap();
    assert_eq!(saved.phase, Phase::ShortBreak);
    assert_eq!(saved.mode, Mode::Paused);
    assert_eq!(saved.remaining_seconds, rest.remaining_seconds);
    assert_eq!(saved.today, rest.today);
}
