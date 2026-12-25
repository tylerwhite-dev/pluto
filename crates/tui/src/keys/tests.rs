use super::{Intent, on_key};
use crate::app::App;
use pluto_core::{Mode, Phase, Settings, TimerState, Today};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

fn state(mode: Mode) -> TimerState {
    TimerState {
        phase: Phase::Work,
        mode,
        duration_seconds: 1500,
        settings: Settings::default(),
        today: Today::default(),
        remaining_seconds: 1500,
        interval: 1,
        intervals: 4,
    }
}

fn app(mode: Mode) -> App {
    App::new(Ok(state(mode)))
}

#[test]
fn p_and_capital_p_toggle() {
    let app = app(Mode::Ready);
    for key in [
        KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE),
        KeyEvent::new(KeyCode::Char('P'), KeyModifiers::SHIFT),
    ] {
        assert_eq!(on_key(&app, key), Some(Intent::Toggle));
    }
}

#[test]
fn question_mark_toggles_help_and_escape_closes_it() {
    let mut app = app(Mode::Ready);
    assert!(!app.help_visible());
    let question = KeyEvent::new(KeyCode::Char('?'), KeyModifiers::SHIFT);
    assert_eq!(on_key(&app, question), Some(Intent::ToggleHelp));
    assert_eq!(
        on_key(&app, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
        None
    );
    app.toggle_help();
    assert!(app.help_visible());
    assert_eq!(
        on_key(&app, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
        Some(Intent::ToggleHelp)
    );
    app.toggle_help();
    assert!(!app.help_visible());
    app.toggle_help();
    assert_eq!(on_key(&app, question), Some(Intent::ToggleHelp));
    app.toggle_help();
    assert!(!app.help_visible());
    assert_eq!(
        on_key(
            &app,
            KeyEvent::new(KeyCode::Char('?'), KeyModifiers::CONTROL)
        ),
        None
    );
}

#[test]
fn comma_toggles_settings_and_escape_closes_it() {
    let mut app = app(Mode::Ready);
    assert!(!app.settings_visible());
    let comma = KeyEvent::new(KeyCode::Char(','), KeyModifiers::NONE);
    assert_eq!(on_key(&app, comma), Some(Intent::ToggleSettings));
    assert_eq!(
        on_key(&app, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
        None
    );
    app.toggle_settings();
    assert!(app.settings_visible());
    assert_eq!(
        on_key(&app, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
        Some(Intent::ToggleSettings)
    );
    app.toggle_settings();
    assert!(!app.settings_visible());
    app.toggle_settings();
    assert_eq!(on_key(&app, comma), Some(Intent::ToggleSettings));
    app.toggle_settings();
    assert!(!app.settings_visible());
    assert_eq!(
        on_key(
            &app,
            KeyEvent::new(KeyCode::Char(','), KeyModifiers::CONTROL)
        ),
        None
    );
}

#[test]
fn control_c_and_q_quit() {
    let app = app(Mode::Ready);
    for key in [
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE),
        KeyEvent::new(KeyCode::Char('Q'), KeyModifiers::SHIFT),
    ] {
        assert_eq!(on_key(&app, key), Some(Intent::Quit));
    }
}

#[test]
fn w_detaches_including_with_panels_open() {
    let mut app = app(Mode::Running);
    for panel in 0..3 {
        if panel == 1 {
            app.toggle_help();
        } else if panel == 2 {
            app.toggle_settings();
        }
        for key in [
            KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('W'), KeyModifiers::SHIFT),
        ] {
            assert_eq!(on_key(&app, key), Some(Intent::Detach));
        }
    }
}

#[test]
fn detach_ignores_key_release_and_repeat_in_every_timer_mode() {
    for mode in [Mode::Ready, Mode::Running, Mode::Paused] {
        let app = app(mode);
        for kind in [KeyEventKind::Release, KeyEventKind::Repeat] {
            let mut key = KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE);
            key.kind = kind;
            assert_eq!(on_key(&app, key), None);
        }
        assert_eq!(
            on_key(&app, KeyEvent::new(KeyCode::Char('w'), KeyModifiers::NONE)),
            Some(Intent::Detach)
        );
    }
}

#[test]
fn other_keys_and_releases_are_ignored() {
    let app = app(Mode::Ready);
    for key in [
        KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE),
        KeyEvent::new(KeyCode::Char(' '), KeyModifiers::NONE),
        KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL),
        KeyEvent::new(KeyCode::Char('p'), KeyModifiers::ALT),
        KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL),
        KeyEvent::new(KeyCode::Char('q'), KeyModifiers::ALT),
        KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL),
        KeyEvent::new(KeyCode::Char('w'), KeyModifiers::ALT),
        KeyEvent::new(KeyCode::Char('d'), KeyModifiers::NONE),
        KeyEvent::new(KeyCode::Char('D'), KeyModifiers::SHIFT),
    ] {
        assert_eq!(on_key(&app, key), None);
    }
    let mut release = KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE);
    release.kind = KeyEventKind::Release;
    assert_eq!(on_key(&app, release), None);
}
