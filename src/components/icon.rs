//! Iconos de «Ore UI Icon Pack», de `LOLCATpl` (licencia MIT, en `assets/icons/LICENSE-ore-ui-icons.txt`).

use gpui::{Img, Styled, img, px};

/// Icono de 24px; `name` es el archivo de `assets/icons` sin extensión.
pub fn icon(name: &str) -> Img {
    img(format!("icons/{name}.png")).size(px(24.)).flex_none()
}
