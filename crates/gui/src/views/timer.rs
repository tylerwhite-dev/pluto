use super::controls::{HEADER_BUTTON, SCREEN_PADDING, label, round_button, screen_header};
use crate::{
    app::{Action, Pluto},
    theme::Palette,
};
use pluto_core::{Mode, Phase, i18n::t};
use rune::{Beat, El, Sequence, col, el, row, tok::motion};

const SESSION_PULSE: &[Beat] = &[
    Beat::new(0.0).opacity(0.45),
    Beat::new(1.5),
    Beat::new(3.0).opacity(0.45),
];

pub fn view(app: &Pluto, p: Palette) -> El {
    let state = app.state.as_ref();
    let running = state.is_some_and(|s| s.mode == Mode::Running);
    let time = state
        .map(|s| {
            format!(
                "{:02}:{:02}",
                s.remaining_seconds / 60,
                s.remaining_seconds % 60
            )
        })
        .unwrap_or_else(|| "--:--".into());
    let mut dots = row().gap(5.0).center().h(9.0);
    if let Some(state) = state {
        for interval in 1..=state.intervals {
            let done = interval < state.interval
                || (interval == state.interval && state.phase != Phase::Work);
            let current = interval == state.interval && state.phase == Phase::Work;
            let dot = el()
                .key(format!("interval-{interval}"))
                .size(9.0, 9.0)
                .radius(4.5)
                .fill(if done || current && running {
                    p.accent
                } else {
                    p.dot
                });
            dots = dots.child(if current && running && app.settings.animations {
                dot.sequence(Sequence::new(SESSION_PULSE).repeating())
            } else {
                dot
            });
        }
    }
    let toggle = round_button(
        "toggle",
        if running { "Ⅱ" } else { "▶" },
        Action::Toggle,
        p,
        34.0,
    )
    .fill(if running { p.dot } else { p.soft });
    let toggle = if app.settings.animations {
        toggle.motion(motion::SNAPPY)
    } else {
        toggle
    };
    let actions = row()
        .center()
        .gap(12.0)
        .group_opacity(0.0, 1.0)
        .child(round_button("reset", "↺", Action::Reset, p, 28.0))
        .child(toggle)
        .child(
            if state.is_some_and(|s| cfg!(debug_assertions) || s.phase != Phase::Work) {
                round_button("skip", "⏭", Action::Skip, p, 28.0)
            } else {
                el().size(28.0, 28.0)
            },
        );
    let title = screen_header(
        round_button("settings", "⚙", Action::Settings, p, HEADER_BUTTON),
        el().grow(1.0),
        round_button("close", "×", Action::Close, p, HEADER_BUTTON),
    )
    .group_opacity(0.0, 1.0);
    let status = if state.is_some() {
        ""
    } else if app.offline {
        t("status.timer_error")
    } else {
        t("status.loading")
    };
    let panel = col()
        .w_full()
        .h_full()
        .window_drag_thresholded()
        .padding(SCREEN_PADDING)
        .child(title)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .center()
                .gap(5.0)
                .child(dots)
                .child(label(
                    time,
                    64.0,
                    if state.is_some_and(|s| s.phase != Phase::Work) {
                        p.accent
                    } else {
                        p.fg
                    },
                ))
                .child(actions),
        );
    if status.is_empty() {
        panel
    } else {
        panel.child(
            row()
                .w_full()
                .h(28.0)
                .center()
                .absolute(0.0, 0.0)
                .child(label(status, 12.0, p.muted)),
        )
    }
}
