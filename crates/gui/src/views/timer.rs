use super::controls::{
    HEADER_BUTTON, Icon, SCREEN_PADDING, label, round_button, screen_header, tabular_label,
};
use crate::{
    app::{Action, Pluto},
    theme::{Palette, SNAPPY},
};
use pluto_core::{Mode, Phase, i18n::t};
use rune::{Beat, El, Sequence, Transition, col, el, row};

const SESSION_PULSE: &[Beat] = &[
    Beat::new(0.0).opacity(0.0),
    Beat::new(1.125).opacity(1.0),
    Beat::new(2.25).opacity(0.0),
];

pub fn view(app: &Pluto, p: Palette, reduced_motion: bool) -> El {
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
    let mut dots = row().gap(5.0).center().h(9.9);
    if let Some(state) = state {
        for interval in 1..=state.intervals {
            let done = interval < state.interval
                || (interval == state.interval && state.phase != Phase::Work);
            let current = interval == state.interval && state.phase == Phase::Work;
            let mut dot = el()
                .key(format!("interval-{interval}"))
                .size(9.9, 9.9)
                .radius(4.95)
                .fill(if done { p.accent } else { p.dot });
            if current && running {
                let pulse = el()
                    .key(format!("interval-{interval}-pulse"))
                    .absolute(0.0, 0.0)
                    .size(9.9, 9.9)
                    .radius(4.95)
                    .fill(p.accent)
                    .transition(Transition::none());
                let pulse = if !reduced_motion {
                    pulse.sequence(Sequence::new(SESSION_PULSE).repeating())
                } else {
                    pulse
                };
                dot = dot.child(pulse);
            }
            dots = dots.child(dot);
        }
    }
    let toggle = round_button(
        "toggle",
        if running { Icon::Pause } else { Icon::Play },
        Action::Toggle,
        p,
        34.0,
    )
    .fill(if running { p.dot } else { p.soft });
    let toggle = toggle.motion(SNAPPY);
    let actions = row()
        .center()
        .gap(12.0)
        .group_opacity(0.0, 1.0)
        .child(round_button("reset", Icon::Reset, Action::Reset, p, 28.0))
        .child(toggle)
        .child(
            if state.is_some_and(|s| cfg!(debug_assertions) || s.phase != Phase::Work) {
                round_button("skip", Icon::Skip, Action::Skip, p, 28.0)
            } else {
                el().size(28.0, 28.0)
            },
        );
    let title = screen_header(
        round_button(
            "settings",
            Icon::Settings,
            Action::Settings,
            p,
            HEADER_BUTTON,
        ),
        el().grow(1.0),
        round_button("close", Icon::Close, Action::Close, p, HEADER_BUTTON),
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
                .gap(10.0)
                .child(dots)
                .child(tabular_label(
                    time,
                    78.0,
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
