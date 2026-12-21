mod app;
mod keys;
mod ui;

use app::App;
use keys::handle_key;
use pluto_client::Client;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event};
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

#[cfg(test)]
mod tests;
