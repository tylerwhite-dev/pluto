use crate::app::Action;
use flowster_core::i18n::t;
use flowster_core::{Mode, Phase, TimerState};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};

pub struct Tray {
    icon: TrayIcon,
    toggle: MenuItem,
    skip: MenuItem,
    previous: Option<(u32, IconStyle)>,
}

impl Tray {
    pub fn new(tx: async_channel::Sender<Action>) -> Result<Self, Box<dyn std::error::Error>> {
        let menu = Menu::new();
        let toggle = MenuItem::with_id("toggle", t("action.start"), true, None);
        let skip = MenuItem::with_id("skip", t("action.skip"), false, None);
        for (id, label) in [
            ("show", t("action.open")),
            ("toggle", ""),
            ("skip", t("action.skip")),
            ("reset", t("action.reset")),
            ("settings", t("settings.title")),
            ("quit", t("action.quit")),
        ] {
            if id == "toggle" {
                menu.append(&toggle)?;
            } else if id == "skip" {
                menu.append(&skip)?;
            } else {
                menu.append(&MenuItem::with_id(id, label, true, None))?;
            }
        }
        let initial = minutes_icon(0, IconStyle::system())?;
        let builder = TrayIconBuilder::new();
        #[cfg(target_os = "macos")]
        let builder = builder.with_icon_templated(initial);
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(initial);
        let icon = builder
            .with_tooltip("Flowster")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()?;
        let menu_tx = tx.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
            let action = match event.id.0.as_str() {
                "show" => Action::Show,
                "toggle" => Action::Toggle,
                "reset" => Action::Reset,
                "skip" => Action::Skip,
                "settings" => Action::Settings,
                "quit" => Action::Quit,
                _ => return,
            };
            let _ = menu_tx.try_send(action);
        })));
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                let _ = tx.try_send(Action::Show);
            }
        }));
        Ok(Self {
            icon,
            toggle,
            skip,
            previous: None,
        })
    }

    pub fn update(&mut self, state: Option<&TimerState>) {
        self.skip
            .set_enabled(state.is_some_and(|s| cfg!(debug_assertions) || s.phase != Phase::Work));
        let (minutes, tooltip) = if let Some(s) = state {
            let phase = match s.phase {
                Phase::Work => t("phase.work"),
                Phase::ShortBreak => t("phase.short_break"),
                Phase::LongBreak => t("phase.long_break"),
            };
            let mode = match s.mode {
                Mode::Running => t("action.pause"),
                Mode::Ready => t("action.start"),
                Mode::Paused => t("action.resume"),
            };
            self.toggle.set_text(mode);
            let left = s.remaining_seconds;
            let suffix = if s.mode == Mode::Paused {
                t("tray.pause_suffix")
            } else {
                ""
            };
            (
                left.div_ceil(60),
                flowster_core::i18n::text(
                    "tray.status",
                    &[
                        ("phase", phase.to_owned()),
                        ("time", format!("{:02}:{:02}", left / 60, left % 60)),
                        ("pause", suffix.to_owned()),
                    ],
                ),
            )
        } else {
            (0, t("tray.error").into())
        };
        let _ = self.icon.set_tooltip(Some(tooltip));
        let style = IconStyle::system();
        if self.previous != Some((minutes, style))
            && let Ok(icon) = minutes_icon(minutes, style)
        {
            #[cfg(target_os = "macos")]
            let result = self.icon.set_icon_templated(Some(icon));
            #[cfg(not(target_os = "macos"))]
            let result = self.icon.set_icon(Some(icon));
            if result.is_ok() {
                self.previous = Some((minutes, style));
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct IconStyle {
    size: u32,
    light_panel: bool,
}

impl IconStyle {
    #[cfg(windows)]
    fn system() -> Self {
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetSystemMetrics(index: i32) -> i32;
        }
        let light_panel = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|key| key.get_value::<u32, _>("SystemUsesLightTheme"))
            .unwrap_or(0)
            != 0;
        // Match SM_CXSMICON to avoid Windows resampling tiny numerals.
        let size = unsafe { GetSystemMetrics(49) }.clamp(16, 128) as u32;
        Self { size, light_panel }
    }

    #[cfg(not(windows))]
    fn system() -> Self {
        Self {
            size: 36,
            light_panel: false,
        }
    }
}

fn minutes_icon(minutes: u32, style: IconStyle) -> Result<Icon, tray_icon::BadIcon> {
    let pixels = render(minutes, style);
    #[cfg(target_os = "macos")]
    return Icon::from_rgba_with_scale(pixels, style.size, style.size, 2.);
    #[cfg(not(target_os = "macos"))]
    Icon::from_rgba(pixels, style.size, style.size)
}

// Numerals share a 5 × 9 grid and one stroke weight. Fit the group as a unit.
fn render(minutes: u32, style: IconStyle) -> Vec<u8> {
    use resvg::{tiny_skia, usvg};
    const DIGITS: [&str; 10] = [
        "M2.5 0Q0 0 0 4.5T2.5 9T5 4.5T2.5 0Z",
        "M0.7 2L3 0V9",
        "M0 2.2C0 -0.9 5 -0.9 5 2.2Q5 3.6 3.6 5L0 9H5",
        "M0 0H5L1.9 3.9C6.5 3.1 6 9 2.5 9Q0.8 9 0 7.5",
        "M4 9V0L0 6H5.4",
        "M5 0H0.6L0.2 4C6.2 1 6.7 9 2.4 9Q0.8 9 0 7.6",
        "M4.6 0.6C2 -1.4 0 1.2 0 5.7C0 10.1 5 10 5 6.3C5 2.9 1 2.7 0 5.6",
        "M0 0H5L1.4 9",
        "M2.5 4.2C-0.7 4.2 -0.7 0 2.5 0S5.7 4.2 2.5 4.2C-0.9 4.2 -0.9 9 2.5 9S5.9 4.2 2.5 4.2Z",
        "M0.4 8.4C3 10.4 5 7.8 5 3.3C5 -1.1 0 -1 0 2.7C0 6.1 4 6.3 5 3.4",
    ];
    let digits = minutes.to_string();
    let (scale, stroke) = match digits.len() {
        1 => (1.12, 1.52),
        2 => (1., 1.55),
        _ => (0.72, 1.5),
    };
    let width = digits.len() as f32 * 8. - 3.;
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" fill="none" stroke="white" stroke-linecap="round" stroke-linejoin="round"><rect x=".65" y=".65" width="18.7" height="18.7" rx="3" stroke-width="1.3"/><g transform="translate(10 10) scale({scale}) translate({} -4.5)" stroke-width="{stroke}">"#,
        -width / 2.
    );
    for (i, digit) in digits.bytes().enumerate() {
        svg.push_str(&format!(
            r#"<path transform="translate({} 0)" d="{}"/>"#,
            i * 8,
            DIGITS[(digit - b'0') as usize]
        ));
    }
    svg.push_str("</g></svg>");
    let tree = usvg::Tree::from_str(&svg, &Default::default()).expect("valid clock icon");
    let mut pixmap = tiny_skia::Pixmap::new(style.size, style.size).unwrap();
    let ratio = style.size as f32 / 20.;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(ratio, ratio),
        &mut pixmap.as_mut(),
    );
    let mut pixels = pixmap.take();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let ink = if style.light_panel || pixel[3] == 0 {
            0
        } else {
            255
        };
        pixel[..3].fill(ink);
    }
    pixels
}

#[test]
fn monochrome_tray() {
    for size in [16, 20, 24, 32] {
        for light_panel in [false, true] {
            for minutes in [5, 25, 45, 180] {
                let pixels = render(minutes, IconStyle { size, light_panel });
                assert_eq!(pixels.len(), (size * size * 4) as usize);
                let rgba = pixels.as_chunks::<4>().0;
                assert!(
                    rgba.iter()
                        .all(|p| p[3] == 0 || p[..3] == [if light_panel { 0 } else { 255 }; 3])
                );
                assert!(rgba.iter().filter(|p| p[3] == 0).count() > rgba.len() / 4);
                assert!(pixels[(size * 2 + 3) as usize] > 200);
            }
        }
    }
}
