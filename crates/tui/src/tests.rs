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
