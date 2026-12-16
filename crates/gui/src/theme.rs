use flowster_core::{Settings, Theme};
use gpui::{Hsla, WindowAppearance, rgb};

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Hsla,
    pub fg: Hsla,
    pub muted: Hsla,
    pub soft: Hsla,
    pub accent: Hsla,
    pub dot: Hsla,
}

impl Palette {
    pub fn new(s: Settings, appearance: WindowAppearance) -> Self {
        let dark = match s.theme {
            Theme::Light => false,
            Theme::Dark => true,
            Theme::System => matches!(
                appearance,
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        };
        let (bg, fg, muted) = if dark {
            (0x191c20, 0xf5f6f7, 0xb0b9c3)
        } else {
            (0xffffff, 0x1c1c1c, 0x596668)
        };
        let mut accent: Hsla = rgb(s.accent).into();
        accent.l = if dark {
            accent.l.max(0.65)
        } else {
            accent.l.min(0.43)
        };
        let bg: Hsla = rgb(bg).into();
        Self {
            bg,
            fg: rgb(fg).into(),
            muted: rgb(muted).into(),
            accent,
            soft: bg.blend(accent.opacity(0.12)),
            dot: bg.blend(accent.opacity(0.25)),
        }
    }
}
