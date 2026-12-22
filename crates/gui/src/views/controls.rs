use crate::{
    app::{Action, Pluto},
    theme::Palette,
};
use rune::{Color, El, el, text, tok::type_};

pub fn label(value: impl Into<String>, size: f32, color: Color) -> El {
    text(value.into())
        .font(rune::tok::TextStyle {
            size,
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
