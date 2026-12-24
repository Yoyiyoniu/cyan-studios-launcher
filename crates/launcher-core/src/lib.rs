//! Núcleo del Cyan Studios Launcher: modpacks, autenticación y lanzamiento.
//!
//! No depende de GPUI: toda la lógica es testeable y reutilizable desde cualquier UI.

pub mod engine;
pub mod error;
pub mod gate;
pub mod pack;
pub mod progress;
pub mod settings;

pub use engine::Account;
pub use error::{LauncherError, Result};
pub use pack::{InstalledPack, prepare_pack};
pub use progress::{CoreEvent, EventSink};
pub use settings::{LauncherConfig, LauncherPaths, Settings, clear_session, system_ram_mb};
