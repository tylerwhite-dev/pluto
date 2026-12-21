use pluto_backend::Backend;
use pluto_client::Client;
use pluto_core::{Command, Mode, Phase, Settings, TimerState};
use std::{
    path::PathBuf,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

fn start_daemon(path: PathBuf) -> mpsc::Receiver<std::io::Result<()>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(pluto_daemon::run(path));
    });
    rx
}

fn wait_for(client: &Client, test: impl Fn(&TimerState) -> bool) -> TimerState {
    let mut updates = client.subscribe();
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let update = updates.borrow_and_update().clone();
        if let Ok(ref state) = update
            && test(state)
        {
            return state.clone();
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for state, last update: {update:?}"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn clients_share_commands_and_last_disconnect_pauses() {
    let directory = tempfile::tempdir().unwrap();
    let daemon = start_daemon(directory.path().to_owned());
    let first = Client::connect(directory.path()).unwrap();
    let second = Client::connect(directory.path()).unwrap();
    wait_for(&first, |state| state.mode == Mode::Ready);
    wait_for(&second, |state| state.mode == Mode::Ready);

    first.send(Command::Start).unwrap();
    wait_for(&first, |state| state.mode == Mode::Running);
    wait_for(&second, |state| state.mode == Mode::Running);

    second.send(Command::Pause).unwrap();
    wait_for(&first, |state| state.mode == Mode::Paused);
    wait_for(&second, |state| state.mode == Mode::Paused);

    drop(first);
    thread::sleep(Duration::from_millis(150));
    second.send(Command::Resume).unwrap();
    wait_for(&second, |state| state.mode == Mode::Running);
    assert!(daemon.recv_timeout(Duration::from_millis(100)).is_err());

    drop(second);
    daemon
        .recv_timeout(Duration::from_secs(3))
        .expect("daemon did not exit after the last client disconnected")
        .unwrap();

    let reopened = Backend::open(directory.path()).unwrap();
    let saved = reopened.handle().subscribe().borrow().clone().unwrap();
    assert_eq!(saved.mode, Mode::Paused);
    reopened.shutdown().unwrap();
}

#[test]
fn detach_keeps_timer_running_without_clients_until_a_new_connection() {
    let directory = tempfile::tempdir().unwrap();
    let daemon = start_daemon(directory.path().to_owned());
    let client = Client::connect(directory.path()).unwrap();
    wait_for(&client, |state| state.mode == Mode::Ready);
    client.send(Command::Start).unwrap();
    let running = wait_for(&client, |state| state.mode == Mode::Running);

    client.detach().unwrap();
    drop(client);
    assert!(matches!(
        daemon.recv_timeout(Duration::from_millis(1200)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));

    let reattached = Client::connect(directory.path()).unwrap();
    wait_for(&reattached, |state| {
        state.mode == Mode::Running && state.remaining_seconds < running.remaining_seconds
    });
    drop(reattached);
    daemon
        .recv_timeout(Duration::from_secs(3))
        .unwrap()
        .unwrap();

    let reopened = Backend::open(directory.path()).unwrap();
    assert_eq!(
        reopened
            .handle()
            .subscribe()
            .borrow()
            .as_ref()
            .unwrap()
            .mode,
        Mode::Paused
    );
    reopened.shutdown().unwrap();
}

#[test]
fn existing_clients_do_not_clear_detach_even_when_timer_is_idle() {
    let directory = tempfile::tempdir().unwrap();
    let daemon = start_daemon(directory.path().to_owned());
    let first = Client::connect(directory.path()).unwrap();
    let second = Client::connect(directory.path()).unwrap();
    wait_for(&first, |state| state.mode == Mode::Ready);
    wait_for(&second, |state| state.mode == Mode::Ready);

    first.detach().unwrap();
    drop(first);
    // The remaining client still controls the timer while the daemon is detached.
    second.send(Command::Start).unwrap();
    wait_for(&second, |state| state.mode == Mode::Running);
    second.send(Command::Pause).unwrap();
    wait_for(&second, |state| state.mode == Mode::Paused);
    drop(second);
    assert!(matches!(
        daemon.recv_timeout(Duration::from_millis(250)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));

    let reattached = Client::connect(directory.path()).unwrap();
    wait_for(&reattached, |state| state.mode == Mode::Paused);
    drop(reattached);
    daemon
        .recv_timeout(Duration::from_secs(3))
        .unwrap()
        .unwrap();
}

#[test]
fn new_connection_clears_detach_while_existing_clients_are_present() {
    let directory = tempfile::tempdir().unwrap();
    let daemon = start_daemon(directory.path().to_owned());
    let first = Client::connect(directory.path()).unwrap();
    let second = Client::connect(directory.path()).unwrap();
    wait_for(&first, |state| state.mode == Mode::Ready);
    wait_for(&second, |state| state.mode == Mode::Ready);
    first.detach().unwrap();

    let third = Client::connect(directory.path()).unwrap();
    wait_for(&third, |state| state.mode == Mode::Ready);
    drop(third);
    drop(first);
    drop(second);
    daemon
        .recv_timeout(Duration::from_secs(3))
        .unwrap()
        .unwrap();
}

#[test]
fn detach_preserves_ready_and_paused_timers_without_clients() {
    for mode in [Mode::Ready, Mode::Paused] {
        let directory = tempfile::tempdir().unwrap();
        let daemon = start_daemon(directory.path().to_owned());
        let client = Client::connect(directory.path()).unwrap();
        wait_for(&client, |state| state.mode == Mode::Ready);
        if mode == Mode::Paused {
            client.send(Command::Start).unwrap();
            wait_for(&client, |state| state.mode == Mode::Running);
            client.send(Command::Pause).unwrap();
        }
        let before = wait_for(&client, |state| state.mode == mode);
        client.detach().unwrap();
        drop(client);
        assert!(matches!(
            daemon.recv_timeout(Duration::from_millis(1200)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));

        let reattached = Client::connect(directory.path()).unwrap();
        let after = wait_for(&reattached, |_| true);
        assert_eq!(after, before, "detach changed a {mode:?} timer");
        drop(reattached);
        daemon
            .recv_timeout(Duration::from_secs(3))
            .unwrap()
            .unwrap();
    }
}

#[test]
fn short_and_long_breaks_continue_while_detached() {
    for (intervals, phase) in [(2, Phase::ShortBreak), (1, Phase::LongBreak)] {
        let directory = tempfile::tempdir().unwrap();
        let daemon = start_daemon(directory.path().to_owned());
        let client = Client::connect(directory.path()).unwrap();
        wait_for(&client, |state| state.mode == Mode::Ready);
        let settings = Settings {
            work: 1,
            short_break: 30,
            long_break: 30,
            intervals,
            notifications: false,
            sound: false,
            ..Settings::default()
        };
        client.send(Command::UpdateSettings(settings)).unwrap();
        wait_for(&client, |state| state.settings == settings);
        client.send(Command::Start).unwrap();
        let before = wait_for(&client, |state| state.phase == phase);
        assert_eq!(before.mode, Mode::Running);
        client.detach().unwrap();
        drop(client);
        assert!(matches!(
            daemon.recv_timeout(Duration::from_millis(1200)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));

        let reattached = Client::connect(directory.path()).unwrap();
        let after = wait_for(&reattached, |_| true);
        assert_eq!(after.phase, phase);
        assert_eq!(after.mode, Mode::Running);
        assert!(after.remaining_seconds < before.remaining_seconds);
        assert_eq!(after.today, before.today);
        drop(reattached);
        daemon
            .recv_timeout(Duration::from_secs(3))
            .unwrap()
            .unwrap();
    }
}

#[test]
fn detached_timer_finishes_work_and_break_then_waits_past_startup_grace() {
    let directory = tempfile::tempdir().unwrap();
    let daemon = start_daemon(directory.path().to_owned());
    let client = Client::connect(directory.path()).unwrap();
    wait_for(&client, |state| state.mode == Mode::Ready);
    let settings = Settings {
        work: 1,
        short_break: 1,
        auto_work: false,
        auto_break: true,
        notifications: false,
        sound: false,
        ..Settings::default()
    };
    client.send(Command::UpdateSettings(settings)).unwrap();
    wait_for(&client, |state| state.settings == settings);
    client.send(Command::Start).unwrap();
    let before = wait_for(&client, |state| state.mode == Mode::Running);
    client.detach().unwrap();
    drop(client);
    // Both phases and the five-second startup grace must elapse without a client.
    assert!(matches!(
        daemon.recv_timeout(Duration::from_millis(5300)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));

    let reattached = Client::connect(directory.path()).unwrap();
    let after = wait_for(&reattached, |_| true);
    assert_eq!(after.mode, Mode::Ready);
    assert_eq!(after.phase, Phase::Work);
    assert_eq!(after.interval, 2);
    assert_eq!(after.remaining_seconds, settings.work);
    assert_eq!(after.today.sessions, before.today.sessions + 1);
    assert_eq!(after.today.seconds, before.today.seconds + 1);
    drop(reattached);
    daemon
        .recv_timeout(Duration::from_secs(3))
        .unwrap()
        .unwrap();

    let reopened = Backend::open(directory.path()).unwrap();
    assert_eq!(
        reopened.handle().subscribe().borrow().as_ref().unwrap(),
        &after
    );
    reopened.shutdown().unwrap();
}

#[test]
fn detach_is_idempotent_and_can_be_reenabled_after_each_connection() {
    let directory = tempfile::tempdir().unwrap();
    let daemon = start_daemon(directory.path().to_owned());
    for _ in 0..3 {
        let client = Client::connect(directory.path()).unwrap();
        wait_for(&client, |state| state.mode == Mode::Ready);
        client.detach().unwrap();
        client.detach().unwrap();
        drop(client);
        assert!(matches!(
            daemon.recv_timeout(Duration::from_millis(100)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
    }
    let client = Client::connect(directory.path()).unwrap();
    wait_for(&client, |state| state.mode == Mode::Ready);
    drop(client);
    daemon
        .recv_timeout(Duration::from_secs(3))
        .unwrap()
        .unwrap();
}

#[test]
fn incomplete_or_invalid_handshakes_do_not_clear_detach() {
    use interprocess::local_socket::tokio::{Stream, prelude::*};
    use pluto_ipc::{Request, endpoint, receive, send};

    let directory = tempfile::tempdir().unwrap();
    let daemon = start_daemon(directory.path().to_owned());
    let client = Client::connect(directory.path()).unwrap();
    wait_for(&client, |state| state.mode == Mode::Ready);
    client.detach().unwrap();
    drop(client);

    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            for first_message in [None, Some(Request::Detach { id: 1 })] {
                let mut stream = Stream::connect(endpoint(directory.path()).unwrap())
                    .await
                    .unwrap();
                if let Some(message) = first_message {
                    send(&mut stream, &message).await.unwrap();
                }
                // A missing Hello times out; a Detach before Hello is rejected immediately.
                let response = tokio::time::timeout(
                    Duration::from_secs(3),
                    receive::<pluto_ipc::Response>(&mut stream),
                )
                .await
                .expect("daemon did not close the invalid connection");
                assert!(response.is_err());
            }
        });
    assert!(matches!(
        daemon.recv_timeout(Duration::from_millis(100)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
    let client = Client::connect(directory.path()).unwrap();
    wait_for(&client, |state| state.mode == Mode::Ready);
    drop(client);
    daemon
        .recv_timeout(Duration::from_secs(3))
        .unwrap()
        .unwrap();
}

#[test]
fn detach_is_scoped_to_its_data_directory() {
    let first_dir = tempfile::tempdir().unwrap();
    let second_dir = tempfile::tempdir().unwrap();
    let first_daemon = start_daemon(first_dir.path().to_owned());
    let second_daemon = start_daemon(second_dir.path().to_owned());
    let first = Client::connect(first_dir.path()).unwrap();
    let second = Client::connect(second_dir.path()).unwrap();
    wait_for(&first, |state| state.mode == Mode::Ready);
    wait_for(&second, |state| state.mode == Mode::Ready);
    first.detach().unwrap();
    drop(first);
    drop(second);
    second_daemon
        .recv_timeout(Duration::from_secs(3))
        .unwrap()
        .unwrap();
    assert!(matches!(
        first_daemon.recv_timeout(Duration::from_millis(100)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
    let first = Client::connect(first_dir.path()).unwrap();
    wait_for(&first, |state| state.mode == Mode::Ready);
    drop(first);
    first_daemon
        .recv_timeout(Duration::from_secs(3))
        .unwrap()
        .unwrap();
}

#[test]
fn detach_requires_confirmation_and_reports_timeout_or_connection_loss() {
    use interprocess::local_socket::{ListenerOptions, tokio::prelude::*};
    use pluto_core::{Phase, Today};
    use pluto_ipc::{Request, Response, endpoint, receive, send};

    for disconnect in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().to_owned();
        let (ready_tx, ready_rx) = mpsc::channel();
        let server = thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async move {
                    let listener = ListenerOptions::new()
                        .name(endpoint(&path).unwrap())
                        .create_tokio()
                        .unwrap();
                    ready_tx.send(()).unwrap();
                    let mut stream = listener.accept().await.unwrap();
                    assert!(matches!(
                        receive::<Request>(&mut stream).await.unwrap(),
                        Request::Hello
                    ));
                    send(
                        &mut stream,
                        &Response::State(TimerState {
                            phase: Phase::Work,
                            mode: Mode::Ready,
                            duration_seconds: 1500,
                            remaining_seconds: 1500,
                            interval: 1,
                            intervals: 4,
                            settings: Settings::default(),
                            today: Today::default(),
                        }),
                    )
                    .await
                    .unwrap();
                    assert!(matches!(
                        receive::<Request>(&mut stream).await.unwrap(),
                        Request::Detach { .. }
                    ));
                    if !disconnect {
                        // Keep the connection open without acknowledging detach until the client exits.
                        assert!(receive::<Request>(&mut stream).await.is_err());
                    }
                });
        });
        ready_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        let client = Client::connect(directory.path()).unwrap();
        wait_for(&client, |state| state.mode == Mode::Ready);
        let error = client.detach().unwrap_err();
        assert_eq!(
            error.kind(),
            if disconnect {
                std::io::ErrorKind::Other
            } else {
                std::io::ErrorKind::TimedOut
            }
        );
        drop(client);
        server.join().unwrap();
    }
}

#[test]
fn rejected_command_is_private_and_keeps_timer_state() {
    let directory = tempfile::tempdir().unwrap();
    let daemon = start_daemon(directory.path().to_owned());
    let first = Client::connect(directory.path()).unwrap();
    let second = Client::connect(directory.path()).unwrap();
    wait_for(&first, |state| state.mode == Mode::Ready);
    wait_for(&second, |state| state.mode == Mode::Ready);

    first.send(Command::Start).unwrap();
    wait_for(&second, |state| state.mode == Mode::Running);

    let mut notices = second.notices();
    second
        .send(Command::UpdateSettings(Settings {
            work: 0,
            ..Settings::default()
        }))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if notices.borrow_and_update().is_some() {
            break;
        }
        assert!(Instant::now() < deadline, "rejection was not delivered");
        thread::sleep(Duration::from_millis(10));
    }
    assert!(
        wait_for(&first, |state| state.mode == Mode::Running)
            .settings
            .work
            > 0
    );
    assert!(
        wait_for(&second, |state| state.mode == Mode::Running)
            .settings
            .work
            > 0
    );

    drop(first);
    drop(second);
    daemon
        .recv_timeout(Duration::from_secs(3))
        .unwrap()
        .unwrap();
}

#[test]
fn separate_data_directories_have_separate_daemons() {
    let first_dir = tempfile::tempdir().unwrap();
    let second_dir = tempfile::tempdir().unwrap();
    let first_daemon = start_daemon(first_dir.path().to_owned());
    let second_daemon = start_daemon(second_dir.path().to_owned());
    let first = Client::connect(first_dir.path()).unwrap();
    let second = Client::connect(second_dir.path()).unwrap();
    wait_for(&first, |state| state.mode == Mode::Ready);
    wait_for(&second, |state| state.mode == Mode::Ready);

    first.send(Command::Start).unwrap();
    wait_for(&first, |state| state.mode == Mode::Running);
    assert_eq!(
        wait_for(&second, |state| state.mode == Mode::Ready).mode,
        Mode::Ready
    );

    drop(first);
    first_daemon
        .recv_timeout(Duration::from_secs(3))
        .unwrap()
        .unwrap();
    assert_eq!(
        wait_for(&second, |state| state.mode == Mode::Ready).mode,
        Mode::Ready
    );
    drop(second);
    second_daemon
        .recv_timeout(Duration::from_secs(3))
        .unwrap()
        .unwrap();
}
