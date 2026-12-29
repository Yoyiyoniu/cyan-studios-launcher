//! Recursos embebidos (fondo, icono y fuente de píxeles) expuestos a GPUI.

use std::borrow::Cow;
use std::sync::Arc;

use anyhow::Result;
use gpui::{App, AssetSource, SharedString};

pub const BACKGROUND: &str = "background.jpg";
pub const LOGO: &str = "logo.png";
pub const WORDMARK: &str = "wordmark.png";
pub const SWITCH_ON: &str = "switch-on.svg";
pub const SWITCH_OFF: &str = "switch-off.svg";

pub const WINDOW_MINIMIZE: &str = "window-minimize.svg";
pub const WINDOW_MAXIMIZE: &str = "window-maximize.svg";
pub const WINDOW_CLOSE: &str = "window-close.svg";

const BACKGROUND_BYTES: &[u8] = include_bytes!("../assets/background.jpg");
const LOGO_BYTES: &[u8] = include_bytes!("../assets/logo.png");
const WORDMARK_BYTES: &[u8] = include_bytes!("../assets/wordmark.png");
const SWITCH_ON_BYTES: &[u8] = include_bytes!("../assets/switch-on.svg");
const SWITCH_OFF_BYTES: &[u8] = include_bytes!("../assets/switch-off.svg");
const WINDOW_MINIMIZE_BYTES: &[u8] = include_bytes!("../assets/window-minimize.svg");
const WINDOW_MAXIMIZE_BYTES: &[u8] = include_bytes!("../assets/window-maximize.svg");
const WINDOW_CLOSE_BYTES: &[u8] = include_bytes!("../assets/window-close.svg");
const ICON_BYTES: &[u8] = include_bytes!("../assets/icons/icon.png");

/// Imita la letra de Minecraft; licencia OFL en `assets/fonts/LICENSE-monocraft.txt`.
const FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/Monocraft.ttf");

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        [$((
            concat!("icons/", $name, ".png"),
            include_bytes!(concat!("../assets/icons/", $name, ".png")).as_slice(),
        )),*]
    };
}

const ICONS: [(&str, &[u8]); 13] = icons![
    "accounts",
    "copy",
    "launch",
    "launcher",
    "log",
    "minecraft",
    "refresh",
    "settings",
    "shortcut",
    "status-bad",
    "status-good",
    "status-running",
    "viewfolder",
];

/// Origen de assets embebidos en el binario.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(match path {
            BACKGROUND => Some(Cow::Borrowed(BACKGROUND_BYTES)),
            LOGO => Some(Cow::Borrowed(LOGO_BYTES)),
            WORDMARK => Some(Cow::Borrowed(WORDMARK_BYTES)),
            WINDOW_MINIMIZE => Some(Cow::Borrowed(WINDOW_MINIMIZE_BYTES)),
            WINDOW_MAXIMIZE => Some(Cow::Borrowed(WINDOW_MAXIMIZE_BYTES)),
            WINDOW_CLOSE => Some(Cow::Borrowed(WINDOW_CLOSE_BYTES)),
            SWITCH_ON => Some(Cow::Borrowed(SWITCH_ON_BYTES)),
            SWITCH_OFF => Some(Cow::Borrowed(SWITCH_OFF_BYTES)),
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

/// Registra Monocraft en el sistema de texto de GPUI.
pub fn load_fonts(cx: &App) {
    if let Err(error) = cx.text_system().add_fonts(vec![Cow::Borrowed(FONT_BYTES)]) {
        tracing::error!(%error, "no se pudo cargar la fuente Monocraft");
    }
}

/// Icono de la ventana decodificado desde el PNG embebido.
pub fn window_icon() -> Option<Arc<image::RgbaImage>> {
    image::load_from_memory(ICON_BYTES)
        .ok()
        .map(|image| Arc::new(image.to_rgba8()))
}
