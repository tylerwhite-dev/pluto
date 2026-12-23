use crate::{
    app::{Action, Pluto},
    theme::Palette,
};
use rune::{Color, El, el, row, text, tok::type_};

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
    el().key(key)
        .role("button")
        .focusable(true)
        .no_window_drag()
        .center()
        .padding(6.0)
        .radius(16.0)
        .fill(p.soft)
        .hover(p.dot)
        .child(label(value, 14.0, p.fg))
        .on_press(move |app: &mut Pluto, tx: &mut rune::Tx| {
            app.handle(action.clone(), tx);
        })
}

pub fn round_button(
    key: &'static str,
    symbol: &'static str,
    action: Action,
    p: Palette,
    diameter: f32,
) -> El {
    button(key, symbol, action, p)
        .size(diameter, diameter)
        .radius(diameter / 2.0)
}
