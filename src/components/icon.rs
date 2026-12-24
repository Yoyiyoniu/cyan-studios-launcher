//! Iconos de Lucide (licencia ISC, en `assets/icons/LICENSE-lucide.txt`).

use gpui::{Hsla, Styled, Svg, px, svg};

/// Icono de 18px; `name` es el archivo de `assets/icons` sin extensión.
pub fn icon(name: &str, color: Hsla) -> Svg {
    svg()
        .path(format!("icons/{name}.svg"))
        .size(px(18.))
        .flex_none()
        .text_color(color)
}
