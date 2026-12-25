use crate::app::{Action, Page, Pluto};
use pluto_core::Settings;
use rune::{Key, KeyEvent, Tx};

/// Normalizes a raw key event to a string name and dispatches it to the
/// matching action. Letters fire only without Control or Alt, matching the TUI
/// rules in `crates/hotkeys.md`.
pub fn on_key(app: &mut Pluto, event: &KeyEvent, tx: &mut Tx) -> bool {
    let key = match &event.key {
        Key::Escape => "escape",
        Key::Backspace => "backspace",
        Key::Enter => "enter",
        Key::Command('v') => "paste",
        Key::Command('q') => "ctrl+q",
        // Command(',') is Ctrl+, on Windows/Linux and ⌘+, on macOS, the
        // common settings chord; plain "," matches the TUI key.
        Key::Command(',') => ",",
        // Command('w') is Ctrl+W on Windows/Linux and ⌘+W on macOS:
        // the standard close-window chord.
        Key::Command('w') => "ctrl+w",
        Key::Text(value) => value.as_str(),
        _ => return false,
    };
    if let Some((phase, text)) = &mut app.time_input {
        match key {
            "escape" => app.time_input = None,
            "backspace" => {
                text.pop();
            }
            "enter" => {
                if let Some(seconds) = parse_time(text) {
                    let mut s = app.settings;
                    match phase {
                        pluto_core::Phase::Work => s.work = seconds,
                        pluto_core::Phase::ShortBreak => s.short_break = seconds,
                        pluto_core::Phase::LongBreak => s.long_break = seconds,
                    }
                    app.handle(Action::Apply(s), tx);
                }
            }
            _ if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() && text.len() < 5 => {
                text.push_str(key)
            }
            _ => {}
        }
    } else if let Some(hex) = &mut app.hex {
        match key {
            "escape" => app.hex = None,
            "backspace" => {
                hex.pop();
            }
            "paste" => {
                tx.read_clipboard(|app: &mut Pluto, content, _| {
                    if let Some(hex) = &mut app.hex {
                        let value = content.text().trim().trim_start_matches('#');
                        if value.len() == 6 && value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                            *hex = value.to_ascii_uppercase();
                        }
                    }
                });
            }
            "enter" if hex.len() == 6 => {
                if let Ok(accent) = u32::from_str_radix(hex, 16) {
                    app.handle(
                        Action::Apply(Settings {
                            accent,
                            ..app.settings
                        }),
                        tx,
                    );
                }
            }
            _ if key.len() == 1 && key.as_bytes()[0].is_ascii_hexdigit() && hex.len() < 6 => {
                hex.push_str(&key.to_uppercase())
            }
            _ => {}
        }
    } else if key == "escape" {
        app.handle(Action::Back, tx);
    } else if key == " " && app.page == Page::Timer {
        app.handle(Action::Toggle, tx);
    } else if (key == "p" || key == "P")
        && app.page == Page::Timer
        && !event.mods.ctrl
        && !event.mods.alt
    {
        // TUI rule: letters fire without Control or Alt; Ctrl+P arrives as
        // Key::Command('p') and never reaches this arm.
        app.handle(Action::Toggle, tx);
    } else if key == "ctrl+q" && !tx.key_repeat() {
        // Quit uses a modifier chord in the GUI; plain q and Ctrl+C are not
        // bound. Command('q') is Ctrl+Q on Windows/Linux and Cmd+Q on macOS.
        app.handle(Action::Quit, tx);
    } else if key == "ctrl+w" && !tx.key_repeat() {
        // Close the window like the close button: hide to tray when
        // close_to_tray is on, otherwise quit.
        app.handle(Action::Close, tx);
    } else if key == "," && !event.mods.alt && !tx.key_repeat() {
        // Plain "," matches the TUI; Ctrl+, / ⌘+, is the common settings chord.
        app.handle(Action::Settings, tx);
    } else if app.page == Page::Timer
        && !event.mods.ctrl
        && !event.mods.alt
        && !tx.key_repeat()
        && matches!(key, "r" | "R" | "s" | "S")
    {
        // Reset and skip are scoped to the timer page, like p; the backend
        // still gates Skip on breaks in release builds. Auto-repeat is
        // filtered: holding s must not skip through several phases.
        match key {
            "r" | "R" => app.handle(Action::Reset, tx),
            _ => app.handle(Action::Skip, tx),
        }
    } else {
        return false;
    }
    true
}

/// Parses a time-entry string as `MMSS` without a colon. Seconds must be
/// below 60 and the total duration must be 1 to 10800 seconds.
pub fn parse_time(text: &str) -> Option<u32> {
    let value = text.parse::<u32>().ok()?;
    let seconds = value / 100 * 60 + value % 100;
    (value % 100 < 60 && (1..=10800).contains(&seconds)).then_some(seconds)
}
