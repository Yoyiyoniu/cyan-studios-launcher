//! Barra de progreso con estado determinado e indeterminado.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt, IntoElement, div, linear_color_stop, linear_gradient, prelude::*, px,
    relative, rgba,
};

use crate::theme;

/// Barra redondeada; `fraction = None` muestra un segmento animado.
pub fn progress_bar(id: &'static str, fraction: Option<f32>) -> impl IntoElement {
    let track = div()
        .relative()
        .w_full()
        .h(px(8.))
        .rounded_full()
        .bg(rgba(0xffffff1f))
        .overflow_hidden();

    let gradient = linear_gradient(
        90.,
        linear_color_stop(theme::cyan(), 0.),
        linear_color_stop(theme::cyan_light(), 1.),
    );

    match fraction {
        Some(value) => {
            let width = value.clamp(0., 1.);
            track.child(
                div()
                    .h_full()
                    .w(relative(width))
                    .rounded_full()
                    .bg(gradient),
            )
        }
        None => track.child(
            div()
                .absolute()
                .top_0()
                .h_full()
                .w(relative(0.32))
                .rounded_full()
                .bg(gradient)
                .with_animation(
                    id,
                    Animation::new(Duration::from_millis(1300))
                        .repeat()
                        .with_easing(gpui::linear),
                    |element, delta| element.left(relative(delta * 0.72)),
                ),
        ),
    }
}
