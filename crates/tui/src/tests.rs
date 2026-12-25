use super::*;
use crate::keys::handle_key;
use pluto_core::Mode;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::thread;
use std::time::Instant;

fn wait_for(app: &mut App, handle: &Client, expected: Mode) {
    let mut updates = handle.subscribe();
    app.apply(updates.borrow_and_update().clone());
    let deadline = Instant::now() + Duration::from_secs(3);
    while app.state().map(|state| state.mode) != Some(expected) {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {expected:?}, current state: {:?}, error: {:?}",
            app.state().map(|state| state.mode),
            app.error()
        );
        if updates.has_changed().unwrap_or(false) {
            app.apply(updates.borrow_and_update().clone());
        } else {
            thread::sleep(Duration::from_millis(10));
        }
    }
}

#[test]
fn w_closes_tui_after_confirmation_and_new_client_can_stop_daemon() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().to_owned();
    let daemon = thread::spawn(move || pluto_daemon::run(path));
    let client = Client::connect(directory.path()).unwrap();
    let mut app = App::new(Err("Loading".into()));
    wait_for(&mut app, &client, Mode::Ready);
    handle_key(
        &mut app,
        &client,
        KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE),
    );
    assert!(app.should_quit());
    drop(client);

    let reattached = Client::connect(directory.path()).unwrap();
    wait_for(&mut app, &reattached, Mode::Ready);
    drop(reattached);
    daemon.join().unwrap().unwrap();
}

#[test]
fn failed_detach_keeps_tui_open_and_shows_error() {
    let directory = tempfile::tempdir().unwrap();
    let client = Client::connect(directory.path()).unwrap();
    let mut app = App::new(Err("Loading".into()));
    handle_key(
        &mut app,
        &client,
        KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE),
    );
    assert!(!app.should_quit());
    assert!(app.error().is_some());
    handle_key(
        &mut app,
        &client,
        KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE),
    );
    assert!(
        app.should_quit(),
        "Quit must still work after a failed detach"
    );
}

#[test]
fn quit_closes_only_its_client_and_preserves_daemon_detach_mode() {
    for detached in [false, true] {
        for key in [
            KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        ] {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().to_owned();
            let (finished, daemon) = std::sync::mpsc::channel();
            let server = thread::spawn(move || finished.send(pluto_daemon::run(path)).unwrap());
            let observer = Client::connect(directory.path()).unwrap();
            let client = Client::connect(directory.path()).unwrap();
            let mut observer_app = App::new(Err("Loading".into()));
            let mut app = App::new(Err("Loading".into()));
            wait_for(&mut observer_app, &observer, Mode::Ready);
            wait_for(&mut app, &client, Mode::Ready);
            if detached {
                observer.detach().unwrap();
            }
            handle_key(&mut app, &client, key);
            assert!(app.should_quit());
            drop(client);
            assert!(
                matches!(
                    daemon.recv_timeout(Duration::from_millis(100)),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                ),
                "Quit stopped the daemon while another client was connected"
            );
            drop(observer);
            if detached {
                assert!(
                    matches!(
                        daemon.recv_timeout(Duration::from_millis(100)),
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                    ),
                    "Quit cleared detach mode"
                );
                let reattached = Client::connect(directory.path()).unwrap();
                wait_for(&mut observer_app, &reattached, Mode::Ready);
                drop(reattached);
            }
            daemon
                .recv_timeout(Duration::from_secs(3))
                .unwrap()
                .unwrap();
            server.join().unwrap();
        }
    }
}

#[test]
fn p_drives_the_daemon_and_last_client_exit_saves_paused() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().to_owned();
    let daemon = thread::spawn(move || pluto_daemon::run(path));
    let client = Client::connect(directory.path()).unwrap();
    let mut updates = client.subscribe();
    let mut app = App::new(updates.borrow_and_update().clone());
    wait_for(&mut app, &client, Mode::Ready);

    let p = || KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE);
    handle_key(&mut app, &client, p());
    wait_for(&mut app, &client, Mode::Running);
    handle_key(&mut app, &client, p());
    wait_for(&mut app, &client, Mode::Paused);
    handle_key(&mut app, &client, p());
    wait_for(&mut app, &client, Mode::Running);
    drop(client);
    daemon.join().unwrap().unwrap();

    let reopened = pluto_backend::Backend::open(directory.path()).unwrap();
    let mut updates = reopened.handle().subscribe();
    let saved = updates.borrow_and_update().clone().unwrap();
    assert_eq!(saved.mode, Mode::Paused);
    assert!(saved.remaining_seconds <= saved.duration_seconds);
    reopened.shutdown().unwrap();
}
