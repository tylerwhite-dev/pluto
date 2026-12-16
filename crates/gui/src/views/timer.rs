use super::controls::{ClickTarget, Symbol, button, icon};
use crate::{
    app::{Action, Flowster},
    theme::Palette,
};
use flowster_core::i18n::t;
use flowster_core::{Mode, Phase};
use gpui::{Animation, AnimationExt, AnyElement, FontWeight, div, prelude::*, px, relative};
use std::time::Duration;

pub fn view(app: &Flowster, p: Palette) -> AnyElement {
    let tx = &app.tx;
    let s = app.state.as_ref();
    let running = s.is_some_and(|s| s.mode == Mode::Running);
    let time = s
        .map(|s| {
            format!(
                "{:02}:{:02}",
                s.remaining_seconds / 60,
                s.remaining_seconds % 60
            )
        })
        .unwrap_or_else(|| "--:--".into());
    let label = match s.map(|s| s.phase) {
        Some(Phase::Work) => None,
        Some(Phase::ShortBreak) => Some(t("phase.short_break")),
        Some(Phase::LongBreak) => Some(t("phase.long_break")),
        None if app.offline => Some(t("status.timer_error")),
        None => Some(t("status.loading")),
    };
    let title = div()
        .id("titlebar")
        .absolute()
        .top_0()
        .left_0()
        .w_full()
        .h(px(36.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(3.))
        .opacity(0.)
        .hover(|style| style.opacity(1.))
        .child(button("settings", "⚙", Action::Settings, tx, p))
        .child(div().flex_1())
        .child(button(
            "pin",
            icon(
                Symbol::Pin,
                if app.settings.pinned {
                    p.accent
                } else {
                    p.muted
                },
            ),
            Action::Pin,
            tx,
            p,
        ))
        .child(button(
            "minimize",
            icon(Symbol::Minus, p.muted),
            Action::Minimize,
            tx,
            p,
        ))
        .child(button(
            "close",
            icon(Symbol::Close, p.muted),
            Action::Close,
            tx,
            p,
        ));
    let mut dots = div()
        .absolute()
        .top(px(74.))
        .left_0()
        .w_full()
        .flex()
        .justify_center()
        .gap(px(5.))
        .h(px(9.));
    if let Some(s) = s {
        for n in 1..=s.intervals {
            let done = n < s.interval || (n == s.interval && s.phase != Phase::Work);
            let current = n == s.interval && s.phase == Phase::Work;
            let progress = 1. - s.remaining_seconds as f32 / s.duration_seconds as f32;
            dots = dots.child(
                div()
                    .size(px(9.))
                    .rounded_full()
                    .overflow_hidden()
                    .bg(if done { p.accent } else { p.dot })
                    .when(current, |dot| {
                        dot.border_1()
                            .border_color(p.accent)
                            .child(div().h_full().w(relative(progress)).bg(p.accent))
                    }),
            );
        }
    }
    let toggle = tx.clone();
    let play = div()
        .id("toggle")
        .size(px(36.))
        .rounded_full()
        .bg(p.soft)
        .clickable()
        .hover(move |style| style.bg(p.dot))
        .on_click(move |_, _, _| {
            let _ = toggle.try_send(Action::Toggle);
        })
        .child(icon(
            if running { Symbol::Pause } else { Symbol::Play },
            p.accent,
        ));
    let play = if app.settings.animations {
        play.with_animation(
            if running { "to-pause" } else { "to-play" },
            Animation::new(Duration::from_millis(160)),
            |el, t| el.opacity(0.55 + t * 0.45),
        )
        .into_any_element()
    } else {
        play.into_any_element()
    };
    let actions = div()
        .group("actions")
        .absolute()
        .top(px(103.))
        .left_0()
        .flex()
        .items_center()
        .justify_center()
        .w_full()
        .gap(px(16.))
        .child(
            div()
                .opacity(0.)
                .group_hover("actions", |el| el.opacity(1.))
                .child(button("reset", "↺", Action::Reset, tx, p)),
        )
        .child(play)
        .child(
            div()
                .size(px(26.))
                .opacity(0.)
                .group_hover("actions", |el| el.opacity(1.))
                .when(
                    s.is_some_and(|s| cfg!(debug_assertions) || s.phase != Phase::Work),
                    |el| {
                        el.child(button(
                            "skip",
                            icon(Symbol::Skip, p.muted),
                            Action::Skip,
                            tx,
                            p,
                        ))
                    },
                ),
        );
    div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .child(
            div()
                .relative()
                .w_full()
                .h(px(71.))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_size(px(if time.len() > 5 { 57. } else { 66. }))
                        .line_height(px(71.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(time),
                )
                .when_some(label, |el, label| {
                    el.child(
                        div()
                            .absolute()
                            .top(px(-28.))
                            .left_0()
                            .w_full()
                            .h(px(20.))
                            .flex()
                            .justify_center()
                            .text_size(px(14.))
                            .text_color(p.accent)
                            .child(label),
                    )
                })
                .child(dots)
                .child(actions),
        )
        .child(title)
        .into_any_element()
}
