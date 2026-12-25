use super::*;
use crate::keys::parse_time;
use pluto_client::Client;
use rune::{Key, Mods};
use std::thread;
use std::time::Instant;

#[test]
fn time_entry_checks_seconds_and_limits() {
    assert_eq!(parse_time("5"), Some(5));
    assert_eq!(parse_time("2530"), Some(1530));
    assert_eq!(parse_time("18000"), Some(10800));
    for bad in ["", "0000", "1260", "18001"] {
        assert_eq!(parse_time(bad), None);
    }
}

/// Build a `Pluto` without `Pluto::new` so the test process never creates a tray.
fn test_app(client: Client) -> Pluto {
    Pluto {
        state: None,
        page: Page::Timer,
        hex: None,
        time_input: None,
        offline: false,
        settings: Settings::default(),
        backend: client,
        error: None,
        tray: None,
        window: None,
        window_size: TIMER_SIZE,
        page_resize: None,
    }
}

fn text_event(text: &str) -> KeyEvent {
    KeyEvent {
        key: Key::Text(text.to_owned()),
        mods: Mods::default(),
    }
}

fn ready_state() -> TimerState {
    TimerState {
        phase: pluto_core::Phase::Work,
        mode: Mode::Ready,
        duration_seconds: 1500,
        settings: Settings::default(),
        today: pluto_core::Today::default(),
        remaining_seconds: 1500,
        interval: 1,
        intervals: 4,
    }
}

#[test]
fn p_key_rules_match_the_tui() {
    let directory = tempfile::tempdir().unwrap();
    let client = Client::connect(directory.path()).unwrap();
    let mut app = test_app(client);
    let mut tx = Tx::default();
    app.state = Some(ready_state());

    // Letters fire only without Control or Alt, as in the TUI.
    for mods in [
        Mods {
            ctrl: true,
            ..Mods::default()
        },
        Mods {
            alt: true,
            ..Mods::default()
        },
    ] {
        assert!(!app.key(
            &KeyEvent {
                key: Key::Text("p".to_owned()),
                mods
            },
            &mut tx
        ));
        assert!(!app.offline, "Ctrl/Alt+P must not reach the backend");
    }
    // Ctrl+P arrives as Command('p') on Windows and never reaches the toggle.
    assert!(!app.key(
        &KeyEvent {
            key: Key::Command('p'),
            mods: Mods::default()
        },
        &mut tx
    ));

    // The letter only fires on the timer page.
    app.page = Page::Intervals;
    assert!(!app.key(&text_event("p"), &mut tx));
    app.page = Page::Timer;

    // While a text entry is active, p belongs to the entry, not the toggle.
    app.time_input = Some((pluto_core::Phase::Work, String::new()));
    assert!(app.key(&text_event("p"), &mut tx));
    assert_eq!(app.time_input.as_ref().unwrap().1, "");
    assert!(!app.offline, "p during time entry must not toggle");
    app.time_input = None;
    app.hex = Some(String::new());
    assert!(app.key(&text_event("p"), &mut tx));
    assert_eq!(app.hex.as_deref(), Some(""));
    assert!(!app.offline, "p during hex entry must not toggle");
    app.hex = None;

    // A plain p or P fires on the timer page and reaches the backend send.
    assert!(app.key(&text_event("p"), &mut tx));
    assert!(
        app.offline && app.error.is_some(),
        "plain p must reach the backend send"
    );
    assert!(app.key(&text_event("P"), &mut tx));
}

#[test]
fn letter_hotkeys_match_the_tui_rules() {
    let directory = tempfile::tempdir().unwrap();
    let client = Client::connect(directory.path()).unwrap();
    let mut app = test_app(client);
    let mut tx = Tx::default();

    // Letters fire only without Control or Alt, as in the TUI.
    for letter in ["q", "Q", "d", "D", "r", "R", "s", "S"] {
        for mods in [
            Mods {
                ctrl: true,
                ..Mods::default()
            },
            Mods {
                alt: true,
                ..Mods::default()
            },
        ] {
            assert!(!app.key(
                &KeyEvent {
                    key: Key::Text(letter.to_owned()),
                    mods
                },
                &mut tx
            ));
        }
    }
    assert!(!app.offline, "Ctrl/Alt+letter must not reach the backend");

    // Alt+, is ignored like Alt+letter; Ctrl+, is handled below with the comma.
    assert!(!app.key(
        &KeyEvent {
            key: Key::Text(",".to_owned()),
            mods: Mods {
                alt: true,
                ..Mods::default()
            }
        },
        &mut tx
    ));

    // Without a timer state, r and s are consumed but reach nothing.
    assert!(app.key(&text_event("r"), &mut tx));
    assert!(app.key(&text_event("s"), &mut tx));
    assert!(!app.offline, "r/s without state must not reach the backend");

    // Ctrl+P arrives as Command('p') and never quits; only Ctrl+Q does. Ctrl+C
    // and plain q are unbound in the GUI.
    assert!(!app.key(
        &KeyEvent {
            key: Key::Command('p'),
            mods: Mods::default()
        },
        &mut tx
    ));
    assert!(app.key(
        &KeyEvent {
            key: Key::Command('q'),
            mods: Mods::default()
        },
        &mut tx
    ));
    // Ctrl+W arrives as Command('w') and closes the window like the close
    // button; the test app has no tray, so this routes to quit.
    assert!(app.key(
        &KeyEvent {
            key: Key::Command('w'),
            mods: Mods::default()
        },
        &mut tx
    ));
    assert!(!app.offline, "Ctrl+W must not reach the backend");

    // Plain q is not bound in the GUI; only the modifier chords quit. Ctrl+C
    // is unbound too: detach lives in the tray menu, not on a letter key.
    app.page = Page::Intervals;
    assert!(!app.key(&text_event("q"), &mut tx));
    assert!(!app.key(&text_event("Q"), &mut tx));
    app.page = Page::Timer;
    assert!(!app.key(&text_event("d"), &mut tx));
    assert!(!app.key(&text_event("D"), &mut tx));
    assert!(!app.offline, "d must stay unbound in the GUI");

    // r and s fire on the timer page and reach the backend send, which fails
    // without a daemon.
    app.state = Some(ready_state());
    assert!(app.key(&text_event("r"), &mut tx));
    assert!(
        app.offline && app.error.is_some(),
        "r must reach the backend send"
    );
    assert!(app.key(&text_event("S"), &mut tx));

    // r and s are scoped to the timer page, like p.
    app.page = Page::Intervals;
    assert!(!app.key(&text_event("r"), &mut tx));
    assert!(!app.key(&text_event("s"), &mut tx));

    // Comma opens the settings page from any page, with or without Control:
    // Ctrl+, is the chord other programs use, and ⌘+, on macOS.
    app.page = Page::Timer;
    assert!(app.key(&text_event(","), &mut tx));
    assert!(matches!(app.page, Page::Intervals));
    assert!(app.key(&text_event(","), &mut tx));
    assert!(matches!(app.page, Page::Intervals));
    app.page = Page::Timer;
    assert!(app.key(
        &KeyEvent {
            key: Key::Command(','),
            mods: Mods::default()
        },
        &mut tx
    ));
    assert!(matches!(app.page, Page::Intervals));
    assert!(app.key(
        &KeyEvent {
            key: Key::Text(",".to_owned()),
            mods: Mods {
                ctrl: true,
                ..Mods::default()
            }
        },
        &mut tx
    ));
    assert!(matches!(app.page, Page::Intervals));
}

#[test]
fn p_toggles_the_daemon_timer_like_the_tui() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().to_owned();
    let daemon = thread::spawn(move || pluto_daemon::run(path));
    let client = Client::connect(directory.path()).unwrap();
    let mut updates = client.subscribe();
    let mut tx = Tx::default();
    let mut app = test_app(client);
    wait_mode(&mut app, &mut updates, Mode::Ready);
    let p = text_event("p");
    app.key(&p, &mut tx);
    wait_mode(&mut app, &mut updates, Mode::Running);
    app.key(&p, &mut tx);
    wait_mode(&mut app, &mut updates, Mode::Paused);
    app.key(&p, &mut tx);
    wait_mode(&mut app, &mut updates, Mode::Running);
    drop(app);
    daemon.join().unwrap().unwrap();
}

fn wait_mode(
    app: &mut Pluto,
    updates: &mut tokio::sync::watch::Receiver<Result<TimerState, String>>,
    expected: Mode,
) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while app.state.as_ref().map(|state| state.mode) != Some(expected) {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {expected:?}, current: {:?}",
            app.state.as_ref().map(|state| state.mode)
        );
        if updates.has_changed().unwrap_or(false) {
            if let Ok(state) = updates.borrow_and_update().clone() {
                app.state = Some(state);
            }
        } else {
            thread::sleep(Duration::from_millis(10));
        }
    }
}
