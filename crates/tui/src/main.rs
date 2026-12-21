mod app;
mod ui;

use app::{App, Intent};
use pluto_client::Client;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyEvent};
use std::io;
use std::time::Duration;

const POLL_INTERVAL: Duration = Duration::from_millis(50);

fn main() {
    if let Some(result) = pluto_daemon::run_if_host() {
        if let Err(error) = result {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn run() -> io::Result<()> {
    let client = pluto_backend::data_dir().and_then(Client::open)?;

    let mut terminal = match ratatui::try_init() {
        Ok(terminal) => terminal,
        Err(error) => {
            let _ = ratatui::try_restore();
            return Err(error);
        }
    };
    let result = event_loop(&mut terminal, &client);
    let restored = ratatui::try_restore();

    result?;
    restored
}

fn event_loop(terminal: &mut DefaultTerminal, handle: &Client) -> io::Result<()> {
    let mut updates = handle.subscribe();
    let initial = updates.borrow_and_update().clone();
    let mut app = App::new(initial);
    let mut notices = handle.notices();
    loop {
        while updates.has_changed().unwrap_or(false) {
            app.apply(updates.borrow_and_update().clone());
        }
        while notices.has_changed().unwrap_or(false) {
            app.set_notice(notices.borrow_and_update().clone());
        }
        if app.should_quit() {
            break;
        }
        terminal.draw(|frame| ui::render(frame, &app))?;
        if event::poll(POLL_INTERVAL)? {
            match event::read()? {
                Event::Key(key) => handle_key(&mut app, handle, key),
                Event::Resize(_, _) => {}
                _ => {}
            }
        }
    }
    Ok(())
}

fn handle_key(app: &mut App, handle: &Client, key: KeyEvent) {
    let Some(intent) = app.on_key(key) else {
        return;
    };
    match intent {
        Intent::Quit => app.quit(),
        Intent::Toggle => {
            let Some(command) = app.toggle_command() else {
                return;
            };
            if let Err(error) = handle.send(command) {
                app.fail(error.to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pluto_core::Mode;
    use ratatui::crossterm::event::{KeyCode, KeyModifiers};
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
}
