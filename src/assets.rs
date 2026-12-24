//! Recursos embebidos (fondo, icono y fuente K2D) expuestos a GPUI.

use std::borrow::Cow;
use std::sync::Arc;

use anyhow::Result;
use gpui::{App, AssetSource, SharedString};

pub const BACKGROUND: &str = "background.jpg";

const BACKGROUND_BYTES: &[u8] = include_bytes!("../assets/background.jpg");
const ICON_BYTES: &[u8] = include_bytes!("../assets/icons/icon.png");

const FONTS: [&[u8]; 4] = [
    include_bytes!("../assets/fonts/K2D-Regular.ttf"),
    include_bytes!("../assets/fonts/K2D-Medium.ttf"),
    include_bytes!("../assets/fonts/K2D-SemiBold.ttf"),
    include_bytes!("../assets/fonts/K2D-Bold.ttf"),
];

/// Origen de assets embebidos en el binario.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(match path {
            BACKGROUND => Some(Cow::Borrowed(BACKGROUND_BYTES)),
            _ => None,
        })
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

/// Registra las cuatro variantes de K2D en el sistema de texto de GPUI.
pub fn load_fonts(cx: &App) {
    let fonts = FONTS.iter().map(|bytes| Cow::Borrowed(*bytes)).collect();
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        tracing::error!(%error, "no se pudieron cargar las fuentes K2D");
    }
}

/// Icono de la ventana decodificado desde el PNG embebido.
pub fn window_icon() -> Option<Arc<image::RgbaImage>> {
    image::load_from_memory(ICON_BYTES)
        .ok()
        .map(|image| Arc::new(image.to_rgba8()))
}
