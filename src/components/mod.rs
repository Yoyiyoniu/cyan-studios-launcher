//! Componentes visuales reutilizables.

pub mod button;
pub mod modal;
pub mod progress;

use std::time::Duration;

use gpui::{Animation, AnimationExt, Hsla, IntoElement, div, prelude::*, pulsating_between, px};

/// Punto que respira; se usa como indicador de actividad.
pub fn pulsing_dot(id: &'static str, color: Hsla) -> impl IntoElement {
    div().size(px(8.)).rounded_full().bg(color).with_animation(
        id,
        Animation::new(Duration::from_millis(1200))
            .repeat()
            .with_easing(pulsating_between(0.35, 1.0)),
        gpui::Styled::opacity,
    )
}
