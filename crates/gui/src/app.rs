use crate::{theme::Palette, tray::Tray, views};
use pluto_core::{Command, Mode, Settings, TimerState};
use rune::{
    AppHandle, Beat, CloseResponse, Cx, Easing, El, Key, KeyEvent, Sequence, Tx, WindowHandle,
};
use std::time::Duration;

pub const TIMER_SIZE: (f32, f32) = (420.0, 300.0);
const SETTINGS_SIZE: (f32, f32) = (420.0, 645.0);
const RESIZE_SECONDS: f64 = 0.24;
const SCREEN_FADE: &[Beat] = &[Beat::new(0.0).opacity(0.25), Beat::new(RESIZE_SECONDS)];

struct PageResize {
    from: (f32, f32),
    to: (f32, f32),
    started_at: Option<f64>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Page {
    Timer,
    Intervals,
    Style,
    Options,
}

#[derive(Clone)]
pub enum Action {
    Loading,
    State(TimerState),
    Failed(String),
    Notice(String),
    Show,
    Close,
    Quit,
    Detach,
    Toggle,
    Skip,
    Reset,
    Settings,
    Back,
    Page(Page),
    Apply(Settings),
    EditColor,
    EditTime(pluto_core::Phase),
}
pub type Sender = async_channel::Sender<Action>;

pub struct Pluto {
    pub state: Option<TimerState>,
    pub page: Page,
    pub hex: Option<String>,
    pub time_input: Option<(pluto_core::Phase, String)>,
    pub offline: bool,
    pub settings: Settings,
    backend: pluto_client::Client,
    pub error: Option<String>,
    tray: Option<Tray>,
    window: Option<WindowHandle>,
    window_size: (f32, f32),
    page_resize: Option<PageResize>,
}

impl Pluto {
    pub fn new(backend: pluto_client::Client, tx: Sender) -> Self {
        let tray = if rune::is_headless() {
            None
        } else {
            Tray::new(tx)
                .map_err(|error| eprintln!("Tray: {error}"))
                .ok()
        };
        Self {
            state: None,
            offline: false,
            page: Page::Timer,
            backend,
            error: None,
            tray,
            window: None,
            window_size: TIMER_SIZE,
            page_resize: None,
            hex: None,
            time_input: None,
            settings: Settings::default(),
        }
    }

    fn set_page(&mut self, page: Page, tx: &mut Tx) {
        if (self.page == Page::Timer) != (page == Page::Timer) {
            let size = if page == Page::Timer {
                TIMER_SIZE
            } else {
                SETTINGS_SIZE
            };
            // Rune applies animated window frame requests atomically on Windows and Linux.
            // Submit intermediate dimensions from its display-paced poll instead.
            #[cfg(not(target_os = "macos"))]
            {
                self.page_resize = Some(PageResize {
                    from: self.window_size,
                    to: size,
                    started_at: None,
                });
                tx.request_poll();
            }
            #[cfg(target_os = "macos")]
            tx.resize_window(size);
        }
        self.hex = None;
        self.time_input = None;
        self.page = page;
    }

    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let Some(resize) = &mut self.page_resize else {
            return false;
        };
        let start = *resize.started_at.get_or_insert(now);
        let elapsed = now - start;
        if elapsed >= RESIZE_SECONDS {
            self.window_size = resize.to;
            self.page_resize = None;
        } else {
            let progress = Easing::EASE_IN_OUT.eval((elapsed / RESIZE_SECONDS) as f32);
            self.window_size = (
                resize.from.0 + (resize.to.0 - resize.from.0) * progress,
                resize.from.1 + (resize.to.1 - resize.from.1) * progress,
            );
            tx.wake_after(Duration::ZERO);
        }
        tx.resize_window_instant(self.window_size);
        self.page_resize.is_none()
    }

    pub fn handle(&mut self, action: Action, tx: &mut Tx) {
        match action {
            Action::Loading => {
                self.offline = false;
                self.error = None;
                self.state = None;
                if let Some(tray) = &mut self.tray {
                    tray.update(None);
                }
            }
            Action::Notice(message) => {
                self.error = Some(message);
            }
            Action::State(state) => {
                if self
                    .state
                    .as_ref()
                    .is_none_or(|old| old.settings.pinned != state.settings.pinned)
                    && let Some(window) = &self.window
                {
                    window.set_always_on_top(state.settings.pinned);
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
                if let Some(window) = &self.window {
                    window.open();
                }
                self.set_page(
                    if matches!(action, Action::Settings) {
                        Page::Intervals
                    } else {
                        Page::Timer
                    },
                    tx,
                );
            }
            Action::Close if self.settings.close_to_tray && self.tray.is_some() => {
                if let Some(window) = &self.window {
                    window.hide();
                }
            }
            Action::Close | Action::Quit => tx.quit(),
            Action::Detach => match self.backend.detach() {
                Ok(()) => tx.quit(),
                Err(error) => self.handle(Action::Failed(error.to_string()), tx),
            },
            Action::Back => self.set_page(Page::Timer, tx),
            Action::Page(page) => self.set_page(page, tx),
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
                    _ => return,
                };
                if let Err(error) = self.backend.send(cmd) {
                    self.error = Some(error.to_string());
                    self.offline = true;
                }
            }
        }
    }

    pub fn key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        let key = match &event.key {
            Key::Escape => "escape",
            Key::Backspace => "backspace",
            Key::Enter => "enter",
            Key::Command('v') => "paste",
            Key::Text(value) => value.as_str(),
            _ => return false,
        };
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
                            pluto_core::Phase::Work => s.work = seconds,
                            pluto_core::Phase::ShortBreak => s.short_break = seconds,
                            pluto_core::Phase::LongBreak => s.long_break = seconds,
                        }
                        self.handle(Action::Apply(s), tx);
                    }
                }
                _ if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() && text.len() < 5 => {
                    text.push_str(key)
                }
                _ => {}
            }
        } else if let Some(hex) = &mut self.hex {
            match key {
                "escape" => self.hex = None,
                "backspace" => {
                    hex.pop();
                }
                "paste" => {
                    tx.read_clipboard(|app: &mut Self, content, _| {
                        if let Some(hex) = &mut app.hex {
                            let value = content.text().trim().trim_start_matches('#');
                            if value.len() == 6
                                && value.bytes().all(|byte| byte.is_ascii_hexdigit())
                            {
                                *hex = value.to_ascii_uppercase();
                            }
                        }
                    });
                }
                "enter" if hex.len() == 6 => {
                    if let Ok(accent) = u32::from_str_radix(hex, 16) {
                        self.handle(
                            Action::Apply(Settings {
                                accent,
                                ..self.settings
                            }),
                            tx,
                        );
                    }
                }
                _ if key.len() == 1 && key.as_bytes()[0].is_ascii_hexdigit() && hex.len() < 6 => {
                    hex.push_str(&key.to_uppercase())
                }
                _ => {}
            }
        } else if key == "escape" {
            self.handle(Action::Back, tx);
        } else if key == " " && self.page == Page::Timer {
            self.handle(Action::Toggle, tx);
        } else if (key == "p" || key == "P")
            && self.page == Page::Timer
            && !event.mods.ctrl
            && !event.mods.alt
        {
            // TUI rule: letters fire without Control or Alt; Ctrl+P arrives as
            // Key::Command('p') and never reaches this arm.
            self.handle(Action::Toggle, tx);
        } else {
            return false;
        }
        true
    }
}

fn parse_time(text: &str) -> Option<u32> {
    let value = text.parse::<u32>().ok()?;
    let seconds = value / 100 * 60 + value % 100;
    (value % 100 < 60 && (1..=10800).contains(&seconds)).then_some(seconds)
}

#[cfg(test)]
mod tests;

impl Pluto {
    pub fn attach_window(&mut self, window: WindowHandle) {
        window.set_always_on_top(self.settings.pinned);
        self.window = Some(window);
    }

    pub fn close_requested(&mut self, tx: &mut Tx) -> CloseResponse {
        self.handle(Action::Close, tx);
        CloseResponse::Defer
    }

    pub fn view(&self, cx: &mut Cx<Self>) -> El {
        let palette = Palette::new(self.settings, cx.env().system_dark);
        let reduced_motion = cx.is_reduced_motion();
        let screen = match self.page {
            Page::Timer => views::timer::view(self, palette, reduced_motion).key("timer-screen"),
            _ => views::settings::view(self, palette).key("settings-screen"),
        };
        let screen = if self.page_resize.is_some() {
            screen.sequence(Sequence::new(SCREEN_FADE))
        } else {
            screen
        };
        let surface = rune::col()
            .w_full()
            .h_full()
            .fill(palette.bg)
            .radius(11.0)
            .clip_rounded(11.0)
            .child(screen);
        rune::col()
            .w_full()
            .h_full()
            .border(1.0, palette.border)
            .border_layout()
            .radius(12.0)
            .hover_group_pointer()
            .child(surface)
    }
}

pub fn forward_actions(
    client: &pluto_client::Client,
    handle: AppHandle<Pluto>,
    tray: async_channel::Receiver<Action>,
) {
    let mut updates = client.subscribe();
    let mut notices = client.notices();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("Pluto GUI event runtime");
        runtime.block_on(async move {
            let initial = state_action(updates.borrow_and_update().clone());
            handle.update(move |app, tx| app.handle(initial, tx));
            loop {
                let action = tokio::select! {
                    event = tray.recv(), if !tray.is_closed() || !tray.is_empty() => {
                        let Ok(action) = event else { continue };
                        action
                    }
                    result = updates.changed() => {
                        if result.is_err() { break; }
                        state_action(updates.borrow_and_update().clone())
                    }
                    result = notices.changed() => {
                        if result.is_err() { break; }
                        let Some(notice) = notices.borrow_and_update().clone() else { continue };
                        Action::Notice(notice)
                    }
                };
                handle.update(move |app, tx| app.handle(action, tx));
            }
        });
    });
}

fn state_action(state: Result<TimerState, String>) -> Action {
    match state {
        Ok(state) => Action::State(state),
        Err(message) if message == pluto_core::i18n::t("status.loading") => Action::Loading,
        Err(message) => Action::Failed(message),
    }
}
