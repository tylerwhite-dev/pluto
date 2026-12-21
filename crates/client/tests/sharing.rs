use pluto_backend::Backend;
use pluto_client::Client;
use pluto_core::{Command, Mode, Settings, TimerState};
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
