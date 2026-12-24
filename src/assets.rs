//! Recursos embebidos (fondo, icono y fuente K2D) expuestos a GPUI.

use std::borrow::Cow;
use std::sync::{Arc, LazyLock};

use anyhow::Result;
use gpui::{App, AssetSource, RenderImage, SharedString};

pub const BACKGROUND: &str = "background.jpg";

const BACKGROUND_BYTES: &[u8] = include_bytes!("../assets/background.jpg");
/// El fondo desenfocado que se ve a través del cristal. Si cambia el fondo, hay que regenerarlo:
/// `magick background.jpg -resize 240x135! -blur 0x7 -modulate 108,125 PNG24:background-blur.png`
const BACKGROUND_BLUR_BYTES: &[u8] = include_bytes!("../assets/background-blur.png");
const ICON_BYTES: &[u8] = include_bytes!("../assets/icons/icon.png");

const FONTS: [&[u8]; 4] = [
    include_bytes!("../assets/fonts/K2D-Regular.ttf"),
    include_bytes!("../assets/fonts/K2D-Medium.ttf"),
    include_bytes!("../assets/fonts/K2D-SemiBold.ttf"),
    include_bytes!("../assets/fonts/K2D-Bold.ttf"),
];

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        [$((
            concat!("icons/", $name, ".svg"),
            include_bytes!(concat!("../assets/icons/", $name, ".svg")).as_slice(),
        )),*]
    };
}

const ICONS: [(&str, &[u8]); 10] = icons![
    "check",
    "circle-alert",
    "copy",
    "external-link",
    "log-in",
    "log-out",
    "play",
    "rotate-cw",
    "settings",
    "x",
];

/// Origen de assets embebidos en el binario.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(match path {
            BACKGROUND => Some(Cow::Borrowed(BACKGROUND_BYTES)),
            _ => ICONS
                .iter()
                .find(|(name, _)| *name == path)
                .map(|(_, bytes)| Cow::Borrowed(*bytes)),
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

/// Escena desenfocada lista para pintar.
pub fn blurred_background() -> Option<Arc<RenderImage>> {
    static IMAGE: LazyLock<Option<Arc<RenderImage>>> = LazyLock::new(|| {
        let mut pixels = image::load_from_memory(BACKGROUND_BLUR_BYTES)
            .ok()?
            .to_rgba8();
        // GPUI espera BGRA.
        for pixel in pixels.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        Some(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
    });
    IMAGE.clone()
}

/// Icono de la ventana decodificado desde el PNG embebido.
pub fn window_icon() -> Option<Arc<image::RgbaImage>> {
    image::load_from_memory(ICON_BYTES)
        .ok()
        .map(|image| Arc::new(image.to_rgba8()))
}
