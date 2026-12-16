use crate::{platform, theme::Palette, tray::Tray, views};
use flowster_core::{Command, Mode, Settings, TimerState};
use gpui::{Context, FocusHandle, KeyDownEvent, Window, div, prelude::*, px, size};

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Timer,
    Intervals,
    Style,
    Options,
}

#[derive(Clone)]
pub enum Action {
    State(TimerState),
    Failed(String),
    Show,
    Close,
    Quit,
    Minimize,
    Toggle,
    Skip,
    Reset,
    Settings,
    Back,
    Page(Page),
    Apply(Settings),
    EditColor,
    EditTime(flowster_core::Phase),
    Pin,
}
pub type Sender = async_channel::Sender<Action>;

pub struct Flowster {
    pub state: Option<TimerState>,
    pub page: Page,
    pub tx: Sender,
    pub hex: Option<String>,
    pub time_input: Option<(flowster_core::Phase, String)>,
    pub offline: bool,
    pub settings: Settings,
    backend: flowster_backend::Handle,
    pub error: Option<String>,
    tray: Option<Tray>,
    focus: FocusHandle,
}

impl Flowster {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        backend: flowster_backend::Handle,
    ) -> Self {
        let (tx, rx) = async_channel::unbounded();
        let mut updates = backend.subscribe();
        let client = tx.clone();
        cx.spawn(async move |_, _| {
            loop {
                let action = match updates.borrow_and_update().clone() {
                    Ok(state) => Action::State(state),
                    Err(message) => Action::Failed(message),
                };
                if client.try_send(action).is_err() {
                    break;
                }
                if updates.changed().await.is_err() {
                    break;
                }
            }
        })
        .detach();
        let tray = Tray::new(tx.clone())
            .map_err(|e| eprintln!("Tray: {e}"))
            .ok();
        let close = tx.clone();
        window.on_window_should_close(cx, move |_, _| {
            let _ = close.try_send(Action::Close);
            false
        });
        let focus = cx.focus_handle();
        focus.focus(window);
        cx.observe_window_appearance(window, |_, _, cx| cx.notify())
            .detach();
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(action) = rx.recv().await {
                if this
                    .update_in(cx, |app, window, cx| app.handle(action, window, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self {
            state: None,
            offline: false,
            page: Page::Timer,
            tx,
            backend,
            error: None,
            tray,
            focus,
            hex: None,
            time_input: None,
            settings: Settings::default(),
        }
    }

    fn set_page(&mut self, page: Page, window: &mut Window) {
        if (self.page == Page::Timer) != (page == Page::Timer) {
            let (w, h) = if page == Page::Timer {
                (320., 228.)
            } else {
                (380., 430.)
            };
            window.resize(size(px(w), px(h)));
        }
        self.hex = None;
        self.time_input = None;
        self.page = page;
    }

    fn handle(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            Action::State(state) => {
                if self.state.is_none() || self.settings.pinned != state.settings.pinned {
                    platform::pin(window, state.settings.pinned);
                }
                self.settings = state.settings;
                self.offline = false;
                self.error = None;
                self.state = Some(state);
                if let Some(tray) = &mut self.tray {
                    tray.update(self.state.as_ref());
                }
            }
            Action::Failed(message) => {
                self.error = Some(message);
                self.offline = true;
                self.state = None;
                if let Some(tray) = &mut self.tray {
                    tray.update(None);
                }
            }
            Action::Show | Action::Settings => {
                platform::visible(window, cx, true);
                self.set_page(
                    if matches!(action, Action::Settings) {
                        Page::Intervals
                    } else {
                        Page::Timer
                    },
                    window,
                );
            }
            Action::Close if self.settings.close_to_tray && self.tray.is_some() => {
                platform::visible(window, cx, false)
            }
            Action::Close | Action::Quit => cx.quit(),
            Action::Minimize => window.minimize_window(),
            Action::Back => self.set_page(Page::Timer, window),
            Action::Page(page) => self.set_page(page, window),
            Action::EditColor => self.hex = Some(String::new()),
            Action::EditTime(phase) => self.time_input = Some((phase, String::new())),
            _ => {
                let Some(state) = &self.state else { return };
                let cmd = match action {
                    Action::Toggle => match state.mode {
                        Mode::Ready => Command::Start,
                        Mode::Paused => Command::Resume,
                        Mode::Running => Command::Pause,
                    },
                    Action::Reset => Command::Reset,
                    Action::Skip => Command::Skip,
                    Action::Apply(settings) => {
                        self.hex = None;
                        self.time_input = None;
                        Command::UpdateSettings(settings)
                    }
                    Action::Pin => Command::UpdateSettings(Settings {
                        pinned: !self.settings.pinned,
                        ..self.settings
                    }),
                    _ => return,
                };
                if let Err(error) = self.backend.send(cmd) {
                    self.error = Some(error.to_string());
                    self.offline = true;
                }
            }
        }
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if let Some((phase, text)) = &mut self.time_input {
            match key {
                "escape" => self.time_input = None,
                "backspace" => {
                    text.pop();
                }
                "enter" => {
                    if let Some(seconds) = parse_time(text) {
                        let mut s = self.settings;
                        match phase {
                            flowster_core::Phase::Work => s.work = seconds,
                            flowster_core::Phase::ShortBreak => s.short_break = seconds,
                            flowster_core::Phase::LongBreak => s.long_break = seconds,
                        }
                        let _ = self.tx.try_send(Action::Apply(s));
                    }
                }
                _ if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() && text.len() < 5 => {
                    text.push_str(key)
                }
                _ => {}
            }
            cx.notify();
        } else if let Some(hex) = &mut self.hex {
            match key {
                "escape" => self.hex = None,
                "backspace" => {
                    hex.pop();
                }
                "v" if event.keystroke.modifiers.control || event.keystroke.modifiers.platform => {
                    if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                        let value = text.trim().trim_start_matches('#');
                        if value.len() == 6 && value.bytes().all(|b| b.is_ascii_hexdigit()) {
                            *hex = value.to_uppercase();
                        }
                    }
                }
                "enter" if hex.len() == 6 => {
                    if let Ok(accent) = u32::from_str_radix(hex, 16) {
                        let _ = self.tx.try_send(Action::Apply(Settings {
                            accent,
                            ..self.settings
                        }));
                    }
                }
                _ if key.len() == 1 && key.as_bytes()[0].is_ascii_hexdigit() && hex.len() < 6 => {
                    hex.push_str(&key.to_uppercase())
                }
                _ => {}
            }
            cx.notify();
        } else if key == "escape" {
            let _ = self.tx.try_send(Action::Back);
        } else if key == "space" && self.page == Page::Timer {
            let _ = self.tx.try_send(Action::Toggle);
        }
    }
}

fn parse_time(text: &str) -> Option<u32> {
    let value = text.parse::<u32>().ok()?;
    let seconds = value / 100 * 60 + value % 100;
    (value % 100 < 60 && (1..=10800).contains(&seconds)).then_some(seconds)
}

#[test]
fn time_entry_checks_seconds_and_limits() {
    assert_eq!(parse_time("5"), Some(5));
    assert_eq!(parse_time("2530"), Some(1530));
    assert_eq!(parse_time("18000"), Some(10800));
    for bad in ["", "0000", "1260", "18001"] {
        assert_eq!(parse_time(bad), None);
    }
}

impl Render for Flowster {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::new(self.settings, window.appearance());
        let content = if self.page == Page::Timer {
            views::timer::view(self, p)
        } else {
            views::settings::view(self, p)
        };
        div()
            .size_full()
            .bg(p.bg)
            .text_color(p.fg)
            .track_focus(&self.focus)
            .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                platform::drag(window)
            })
            .on_key_down(cx.listener(Self::key))
            .child(content)
    }
}
