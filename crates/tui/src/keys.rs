use crate::app::App;
use pluto_client::Client;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Toggle,
    ToggleHelp,
    ToggleSettings,
    Quit,
    Detach,
}

pub fn on_key(app: &App, key: KeyEvent) -> Option<Intent> {
    if key.kind != KeyEventKind::Press {
        return None;
    }
    match key.code {
        KeyCode::Char('w' | 'W')
            if !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
        {
            Some(Intent::Detach)
        }
        KeyCode::Char('c' | 'C') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            Some(Intent::Quit)
        }
        KeyCode::Char('q' | 'Q')
            if !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
        {
            Some(Intent::Quit)
        }
        KeyCode::Char('?')
            if !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
        {
            Some(Intent::ToggleHelp)
        }
        KeyCode::Char(',')
            if !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
        {
            Some(Intent::ToggleSettings)
        }
        KeyCode::Esc if app.help_visible() => Some(Intent::ToggleHelp),
        KeyCode::Esc if app.settings_visible() => Some(Intent::ToggleSettings),
        KeyCode::Char('p' | 'P')
            if !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
        {
            Some(Intent::Toggle)
        }
        _ => None,
    }
}

pub fn handle_key(app: &mut App, handle: &Client, key: KeyEvent) {
    let Some(intent) = on_key(app, key) else {
        return;
    };
    match intent {
        Intent::Quit => app.quit(),
        Intent::Detach => match handle.detach() {
            Ok(()) => app.quit(),
            Err(error) => app.fail(error.to_string()),
        },
        Intent::ToggleHelp => app.toggle_help(),
        Intent::ToggleSettings => app.toggle_settings(),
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
mod tests;
