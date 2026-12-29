//! Piezas de Ore UI: paneles, grupos y marcos de píxel, calcados de las imágenes del tema.

use gpui::{BoxShadow, Div, Hsla, Styled, div, prelude::*, px, rgb};

use crate::theme;

/// Colores de una pieza en un estado; `lip` es el color y el alto del canto inferior que le da volumen.
#[derive(Clone, Copy)]
pub struct Look {
    fill: u32,
    edge: u32,
    lip: Option<(u32, f32)>,
}

impl Look {
    pub const fn raised(fill: u32, edge: u32, lip: u32) -> Self {
        Self {
            fill,
            edge,
            lip: Some((lip, 4.)),
        }
    }

    /// Con el canto fino de las piezas pequeñas.
    pub const fn thin(fill: u32, edge: u32, lip: u32) -> Self {
        Self {
            fill,
            edge,
            lip: Some((lip, 2.)),
        }
    }

    pub const fn flat(fill: u32, edge: u32) -> Self {
        Self {
            fill,
            edge,
            lip: None,
        }
    }

    /// Viste una pieza que ya tiene el contorno de 2px; las sombras se miden desde fuera de él.
    pub fn apply<S: Styled>(self, piece: S) -> S {
        let ring = |bottom: f32, color: u32| {
            BoxShadow::new(px(0.), px(-bottom), Hsla::from(rgb(color))).inset()
        };
        let mut frame = vec![ring(0., self.edge).spread_radius(px(4.))];
        if let Some((lip, height)) = self.lip {
            frame.push(ring(height + 4., self.edge));
            frame.push(ring(height + 2., lip));
        }
        piece.bg(rgb(self.fill)).shadow(frame)
    }
}

/// Barra o lista de la ventana.
pub fn panel() -> Div {
    div()
        .bg(theme::panel())
        .border_2()
        .border_color(theme::control())
}

/// Grupo de ajustes con su título encima.
pub fn group(name: &'static str, content: Div) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(name)
        .child(panel().p_3().child(content.flex().flex_col().gap_3()))
}

/// Casilla hundida de Ore UI: inicial del avatar, letras del código y campo de memoria.
pub fn field() -> Div {
    div()
        .bg(theme::panel())
        .border_2()
        .border_color(theme::outline())
        .shadow(vec![
            BoxShadow::new(px(0.), px(6.), theme::window()).inset(),
        ])
}
