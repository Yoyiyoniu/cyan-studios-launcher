//! Paleta y tipografía de «Ore UI - Dark Amethyst», el tema de Prism Launcher de Nursultan Akim
//! (licencia MIT, en `assets/LICENSE-ore-ui-theme.txt`).

use gpui::{Hsla, Pixels, px, rgb, rgba};

pub const FONT: &str = "Monocraft";

// Monocraft se dibuja en una rejilla de 9 px: sus múltiplos salen nítidos. El texto pequeño mide
// 1,5 módulos (13,5 px) porque a 9 px no se lee y a 18 px no cabe.
pub const TEXT_SMALL: Pixels = px(13.5);
pub const TEXT_BODY: Pixels = px(18.);
pub const TEXT_TITLE: Pixels = px(27.);

/// Texto principal.
pub fn text() -> Hsla {
    rgb(0xffffff).into()
}

/// Texto secundario.
pub fn text_muted() -> Hsla {
    rgb(0x959698).into()
}

/// Texto de los controles desactivados.
pub fn text_disabled() -> Hsla {
    rgb(0x737476).into()
}

/// Aviso.
pub fn warning() -> Hsla {
    rgb(0xfddc69).into()
}

/// Fondo del botón de cerrar la ventana al pasar el ratón.
pub fn danger() -> Hsla {
    rgb(0xc93636).into()
}

/// Contorno negro de las piezas.
pub fn outline() -> Hsla {
    rgb(0x0e0e0f).into()
}

/// Fondo de ventanas y diálogos.
pub fn window() -> Hsla {
    rgb(0x1c1d1d).into()
}

/// Fondo de barras, listas y grupos.
pub fn panel() -> Hsla {
    rgb(0x2a2b2c).into()
}

/// Borde de los paneles y relleno de los controles.
pub fn control() -> Hsla {
    rgb(0x39393b).into()
}

/// Borde de los controles.
pub fn control_edge() -> Hsla {
    rgb(0x47484a).into()
}

/// Amatista: acción principal y progreso.
pub fn accent() -> Hsla {
    rgb(0x491ac0).into()
}

/// Borde de las piezas amatista.
pub fn accent_edge() -> Hsla {
    rgb(0x5c2dd5).into()
}

/// Velo sobre la ventana cuando hay un diálogo.
pub fn scrim() -> Hsla {
    rgba(0x0e0e0fb3).into()
}
