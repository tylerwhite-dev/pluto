use crate::app::App;
use pluto_core::i18n::{t, text};
use pluto_core::{Mode, Phase, TimerState};
use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph, Wrap};

const CARD_WIDTH: u16 = 42;
const CARD_HEIGHT: u16 = 11;

pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let card = centered(area, CARD_WIDTH, CARD_HEIGHT);
    let lines = if let Some(error) = app.error() {
        error_lines(error)
    } else if let Some(state) = app.state() {
        let mut lines = timer_lines(state);
        if let Some(notice) = app.notice() {
            lines.insert(
                lines.len() - 1,
                Line::from(Span::styled(
                    notice.to_owned(),
                    Style::default().fg(Color::Yellow),
                )),
            );
        }
        lines
    } else {
        vec![
            Line::default(),
            Line::from(t("status.loading")),
            Line::default(),
            Line::from(t("tui.quit_hint")),
        ]
    };
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::DarkGray));
    let paragraph = Paragraph::new(lines)
        .block(block)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, card);
}

fn timer_lines(state: &TimerState) -> Vec<Line<'static>> {
    let phase_key = match state.phase {
        Phase::Work => "phase.work",
        Phase::ShortBreak => "phase.short_break",
        Phase::LongBreak => "phase.long_break",
    };
    let status_key = match state.mode {
        Mode::Ready => "status.ready",
        Mode::Running => "status.running",
        Mode::Paused => "status.paused",
    };
    let action_key = match state.mode {
        Mode::Ready => "action.start",
        Mode::Running => "action.pause",
        Mode::Paused => "action.resume",
    };
    let time = format!(
        "{:02}:{:02}",
        state.remaining_seconds / 60,
        state.remaining_seconds % 60
    );
    let toggle_hint = text("tui.toggle_hint", &[("action", t(action_key).to_string())]);
    vec![
        Line::default(),
        Line::from(Span::styled(
            t(phase_key),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )),
        Line::default(),
        Line::from(Span::styled(
            time,
            Style::default().add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            t(status_key),
            Style::default().fg(Color::DarkGray),
        )),
        Line::default(),
        Line::from(toggle_hint),
        Line::from(t("tui.quit_hint")),
    ]
}

fn error_lines(message: &str) -> Vec<Line<'static>> {
    vec![
        Line::default(),
        Line::from(Span::styled(
            t("status.timer_error"),
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        )),
        Line::default(),
        Line::from(message.to_string()),
        Line::default(),
        Line::from(t("tui.quit_hint")),
    ]
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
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
    fn running_timer_shows_phase_time_mode_and_pause_hint() {
        let screen = draw(&App::new(Ok(state(Mode::Running))));
        assert!(screen.contains("Work"), "{screen}");
        assert!(screen.contains("24:59"), "{screen}");
        assert!(screen.contains("Running"), "{screen}");
        assert!(screen.contains("P: Pause"), "{screen}");
        assert!(screen.contains("Ctrl+C: quit"), "{screen}");
    }

    #[test]
    fn hints_follow_the_mode() {
        let ready = draw(&App::new(Ok(state(Mode::Ready))));
        assert!(ready.contains("Ready"), "{ready}");
        assert!(ready.contains("P: Start"), "{ready}");
        let paused = draw(&App::new(Ok(state(Mode::Paused))));
        assert!(paused.contains("Paused"), "{paused}");
        assert!(paused.contains("P: Resume"), "{paused}");
    }

    #[test]
    fn notices_are_shown_without_hiding_the_timer() {
        let mut app = App::new(Ok(state(Mode::Running)));
        app.set_notice(Some("Check durations".into()));
        let screen = draw(&app);
        assert!(screen.contains("24:59"), "{screen}");
        assert!(screen.contains("Check durations"), "{screen}");
        assert!(screen.contains("P: Pause"), "{screen}");
    }

    #[test]
    fn errors_replace_the_timer_and_keep_the_quit_hint() {
        let screen = draw(&App::new(Err("The timer backend has stopped".into())));
        assert!(screen.contains("Timer error"), "{screen}");
        assert!(screen.contains("The timer backend has stopped"), "{screen}");
        assert!(screen.contains("Ctrl+C: quit"), "{screen}");
        assert!(!screen.contains("24:59"), "{screen}");
    }
}
