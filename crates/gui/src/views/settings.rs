use super::controls::{
    HEADER_BUTTON, Icon, SCREEN_PADDING, button, label, round_button, screen_header,
};
use crate::{
    app::{Action, Page, Pluto},
    theme::{Palette, SNAPPY},
};
use pluto_core::{
    Phase, Settings, Theme,
    i18n::{t, text},
};
use rune::{Color, El, Mods, col, el, row};

fn setting_row(name: &'static str, value: El, p: Palette) -> El {
    row()
        .key(name)
        .w_full()
        .h(32.0)
        .center()
        .child(label(t(name), 14.0, p.fg))
        .child(el().grow(1.0))
        .child(value)
}

fn switch(name: &'static str, checked: bool, next: Settings, p: Palette) -> El {
    let control = rune_kit::Switch::new(checked)
        .key(name)
        .label(t(name))
        .hide_label()
        .flat()
        .track_on_color(p.accent)
        .on_toggle_tx(move |app: &mut Pluto, tx: &mut rune::Tx| {
            if app.state.is_none() {
                return;
            }
            app.handle(Action::Apply(next), tx);
            if !app.offline {
                app.settings = next;
            }
        })
        .build(&p.kit());
    setting_row(name, control, p)
}

fn adjust(
    settings: Settings,
    phase: Option<Phase>,
    value: u32,
    up: bool,
    precise: bool,
) -> Settings {
    let stride = if phase.is_none() || precise { 1 } else { 60 };
    let max = if phase.is_none() { 12 } else { 10800 };
    let value = if up {
        (value + stride).min(max)
    } else {
        value.saturating_sub(stride).max(1)
    };
    match phase {
        Some(Phase::Work) => Settings {
            work: value,
            ..settings
        },
        Some(Phase::ShortBreak) => Settings {
            short_break: value,
            ..settings
        },
        Some(Phase::LongBreak) => Settings {
            long_break: value,
            ..settings
        },
        None => Settings {
            intervals: value as u8,
            ..settings
        },
    }
}

fn step(name: &'static str, phase: Option<Phase>, app: &Pluto, p: Palette) -> El {
    let s = app.settings;
    let n = phase
        .map(|phase| s.duration(phase))
        .unwrap_or(s.intervals as u32);
    let editing = app.time_input.as_ref().filter(|(p, _)| Some(*p) == phase);
    let display = match editing {
        Some((_, input)) => {
            let padded = format!("{input:_>4}");
            let (minutes, seconds) = padded.split_at(padded.len() - 2);
            format!("{minutes}:{seconds}")
        }
        None if phase.is_none() => n.to_string(),
        None => format!("{:02}:{:02}", n / 60, n % 60),
    };
    let change = |up| {
        round_button(
            if up { "increase" } else { "decrease" },
            if up { Icon::Plus } else { Icon::Minus },
            Action::Apply(adjust(s, phase, n, up, false)),
            p,
            26.0,
        )
        .on_press_with(Mods::SHIFT, move |app: &mut Pluto, tx: &mut rune::Tx| {
            app.handle(Action::Apply(adjust(s, phase, n, up, true)), tx);
        })
    };
    let value = match phase {
        Some(phase) => button("value", display, Action::EditTime(phase), p).w(76.0),
        None => el().w(76.0).center().child(label(display, 14.0, p.fg)),
    };
    setting_row(
        name,
        row()
            .center()
            .gap(4.0)
            .child(change(false))
            .child(value)
            .child(change(true)),
        p,
    )
}

pub fn view(app: &Pluto, p: Palette) -> El {
    let s = app.settings;
    let header = screen_header(
        round_button("back", Icon::Back, Action::Back, p, HEADER_BUTTON),
        row()
            .grow(1.0)
            .min_w(0.0)
            .center_y()
            .child(label(t("settings.title"), 18.0, p.fg)),
        el().group_opacity(0.0, 1.0).child(round_button(
            "close",
            Icon::Close,
            Action::Close,
            p,
            HEADER_BUTTON,
        )),
    );
    let categories = [
        (Page::Intervals, "settings.timer"),
        (Page::Style, "settings.appearance"),
        (Page::Options, "settings.behavior"),
    ];
    let tab_width = 1.0 / categories.len() as f32;
    let mut tabs = row()
        .key("settings-categories")
        .role("tablist")
        .w_full()
        .h(38.0);
    let mut active_index = 0;
    for (index, (page, name)) in categories.into_iter().enumerate() {
        let selected = page == app.page;
        if selected {
            active_index = index;
        }
        tabs = tabs.child(
            el().key(name)
                .role("tab")
                .a11y_selected(selected)
                .focusable(true)
                .w_frac(tab_width)
                .h_full()
                .center()
                .hover_group_pointer()
                .child(
                    label(t(name), 13.0, if selected { p.fg } else { p.muted }).group_color(p.fg),
                )
                .on_press(move |app: &mut Pluto, tx: &mut rune::Tx| {
                    app.handle(Action::Page(page), tx);
                }),
        );
    }
    let indicator = el()
        .key("settings-category-indicator")
        .w_frac(tab_width * 0.56)
        .h(2.0)
        .radius(1.0)
        .fill(p.accent)
        .absolute_frac(tab_width * (active_index as f32 + 0.22), 0.95);
    let indicator = indicator.motion(SNAPPY);
    let tabs = col()
        .w_full()
        .child(tabs.child(indicator))
        .child(el().w_full().h(1.0).fill(p.soft));
    let body = col().w_full().grow(1.0).gap(4.0);
    let body = match app.page {
        Page::Timer => unreachable!(),
        Page::Intervals => body
            .child(step("phase.work", Some(Phase::Work), app, p))
            .child(step("phase.short_break", Some(Phase::ShortBreak), app, p))
            .child(step("phase.long_break", Some(Phase::LongBreak), app, p))
            .child(step("settings.intervals", None, app, p))
            .child(label(
                t(if app.time_input.is_some() {
                    "settings.time_hint"
                } else {
                    "settings.time_input_hint"
                }),
                12.0,
                p.muted,
            ))
            .child(switch(
                "settings.auto_work",
                s.auto_work,
                Settings {
                    auto_work: !s.auto_work,
                    ..s
                },
                p,
            ))
            .child(switch(
                "settings.auto_break",
                s.auto_break,
                Settings {
                    auto_break: !s.auto_break,
                    ..s
                },
                p,
            )),
        Page::Style => {
            let themes = rune_kit::SegmentedControl::new(
                &[t("theme.system"), t("theme.light"), t("theme.dark")],
                Some(match s.theme {
                    Theme::System => 0,
                    Theme::Light => 1,
                    Theme::Dark => 2,
                }),
            )
            .label(t("settings.theme"))
            .width(None)
            .on_pick(move |app: &mut Pluto, index: usize, tx: &mut rune::Tx| {
                let theme = match index {
                    0 => Theme::System,
                    1 => Theme::Light,
                    _ => Theme::Dark,
                };
                app.handle(
                    Action::Apply(Settings {
                        theme,
                        ..app.settings
                    }),
                    tx,
                );
            })
            .build(&p.kit());
            let mut colors = row().gap(8.0);
            for accent in [
                0x287a68, 0x3271c9, 0x6757c8, 0xb64c98, 0xcd524e, 0xd18a33, 0x738a37, 0x596668,
            ] {
                colors = colors.child(
                    el().key(format!("color-{accent:06x}"))
                        .size(28.0, 28.0)
                        .radius(14.0)
                        .fill(Color::srgb(accent))
                        .outline(1.0, 0.0, if accent == s.accent { p.fg } else { p.bg })
                        .role("button")
                        .label(format!("#{accent:06X}"))
                        .focusable(true)
                        .on_press(move |app: &mut Pluto, tx: &mut rune::Tx| {
                            app.handle(Action::Apply(Settings { accent, ..s }), tx);
                        }),
                );
            }
            let hex = app
                .hex
                .clone()
                .unwrap_or_else(|| format!("{:06X}", s.accent));
            let body = body
                .child(label(t("settings.theme"), 14.0, p.fg))
                .child(themes)
                .child(label(t("settings.accent"), 14.0, p.fg))
                .child(colors)
                .child(setting_row(
                    "settings.custom_color",
                    button("hex", format!("#{hex:_<6}"), Action::EditColor, p),
                    p,
                ));
            if app.hex.is_some() {
                body.child(label(t("settings.hex_hint"), 12.0, p.muted))
            } else {
                body
            }
        }
        Page::Options => body
            .child(switch(
                "settings.start_at_launch",
                s.start_at_launch,
                Settings {
                    start_at_launch: !s.start_at_launch,
                    ..s
                },
                p,
            ))
            .child(switch(
                "settings.notifications",
                s.notifications,
                Settings {
                    notifications: !s.notifications,
                    ..s
                },
                p,
            ))
            .child(switch(
                "settings.sound",
                s.sound,
                Settings {
                    sound: !s.sound,
                    ..s
                },
                p,
            ))
            .child(switch(
                "settings.pinned",
                s.pinned,
                Settings {
                    pinned: !s.pinned,
                    ..s
                },
                p,
            ))
            .child(switch(
                "settings.close_to_tray",
                s.close_to_tray,
                Settings {
                    close_to_tray: !s.close_to_tray,
                    ..s
                },
                p,
            )),
    };
    let footer = if let Some(state) = &app.state {
        let today = state.today;
        text(
            "stats.today",
            &[
                ("sessions", today.sessions.to_string()),
                ("hours", (today.seconds / 3600).to_string()),
                ("minutes", format!("{:02}", today.seconds / 60 % 60)),
                ("seconds", format!("{:02}", today.seconds % 60)),
            ],
        )
    } else {
        app.error
            .clone()
            .unwrap_or_else(|| t("status.loading").to_owned())
    };
    col()
        .w_full()
        .h_full()
        .padding(SCREEN_PADDING)
        .gap(8.0)
        .child(header)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .px(12.0)
                .pb(12.0)
                .gap(8.0)
                .child(tabs)
                .child(body)
                .child(label(footer, 13.0, p.muted)),
        )
}
