use crate::{
    app::{Action, Pluto},
    theme::Palette,
};
use rune::{Color, El, LineCap, Shape, canvas, el, row, text, tok::type_};

#[derive(Clone, Copy)]
pub enum Icon {
    Back,
    Close,
    Settings,
    Play,
    Pause,
    Reset,
    Skip,
    Plus,
    Minus,
}

impl Icon {
    fn svg(self) -> &'static str {
        match self {
            Self::Back => include_str!("../../assets/tabler/arrow-left.svg"),
            Self::Close => include_str!("../../assets/tabler/x.svg"),
            Self::Settings => include_str!("../../assets/tabler/adjustments-horizontal.svg"),
            Self::Play => include_str!("../../assets/tabler/player-play.svg"),
            Self::Pause => include_str!("../../assets/tabler/player-pause.svg"),
            Self::Reset => include_str!("../../assets/tabler/rotate-clockwise.svg"),
            Self::Skip => include_str!("../../assets/tabler/player-skip-forward.svg"),
            Self::Plus => include_str!("../../assets/tabler/plus.svg"),
            Self::Minus => include_str!("../../assets/tabler/minus.svg"),
        }
    }
}

pub const SCREEN_PADDING: f32 = 8.0;
pub const HEADER_HEIGHT: f32 = 28.0;
pub const HEADER_BUTTON: f32 = 26.0;

pub fn screen_header(left: El, middle: El, right: El) -> El {
    row()
        .w_full()
        .h(HEADER_HEIGHT)
        .center_y()
        .gap(8.0)
        .window_drag()
        .child(left)
        .child(middle)
        .child(right)
}

pub fn label(value: impl Into<String>, size: f32, color: Color) -> El {
    text(value.into())
        .font(rune::tok::TextStyle {
            size,
            ..type_::BODY
        })
        .color(color)
}

pub fn tabular_label(value: impl Into<String>, size: f32, color: Color) -> El {
    text(value.into())
        .font(rune::tok::TextStyle {
            size,
            features: "'tnum' 1",
            ..type_::BODY
        })
        .color(color)
}

pub fn button(key: &'static str, value: impl Into<String>, action: Action, p: Palette) -> El {
    button_with_label(key, label(value, 14.0, p.fg), action, p)
}

fn button_with_label(key: &'static str, content: El, action: Action, p: Palette) -> El {
    el().key(key)
        .role("button")
        .focusable(true)
        .no_window_drag()
        .center()
        .padding(6.0)
        .radius(16.0)
        .fill(p.soft)
        .hover(p.dot)
        .child(content)
        .on_press(move |app: &mut Pluto, tx: &mut rune::Tx| {
            app.handle(action.clone(), tx);
        })
}

pub fn round_button(
    key: &'static str,
    icon: Icon,
    action: Action,
    p: Palette,
    diameter: f32,
) -> El {
    let mut shape = Shape::new().view_box(24.0, 24.0);
    let stroke = if matches!(icon, Icon::Settings) {
        1.0
    } else {
        1.5
    };
    for path in icon.svg().split("<path d=\"").skip(1) {
        if let Some((path, _)) = path.split_once('"') {
            shape = shape.stroke_svg(path, stroke, LineCap::Round, p.fg);
        }
    }
    button_with_label(key, canvas(shape).size(16.0, 16.0), action, p)
        .label(match icon {
            Icon::Back => "Back",
            Icon::Close => "Close",
            Icon::Settings => "Settings",
            Icon::Play => "Start",
            Icon::Pause => "Pause",
            Icon::Reset => "Reset",
            Icon::Skip => "Skip",
            Icon::Plus => "Increase",
            Icon::Minus => "Decrease",
        })
        .padding(0.0)
        .size(diameter, diameter)
        .radius(diameter / 2.0)
}
