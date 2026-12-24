//! Paleta y tipografía derivadas de Cyan Studios Launcher (CSL).

use gpui::{Hsla, rgb, rgba};

pub const FONT: &str = "K2D";

/// Texto principal.
pub fn text() -> Hsla {
    rgba(0xffffffff).into()
}

/// Texto secundario.
pub fn text_muted() -> Hsla {
    rgba(0xd6eef2c4).into()
}

/// Cian característico de CSL.
pub fn cyan() -> Hsla {
    rgb(0x5fe6f2).into()
}

/// Cian claro para brillos y degradados.
pub fn cyan_light() -> Hsla {
    rgb(0xa9f4fa).into()
}

/// Borde translúcido con tinte cian.
pub fn border() -> Hsla {
    rgba(0x8eeaf44d).into()
}

/// Borde tenue para separadores.
pub fn border_faint() -> Hsla {
    rgba(0xffffff1f).into()
}

/// Fondo base (darkslategrey de CSL).
pub fn slate() -> Hsla {
    rgb(0x2f4f4f).into()
}

/// Barra de navegación `rgba(24, 126, 149, 0.5)`.
pub fn nav() -> Hsla {
    rgba(0x187e9580).into()
}

/// Panel de progreso translúcido.
pub fn panel() -> Hsla {
    rgba(0x08191fe6).into()
}

/// Superficie de modales.
pub fn modal() -> Hsla {
    rgba(0x0a1b22fa).into()
}

/// Superficie del código de Microsoft.
pub fn field() -> Hsla {
    rgba(0xffffff12).into()
}

/// Botón principal `#1e1e1e` de CSL.
pub fn button() -> Hsla {
    rgb(0x1e1e1e).into()
}

/// Hover del botón principal.
pub fn button_hover() -> Hsla {
    rgb(0x2a2a2a).into()
}

/// Fondo de chips y botones secundarios.
pub fn chip() -> Hsla {
    rgba(0xffffff14).into()
}

/// Fondo de chip activo.
pub fn chip_active() -> Hsla {
    rgba(0x5fe6f22e).into()
}

/// Velo oscuro sobre el fondo.
pub fn scrim() -> Hsla {
    rgba(0x020a0ee0).into()
}

/// Texto de error.
pub fn danger() -> Hsla {
    rgb(0xff9c94).into()
}

/// Aviso (llavero, configuración).
pub fn warning() -> Hsla {
    rgb(0xffd68a).into()
}
