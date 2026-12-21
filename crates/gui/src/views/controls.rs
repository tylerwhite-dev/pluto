use crate::{
    app::{Action, Sender},
    theme::Palette,
};
use gpui::{AnyElement, Hsla, MouseButton, PathBuilder, canvas, div, point, prelude::*, px};

pub trait ClickTarget: InteractiveElement + Styled {
    fn clickable(self) -> Self {
        self.cursor_pointer()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }
}
impl<T: InteractiveElement + Styled> ClickTarget for T {}

pub fn button(
    id: &'static str,
    content: impl IntoElement,
    action: Action,
    tx: &Sender,
    p: Palette,
) -> impl IntoElement {
    let tx = tx.clone();
    div()
        .id(id)
        .size(px(26.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .clickable()
        .text_size(px(17.))
        .text_color(p.muted)
        .hover(move |style| style.bg(p.soft).text_color(p.accent))
        .active(|style| style.opacity(0.65))
        .on_click(move |_, _, _| {
            let _ = tx.try_send(action.clone());
        })
        .child(content)
}

pub enum Symbol {
    Settings,
    Close,
    Play,
    Pause,
    Skip,
}

pub fn icon(symbol: Symbol, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let center = bounds.center();
            let mut path = PathBuilder::stroke(px(1.5));
            let lines: &[&[(f32, f32)]] = match symbol {
                Symbol::Settings => &[
                    &[(-6., -4.), (6., -4.)],
                    &[(-6., 0.), (6., 0.)],
                    &[(-6., 4.), (6., 4.)],
                    &[(-2., -6.), (-2., -2.)],
                    &[(3., -2.), (3., 2.)],
                    &[(-3., 2.), (-3., 6.)],
                ],
                Symbol::Close => &[&[(-4., -4.), (4., 4.)], &[(-4., 4.), (4., -4.)]],
                Symbol::Play => &[&[(-4., -6.), (6., 0.), (-4., 6.), (-4., -6.)]],
                Symbol::Pause => &[&[(-3., -6.), (-3., 6.)], &[(3., -6.), (3., 6.)]],
                Symbol::Skip => &[
                    &[(-5., -5.), (2., 0.), (-5., 5.), (-5., -5.)],
                    &[(5., -5.), (5., 5.)],
                ],
            };
            for line in lines {
                for (i, &(x, y)) in line.iter().enumerate() {
                    let pos = center + point(px(x), px(y));
                    if i == 0 {
                        path.move_to(pos);
                    } else {
                        path.line_to(pos);
                    }
                }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .size_full()
    .into_any_element()
}
