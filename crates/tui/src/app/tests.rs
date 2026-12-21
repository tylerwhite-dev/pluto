use super::*;
use pluto_core::{Phase, Settings, Today};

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
fn toggle_maps_modes_to_backend_commands() {
    assert!(matches!(
        app(Mode::Ready).toggle_command(),
        Some(Command::Start)
    ));
    assert!(matches!(
        app(Mode::Running).toggle_command(),
        Some(Command::Pause)
    ));
    assert!(matches!(
        app(Mode::Paused).toggle_command(),
        Some(Command::Resume)
    ));
    assert!(App::new(Err("offline".into())).toggle_command().is_none());
}

#[test]
fn help_and_settings_panels_are_mutually_exclusive() {
    let mut app = app(Mode::Ready);
    app.toggle_help();
    assert!(app.help_visible());
    app.toggle_settings();
    assert!(app.settings_visible());
    assert!(!app.help_visible());
    app.toggle_help();
    assert!(app.help_visible());
    assert!(!app.settings_visible());
}

#[test]
fn loading_is_not_an_error_and_notices_keep_the_timer() {
    let mut app = App::new(Err(pluto_core::i18n::t("status.loading").into()));
    assert!(app.state().is_none());
    assert!(app.error().is_none());
    app.apply(Ok(state(Mode::Running)));
    app.set_notice(Some("invalid settings".into()));
    assert_eq!(app.state().map(|s| s.mode), Some(Mode::Running));
    assert_eq!(app.notice(), Some("invalid settings"));
    assert!(app.error().is_none());
    app.apply(Ok(state(Mode::Paused)));
    assert!(app.notice().is_none());
}

#[test]
fn snapshots_replace_errors_and_failures_clear_state() {
    let mut app = app(Mode::Running);
    app.apply(Err("backend failed".into()));
    assert!(app.state().is_none());
    assert_eq!(app.error(), Some("backend failed"));
    app.apply(Ok(state(Mode::Paused)));
    assert_eq!(app.state().map(|s| s.mode), Some(Mode::Paused));
    assert_eq!(app.error(), None);
    app.fail("stopped".into());
    assert!(app.state().is_none());
    assert_eq!(app.error(), Some("stopped"));
}
