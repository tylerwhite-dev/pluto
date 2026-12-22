use pluto_core::{Settings, Theme};
use rune::Color;

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color,
    pub fg: Color,
    pub muted: Color,
    pub soft: Color,
    pub accent: Color,
    pub dot: Color,
}

impl Palette {
    pub fn new(settings: Settings, system_dark: bool) -> Self {
        let dark = match settings.theme {
            Theme::Light => false,
            Theme::Dark => true,
            Theme::System => system_dark,
        };
        let (bg, fg, muted) = if dark {
            (0x191c20, 0xf5f6f7, 0xb0b9c3)
        } else {
            (0xffffff, 0x1c1c1c, 0x596668)
        };
        let bg = Color::srgb(bg);
        let accent = Color::srgb(settings.accent).mix(
            Color::srgb(if dark { 0xffffff } else { 0x000000 }),
            if dark { 0.30 } else { 0.12 },
        );
        Self {
            bg,
            fg: Color::srgb(fg),
            muted: Color::srgb(muted),
            accent,
            soft: bg.mix(accent, 0.12),
            dot: bg.mix(accent, 0.25),
        }
    }
}
