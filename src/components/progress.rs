//! Barra de progreso.

use std::time::Duration;

use gpui::{Animation, AnimationExt, AnyElement, Div, IntoElement, div, prelude::*, px, relative};

use crate::theme;

/// Parte de la barra que ocupa el tramo en movimiento.
const SWEEP: f32 = 0.25;

/// Barra con el texto centrado; `fraction = None` muestra un tramo en movimiento.
pub fn progress_bar(id: &'static str, fraction: Option<f32>, text: Option<String>) -> AnyElement {
    let bar = div()
        .relative()
        .overflow_hidden()
        .w_full()
        .h(px(32.))
        .bg(theme::panel())
        .border_2()
        .border_color(theme::outline());
    match fraction {
        Some(value) => bar
            .child(chunk(0., value.clamp(0., 1.)))
            .children(text.map(|text| {
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(text)
            }))
            .into_any_element(),
        None => bar
            .with_animation(
                id,
                Animation::new(Duration::from_millis(1800)).repeat(),
                |bar, delta| bar.child(chunk(delta * (1. + SWEEP) - SWEEP, SWEEP)),
            )
            .into_any_element(),
    }
}

/// Tramo lleno; `start` y `width` son fracciones de la barra.
fn chunk(start: f32, width: f32) -> Div {
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .left(relative(start))
        .w(relative(width))
        .bg(theme::accent())
        // Vacío no debe verse: el borde ocuparía 4px.
        .when(width > 0., |chunk| {
            chunk.border_2().border_color(theme::accent_edge())
        })
}
