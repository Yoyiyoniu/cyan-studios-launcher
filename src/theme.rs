//! Paleta y tipografía: la luz de la superficie sobre un fondo marino profundo.

use gpui::{Hsla, rgb, rgba};

pub const FONT: &str = "K2D";

/// Texto principal.
pub fn text() -> Hsla {
    rgb(0xf1fbfc).into()
}

/// Texto secundario.
pub fn text_muted() -> Hsla {
    rgb(0xb8d3da).into()
}

/// Texto sobre el acento.
pub fn on_accent() -> Hsla {
    rgb(0x04222b).into()
}

/// Fondo base, visible solo mientras carga la imagen.
pub fn abyss() -> Hsla {
    rgb(0x04141c).into()
}

/// Luz de la superficie: acción principal, selección y progreso.
pub fn accent() -> Hsla {
    rgb(0x72e8ea).into()
}

/// Acento al pasar el ratón.
pub fn accent_hover() -> Hsla {
    rgb(0xa4f3f1).into()
}

/// Selección translúcida.
pub fn accent_soft() -> Hsla {
    rgba(0x72e8ea33).into()
}

/// Relleno de controles sobre el cristal.
pub fn control() -> Hsla {
    rgba(0xffffff14).into()
}

/// Relleno de controles al pasar el ratón.
pub fn control_hover() -> Hsla {
    rgba(0xffffff26).into()
}

/// Hueco hundido en el cristal: carriles y casillas.
pub fn well() -> Hsla {
    rgba(0x02101780).into()
}

/// Canto del cristal.
pub fn edge() -> Hsla {
    rgba(0xd8f6fa33).into()
}

/// Velo sobre la escena cuando hay un diálogo.
pub fn scrim() -> Hsla {
    rgba(0x020c1299).into()
}

/// Listo; verde de las algas.
pub fn success() -> Hsla {
    rgb(0x8fe3a8).into()
}

/// Error; coral.
pub fn danger() -> Hsla {
    rgb(0xff9a90).into()
}

/// Aviso; arena.
pub fn warning() -> Hsla {
    rgb(0xffd394).into()
}
