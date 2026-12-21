use crate::app::App;
use pluto_core::i18n::t;
use pluto_core::{Mode, Phase, TimerState};
use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph, Wrap};

const CARD_WIDTH: u16 = 42;
const CARD_HEIGHT: u16 = 8;
const HELP_WIDTH: u16 = 42;
const HELP_HEIGHT: u16 = 9;
const SETTINGS_WIDTH: u16 = 42;
const SETTINGS_HEIGHT: u16 = 11;

pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let card = centered(area, CARD_WIDTH, CARD_HEIGHT);
    let lines = if let Some(error) = app.error() {
        error_lines(error)
    } else if let Some(state) = app.state() {
        let mut lines = timer_lines(state);
        if let Some(notice) = app.notice() {
            lines.push(Line::from(Span::styled(
                notice.to_owned(),
                Style::default().fg(Color::Yellow),
            )));
        }
        lines
    } else {
        vec![
            Line::default(),
            Line::from(t("status.loading")),
            Line::default(),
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
    if app.help_visible() {
        render_panel(
            frame,
            area,
            HELP_WIDTH,
            HELP_HEIGHT,
            t("tui.help_title"),
            help_lines(),
        );
    }
    if app.settings_visible() {
        render_panel(
            frame,
            area,
            SETTINGS_WIDTH,
            SETTINGS_HEIGHT,
            t("settings.title"),
            Vec::new(),
        );
    }
}

fn render_panel(
    frame: &mut Frame,
    area: Rect,
    width: u16,
    height: u16,
    title: &'static str,
    lines: Vec<Line<'static>>,
) {
    let panel = centered(area, width, height);
    let block = Block::bordered()
        .title(title)
        .title_alignment(Alignment::Center)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Cyan));
    let paragraph = Paragraph::new(lines)
        .block(block)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true });
    frame.render_widget(Clear, panel);
    frame.render_widget(paragraph, panel);
}

fn help_lines() -> Vec<Line<'static>> {
    let rows = [
        ("P", t("tui.help_toggle")),
        ("?", t("tui.help_help")),
        (",", t("tui.help_settings")),
        ("D", t("action.detach")),
        ("Ctrl+C / Q", t("action.quit")),
    ];
    let key_width = rows
        .iter()
        .map(|(key, _)| key.chars().count())
        .max()
        .unwrap_or(0);
    let action_width = rows
        .iter()
        .map(|(_, action)| action.chars().count())
        .max()
        .unwrap_or(0);
    let mut lines = vec![Line::default()];
    lines.extend(rows.into_iter().map(|(key, action)| {
        Line::from(vec![
            Span::styled(
                format!("{key:<key_width$}"),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::raw(format!("{action:<action_width$}")),
        ])
    }));
    lines.push(Line::default());
    lines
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
    let time = format!(
        "{:02}:{:02}",
        state.remaining_seconds / 60,
        state.remaining_seconds % 60
    );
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
mod tests;
