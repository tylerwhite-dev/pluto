use super::*;
use pluto_core::{Settings, Today};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn state(mode: Mode) -> TimerState {
    TimerState {
        phase: Phase::Work,
        mode,
        duration_seconds: 1500,
        settings: Settings::default(),
        today: Today::default(),
        remaining_seconds: 1499,
        interval: 1,
        intervals: 4,
    }
}

fn draw(app: &App) -> String {
    let backend = TestBackend::new(60, 14);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| render(frame, app)).unwrap();
    let buffer = terminal.backend().buffer();
    let area = buffer.area;
    (0..area.height)
        .map(|y| {
            (0..area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn running_timer_shows_phase_time_and_mode_without_hints() {
    let screen = draw(&App::new(Ok(state(Mode::Running))));
    assert!(screen.contains("Work"), "{screen}");
    assert!(screen.contains("24:59"), "{screen}");
    assert!(screen.contains("Running"), "{screen}");
    assert!(!screen.contains("P: Pause"), "{screen}");
    assert!(!screen.contains("Ctrl+C / Q: quit"), "{screen}");
    assert!(!screen.contains("?: hotkeys"), "{screen}");
}

#[test]
fn modes_show_status_without_key_hints() {
    let ready = draw(&App::new(Ok(state(Mode::Ready))));
    assert!(ready.contains("Ready"), "{ready}");
    assert!(!ready.contains("P: Start"), "{ready}");
    let paused = draw(&App::new(Ok(state(Mode::Paused))));
    assert!(paused.contains("Paused"), "{paused}");
    assert!(!paused.contains("P: Resume"), "{paused}");
}

#[test]
fn question_mark_shows_hotkey_help_and_hides_it_again() {
    let mut app = App::new(Ok(state(Mode::Running)));
    let screen = draw(&app);
    assert!(!screen.contains("Hotkeys"), "{screen}");
    assert!(!screen.contains("Start, pause or resume"), "{screen}");

    app.toggle_help();
    let screen = draw(&app);
    assert!(screen.contains("Hotkeys"), "{screen}");
    assert!(screen.contains("Start, pause or resume"), "{screen}");
    assert!(screen.contains("Show or hide hotkeys"), "{screen}");
    assert!(screen.contains("Open settings"), "{screen}");
    assert!(screen.contains("Quit"), "{screen}");
    assert!(screen.contains("Detach"), "{screen}");
    let lines: Vec<&str> = screen.lines().collect();
    let row = |action: &str| {
        lines
            .iter()
            .copied()
            .find(|line| line.contains(action))
            .unwrap_or_else(|| panic!("missing {action}: {screen}"))
    };
    let toggle_row = row("Start, pause or resume");
    let help_row = row("Show or hide hotkeys");
    let quit_row = row("Quit");
    let action_column = [
        toggle_row.find("Start, pause or resume"),
        help_row.find("Show or hide hotkeys"),
        quit_row.find("Quit"),
    ];
    assert_eq!(action_column[0], action_column[1], "{screen}");
    assert_eq!(action_column[1], action_column[2], "{screen}");
    let key_column = [
        toggle_row.find('P'),
        help_row.find('?'),
        quit_row.find("Ctrl+C / Q"),
    ];
    assert_eq!(key_column[0], key_column[1], "{screen}");
    assert_eq!(key_column[1], key_column[2], "{screen}");
    assert_eq!(
        key_column[2].unwrap() + "Ctrl+C / Q".len() + 2,
        action_column[2].unwrap()
    );

    app.toggle_help();
    let screen = draw(&app);
    assert!(!screen.contains("Hotkeys"), "{screen}");
    assert!(screen.contains("Running"), "{screen}");
    assert!(!screen.contains("P: Pause"), "{screen}");
}

#[test]
fn comma_opens_an_empty_settings_panel() {
    let mut app = App::new(Ok(state(Mode::Running)));
    let screen = draw(&app);
    assert!(!screen.contains("Settings"), "{screen}");

    app.toggle_settings();
    let screen = draw(&app);
    assert!(screen.contains("Settings"), "{screen}");
    assert!(!screen.contains("24:59"), "{screen}");
    assert!(!screen.contains("Hotkeys"), "{screen}");

    app.toggle_settings();
    let screen = draw(&app);
    assert!(!screen.contains("Settings"), "{screen}");
    assert!(screen.contains("24:59"), "{screen}");
}

#[test]
fn notices_are_shown_without_hiding_the_timer() {
    let mut app = App::new(Ok(state(Mode::Running)));
    app.set_notice(Some("Check durations".into()));
    let screen = draw(&app);
    assert!(screen.contains("24:59"), "{screen}");
    assert!(screen.contains("Check durations"), "{screen}");
    assert!(screen.contains("Running"), "{screen}");
    assert!(!screen.contains("P: Pause"), "{screen}");
}

#[test]
fn errors_replace_the_timer_without_key_hints() {
    let screen = draw(&App::new(Err("The timer backend has stopped".into())));
    assert!(screen.contains("Timer error"), "{screen}");
    assert!(screen.contains("The timer backend has stopped"), "{screen}");
    assert!(!screen.contains("Ctrl+C / Q: quit"), "{screen}");
    assert!(!screen.contains("24:59"), "{screen}");
}
