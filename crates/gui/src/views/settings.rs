use super::controls::{ClickTarget, button};
use crate::{
    app::{Action, Page, Pluto, Sender},
    theme::Palette,
};
use gpui::{AnyElement, FontWeight, div, prelude::*, px, rgb};
use pluto_core::i18n::t;
use pluto_core::{Phase, Settings, Theme};

fn choice(id: &'static str, selected: bool, action: Action, tx: &Sender, p: Palette) -> AnyElement {
    let tx = tx.clone();
    div()
        .id(id)
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .h(px(32.))
        .px(px(10.))
        .clickable()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if selected { p.accent } else { p.muted })
        .when(selected, |el| el.bg(p.bg))
        .hover(move |style| style.bg(if selected { p.bg } else { p.dot }))
        .active(|style| style.opacity(0.65))
        .on_click(move |_, _, _| {
            let _ = tx.try_send(action.clone());
        })
        .child(t(id))
        .into_any_element()
}

fn row(label: &'static str) -> gpui::Div {
    div()
        .w_full()
        .h(px(39.))
        .flex()
        .items_center()
        .justify_between()
        .child(t(label))
}

fn switch(
    label: &'static str,
    enabled: bool,
    settings: Settings,
    tx: &Sender,
    p: Palette,
) -> AnyElement {
    let tx = tx.clone();
    row(label)
        .id(label)
        .clickable()
        .active(|style| style.opacity(0.65))
        .on_click(move |_, _, _| {
            let _ = tx.try_send(Action::Apply(settings));
        })
        .child(
            div()
                .rounded_full()
                .w(px(34.))
                .h(px(20.))
                .p(px(3.))
                .flex()
                .bg(if enabled { p.accent } else { p.dot })
                .when(enabled, |el| el.justify_end())
                .child(div().size(px(14.)).rounded_full().bg(p.bg)),
        )
        .into_any_element()
}

fn step(label: &'static str, phase: Option<Phase>, app: &Pluto, p: Palette) -> AnyElement {
    let count = phase.is_none();
    let n = phase
        .map(|phase| app.settings.duration(phase))
        .unwrap_or(app.settings.intervals as u32);
    let editing = app.time_input.as_ref().filter(|(p, _)| Some(*p) == phase);
    let max = if count { 12 } else { 10800 };
    let display = if let Some((_, input)) = editing {
        let padded = format!("{input:_>4}");
        let (min, sec) = padded.split_at(padded.len() - 2);
        format!("{min}:{sec}")
    } else if count {
        n.to_string()
    } else {
        format!("{:02}:{:02}", n / 60, n % 60)
    };
    let adjust = |up: bool| {
        let tx = app.tx.clone();
        let init = app.settings;
        div()
            .id(if up { "increase" } else { "decrease" })
            .clickable()
            .rounded_full()
            .size(px(26.))
            .bg(p.soft)
            .text_color(p.accent)
            .text_size(px(17.))
            .flex()
            .justify_center()
            .items_center()
            .hover(move |style| style.bg(p.dot))
            .active(|style| style.opacity(0.65))
            .on_click(move |event, _, _| {
                let stride = if count || event.modifiers().shift {
                    1
                } else {
                    60
                };
                let value = if up {
                    (n + stride).min(max)
                } else {
                    n.saturating_sub(stride).max(1)
                };
                let mut next = init;
                match phase {
                    Some(Phase::Work) => next.work = value,
                    Some(Phase::ShortBreak) => next.short_break = value,
                    Some(Phase::LongBreak) => next.long_break = value,
                    None => next.intervals = value as u8,
                }
                let _ = tx.try_send(Action::Apply(next));
            })
            .child(if up { "+" } else { "−" })
    };
    let tx = app.tx.clone();
    row(label)
        .id(label)
        .child(
            div()
                .flex()
                .items_center()
                .child(adjust(false))
                .child(
                    div()
                        .flex()
                        .justify_center()
                        .w(px(76.))
                        .child(display)
                        .when(editing.is_some(), |el| {
                            el.text_color(p.accent).bg(p.soft).rounded_md()
                        })
                        .id("value")
                        .when_some(phase, |el, phase| {
                            el.clickable().on_click(move |_, _, _| {
                                let _ = tx.try_send(Action::EditTime(phase));
                            })
                        }),
                )
                .child(adjust(true)),
        )
        .into_any_element()
}

pub fn view(app: &Pluto, p: Palette) -> AnyElement {
    let tx = &app.tx;
    let s = app.settings;
    let header = div()
        .flex()
        .h(px(36.))
        .items_center()
        .gap(px(8.))
        .child(button("back", "←", Action::Back, tx, p))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(18.))
                .child(t("settings.title")),
        );
    let tabs = div()
        .flex()
        .gap(px(2.))
        .p(px(3.))
        .rounded(px(10.))
        .bg(p.soft)
        .my(px(12.))
        .children(
            [
                (Page::Intervals, "settings.timer"),
                (Page::Style, "settings.appearance"),
                (Page::Options, "settings.behavior"),
            ]
            .map(|(page, name)| choice(name, page == app.page, Action::Page(page), tx, p)),
        );
    let mut body = div().flex().flex_col().flex_1();
    match app.page {
        Page::Timer => unreachable!(),
        Page::Intervals => {
            body = body
                .child(step("phase.work", Some(Phase::Work), app, p))
                .child(step("phase.short_break", Some(Phase::ShortBreak), app, p))
                .child(step("phase.long_break", Some(Phase::LongBreak), app, p))
                .child(step("settings.intervals", None, app, p))
                .child(div().text_size(px(12.)).text_color(p.muted).child(
                    if app.time_input.is_some() {
                        t("settings.time_hint")
                    } else {
                        t("settings.time_input_hint")
                    },
                ))
                .child(switch(
                    "settings.auto_work",
                    s.auto_work,
                    Settings {
                        auto_work: !s.auto_work,
                        ..s
                    },
                    tx,
                    p,
                ))
                .child(switch(
                    "settings.auto_break",
                    s.auto_break,
                    Settings {
                        auto_break: !s.auto_break,
                        ..s
                    },
                    tx,
                    p,
                ));
        }
        Page::Style => {
            let themes = div()
                .flex()
                .gap(px(2.))
                .p(px(3.))
                .rounded(px(10.))
                .bg(p.soft)
                .children(
                    [
                        (Theme::System, "theme.system"),
                        (Theme::Light, "theme.light"),
                        (Theme::Dark, "theme.dark"),
                    ]
                    .map(|(theme, name)| {
                        choice(
                            name,
                            s.theme == theme,
                            Action::Apply(Settings { theme, ..s }),
                            tx,
                            p,
                        )
                    }),
                );
            let colors = div().flex().justify_between().children(
                [
                    0x287a68, 0x3271c9, 0x6757c8, 0xb64c98, 0xcd524e, 0xd18a33, 0x738a37, 0x596668,
                ]
                .map(|accent| {
                    let tx = tx.clone();
                    div()
                        .id(("color", accent as usize))
                        .rounded_full()
                        .clickable()
                        .size(px(30.))
                        .p(px(3.))
                        .border_1()
                        .border_color(if s.accent == accent { p.fg } else { p.bg })
                        .active(|style| style.opacity(0.65))
                        .on_click(move |_, _, _| {
                            let _ = tx.try_send(Action::Apply(Settings { accent, ..s }));
                        })
                        .child(div().size_full().rounded_full().bg(rgb(accent)))
                }),
            );
            let hex = app
                .hex
                .clone()
                .unwrap_or_else(|| format!("{:06X}", s.accent));
            let edit = tx.clone();
            body = body
                .child(themes)
                .child(div().mt(px(22.)).mb(px(10.)).child(t("settings.accent")))
                .child(colors)
                .child(
                    row("settings.custom_color").mt(px(10.)).child(
                        div()
                            .id("hex")
                            .rounded(px(8.))
                            .px(px(10.))
                            .py(px(4.))
                            .clickable()
                            .bg(p.soft)
                            .text_color(p.accent)
                            .active(|style| style.opacity(0.65))
                            .on_click(move |_, _, _| {
                                let _ = edit.try_send(Action::EditColor);
                            })
                            .child(format!("#{hex:_<6}")),
                    ),
                )
                .when(app.hex.is_some(), |el| {
                    el.child(
                        div()
                            .text_size(px(12.))
                            .text_color(p.muted)
                            .child(t("settings.hex_hint")),
                    )
                })
                .child(switch(
                    "settings.animations",
                    s.animations,
                    Settings {
                        animations: !s.animations,
                        ..s
                    },
                    tx,
                    p,
                ));
        }
        Page::Options => {
            body = body
                .child(switch(
                    "settings.notifications",
                    s.notifications,
                    Settings {
                        notifications: !s.notifications,
                        ..s
                    },
                    tx,
                    p,
                ))
                .child(switch(
                    "settings.sound",
                    s.sound,
                    Settings {
                        sound: !s.sound,
                        ..s
                    },
                    tx,
                    p,
                ))
                .child(switch(
                    "settings.pinned",
                    s.pinned,
                    Settings {
                        pinned: !s.pinned,
                        ..s
                    },
                    tx,
                    p,
                ))
                .child(switch(
                    "settings.close_to_tray",
                    s.close_to_tray,
                    Settings {
                        close_to_tray: !s.close_to_tray,
                        ..s
                    },
                    tx,
                    p,
                ));
        }
    }
    let footer = if let Some(state) = &app.state {
        let t = state.today;
        pluto_core::i18n::text(
            "stats.today",
            &[
                ("sessions", t.sessions.to_string()),
                ("hours", (t.seconds / 3600).to_string()),
                ("minutes", format!("{:02}", t.seconds / 60 % 60)),
                ("seconds", format!("{:02}", t.seconds % 60)),
            ],
        )
    } else {
        app.error
            .clone()
            .unwrap_or_else(|| t("status.loading").to_owned())
    };
    div()
        .size_full()
        .flex()
        .flex_col()
        .p(px(20.))
        .text_size(px(14.))
        .child(header)
        .child(tabs)
        .child(body)
        .child(
            div()
                .pt(px(12.))
                .border_t_1()
                .border_color(p.dot)
                .text_size(px(13.))
                .text_color(p.muted)
                .child(footer),
        )
        .into_any_element()
}
