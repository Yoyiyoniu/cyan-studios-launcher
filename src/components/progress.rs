//! Progreso que se coloca bloque a bloque.

use std::time::Duration;

use gpui::{Animation, AnimationExt, AnyElement, Div, IntoElement, div, prelude::*, px};

use crate::theme;

const BLOCKS: u8 = 48;
/// Bloques encendidos del tramo que recorre la fila cuando no se sabe el total.
const SWEEP: f32 = 10.;

/// Fila de bloques; `fraction = None` muestra un tramo en movimiento.
pub fn progress_blocks(id: &'static str, fraction: Option<f32>) -> AnyElement {
    let row = div().flex().w_full().gap(px(3.));
    match fraction {
        Some(value) => {
            let placed = value.clamp(0., 1.) * f32::from(BLOCKS);
            row.children(blocks(move |index| placed - index))
                .into_any_element()
        }
        None => row
            .with_animation(
                id,
                Animation::new(Duration::from_millis(1800)).repeat(),
                |row, delta| {
                    let head = delta * (f32::from(BLOCKS) + SWEEP);
                    row.children(blocks(move |index| {
                        let behind = head - index;
                        if behind > SWEEP {
                            0.
                        } else {
                            behind.min(1.) * (1. - behind / SWEEP)
                        }
                    }))
                },
            )
            .into_any_element(),
    }
}

/// `light` da la intensidad de cada bloque; se limita a 0..1.
fn blocks(light: impl Fn(f32) -> f32) -> impl Iterator<Item = Div> {
    (0..BLOCKS).map(move |index| {
        div()
            .flex_1()
            .h(px(10.))
            .rounded(px(2.))
            .bg(theme::well())
            .child(
                div()
                    .size_full()
                    .rounded(px(2.))
                    .bg(theme::accent())
                    .opacity(light(f32::from(index)).clamp(0., 1.)),
            )
    })
}
