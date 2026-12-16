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
        .on_click(move |_, _, _| {
            let _ = tx.try_send(action.clone());
        })
        .child(content)
}

pub enum Symbol {
    Close,
    Play,
    Pause,
    Skip,
    Minus,
    Pin,
}

pub fn icon(symbol: Symbol, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let center = bounds.center();
            let mut path = PathBuilder::stroke(px(1.5));
            let lines: &[&[(f32, f32)]] = match symbol {
                Symbol::Close => &[&[(-4., -4.), (4., 4.)], &[(-4., 4.), (4., -4.)]],
                Symbol::Minus => &[&[(-5., 0.), (5., 0.)]],
                Symbol::Play => &[&[(-4., -6.), (6., 0.), (-4., 6.), (-4., -6.)]],
                Symbol::Pause => &[&[(-3., -6.), (-3., 6.)], &[(3., -6.), (3., 6.)]],
                Symbol::Skip => &[
                    &[(-5., -5.), (2., 0.), (-5., 5.), (-5., -5.)],
                    &[(5., -5.), (5., 5.)],
                ],
                Symbol::Pin => &[
                    &[(-4., -6.), (4., -6.)],
                    &[
                        (-3., -6.),
                        (-3., -1.),
                        (-5., 2.),
                        (5., 2.),
                        (3., -1.),
                        (3., -6.),
                    ],
                    &[(0., 2.), (0., 7.)],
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
