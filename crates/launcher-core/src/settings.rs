//! Rutas de la aplicación, ajustes persistidos y acceso al llavero.

use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::error::{LauncherError, Result};

const QUALIFIER: &str = "com";
const ORGANIZATION: &str = "CyanStudios";
const APPLICATION: &str = "CyanStudiosLauncher";

const KEYRING_SERVICE: &str = "cyan-studios-launcher";
const KEYRING_REFRESH_TOKEN_USER: &str = "microsoft-refresh-token";

/// Directorios que usa el lanzador.
#[derive(Debug, Clone)]
pub struct LauncherPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
}

impl LauncherPaths {
    /// Descubre las rutas del sistema. `CYAN_LAUNCHER_HOME` permite aislarlas en desarrollo y pruebas.
    pub fn discover() -> Self {
        if let Ok(root) = std::env::var("CYAN_LAUNCHER_HOME")
            && !root.trim().is_empty()
        {
            return Self::from_root(Path::new(&root));
        }
        if let Some(dirs) = ProjectDirs::from(QUALIFIER, ORGANIZATION, APPLICATION) {
            return Self {
                config_dir: dirs.config_dir().to_path_buf(),
                data_dir: dirs.data_dir().to_path_buf(),
                cache_dir: dirs.cache_dir().to_path_buf(),
            };
        }
        let fallback = PathBuf::from(".cyan-studios-launcher");
        Self::from_root(&fallback)
    }

    pub fn from_root(root: &Path) -> Self {
        Self {
            config_dir: root.join("config"),
            data_dir: root.join("data"),
            cache_dir: root.join("cache"),
        }
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config_dir.join("settings.toml")
    }

    pub fn packs_cache_dir(&self) -> PathBuf {
        self.cache_dir.join("packs")
    }

    pub fn instances_dir(&self) -> PathBuf {
        self.data_dir.join("instances")
    }

    pub fn java_dir(&self) -> PathBuf {
        self.data_dir.join("java")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.data_dir.join("logs")
    }

    pub fn log_file(&self) -> PathBuf {
        self.logs_dir().join("latest.log")
    }
}

/// Ajustes no secretos del usuario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub ram_mb: u32,
    /// Ancho y alto de la ventana de Minecraft; `None` deja el tamaño que decida el juego.
    pub resolution: Option<(u32, u32)>,
    pub fullscreen: bool,
    pub minimize_on_play: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ram_mb: 4096,
            resolution: None,
            fullscreen: false,
            minimize_on_play: false,
        }
    }
}

impl Settings {
    /// Argumentos de Minecraft para la ventana del juego; los que no llevan valor van vacíos.
    pub(crate) fn game_arguments(&self) -> Vec<(&'static str, String)> {
        let mut arguments = Vec::new();
        if let Some((width, height)) = self.resolution {
            arguments.push(("width", width.to_string()));
            arguments.push(("height", height.to_string()));
        }
        if self.fullscreen {
            arguments.push(("fullscreen", String::new()));
        }
        arguments
    }

    pub fn load(paths: &LauncherPaths) -> Self {
        let path = paths.settings_file();
        std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| toml::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, paths: &LauncherPaths) -> Result<()> {
        std::fs::create_dir_all(&paths.config_dir)?;
        let raw = toml::to_string_pretty(self).map_err(|e| {
            LauncherError::Config(format!("no se pudieron serializar los ajustes: {e}"))
        })?;
        std::fs::write(paths.settings_file(), raw)?;
        Ok(())
    }
}

fn keyring_entry(user: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, user).map_err(|e| LauncherError::Keyring(e.to_string()))
}

fn load_secret(user: &str) -> Result<Option<String>> {
    match keyring_entry(user)?.get_password() {
        Ok(secret) if !secret.trim().is_empty() => Ok(Some(secret)),
        Ok(_) | Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(LauncherError::Keyring(e.to_string())),
    }
}

fn save_secret(user: &str, secret: &str) -> Result<()> {
    keyring_entry(user)?
        .set_password(secret)
        .map_err(|e| LauncherError::Keyring(e.to_string()))
}

fn clear_secret(user: &str) -> Result<()> {
    match keyring_entry(user)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(LauncherError::Keyring(e.to_string())),
    }
}

pub(crate) fn load_refresh_token() -> Result<Option<String>> {
    load_secret(KEYRING_REFRESH_TOKEN_USER)
}

pub(crate) fn save_refresh_token(token: &str) -> Result<()> {
    save_secret(KEYRING_REFRESH_TOKEN_USER, token)
}

/// Olvida la sesión de Microsoft guardada en el llavero.
pub fn clear_session() -> Result<()> {
    clear_secret(KEYRING_REFRESH_TOKEN_USER)
}

/// Configuración de despliegue del lanzador.
#[derive(Debug, Clone)]
pub struct LauncherConfig {
    pub function_url: String,
    pub azure_client_id: String,
}

/// Worker que entrega el modpack; `CYAN_FUNCTION_URL` lo sustituye para pruebas.
const DEFAULT_FUNCTION_URL: &str = "https://pack-gate.rodrigogibranfl.workers.dev";

/// Aplicación «Cyan Studios Launcher» de Azure. No es secreto: identifica al launcher ante Microsoft.
const DEFAULT_AZURE_CLIENT_ID: &str = "28c4f528-1ab4-4640-8f04-d14ea5652bcc";

impl LauncherConfig {
    /// Lee la configuración de entorno, con los valores por defecto como respaldo.
    pub fn discover() -> Self {
        Self {
            function_url: env_or("CYAN_FUNCTION_URL", DEFAULT_FUNCTION_URL),
            azure_client_id: env_or("CYAN_AZURE_CLIENT_ID", DEFAULT_AZURE_CLIENT_ID),
        }
    }

    pub fn validate_function_url(&self) -> Result<&str> {
        let parsed = url::Url::parse(&self.function_url)
            .map_err(|e| LauncherError::Config(format!("URL de función inválida: {e}")))?;
        match parsed.scheme() {
            "https" => Ok(&self.function_url),
            "http" if parsed.host_str().is_some_and(is_local_host) => Ok(&self.function_url),
            "http" => Err(LauncherError::Config(
                "la URL de la función debe usar HTTPS (HTTP solo para localhost)".to_string(),
            )),
            _ => Err(LauncherError::Config(
                "la URL de la función debe usar https".to_string(),
            )),
        }
    }

    pub fn validate_azure_client_id(&self) -> Result<&str> {
        if self.azure_client_id.is_empty() {
            return Err(LauncherError::Config(
                "falta CYAN_AZURE_CLIENT_ID (client ID de Azure para Microsoft device code)"
                    .to_string(),
            ));
        }
        Ok(&self.azure_client_id)
    }
}

/// Valor de la variable de entorno si no está vacía; si no, `default`. Siempre recortado.
fn env_or(name: &str, default: &str) -> String {
    std::env::var(name)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| default.to_string())
        .trim()
        .to_string()
}

fn is_local_host(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "[::1]" | "::1")
}

/// Memoria RAM total del sistema en MB.
pub fn system_ram_mb() -> u64 {
    use sysinfo::System;
    let mut sys = System::new();
    sys.refresh_memory();
    sys.total_memory() / (1024 * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let paths = LauncherPaths::from_root(dir.path());
        for resolution in [None, Some((1920, 1080))] {
            let settings = Settings {
                ram_mb: 8192,
                resolution,
                fullscreen: true,
                minimize_on_play: true,
            };
            settings.save(&paths).unwrap();
            assert_eq!(Settings::load(&paths), settings);
        }
    }

    #[test]
    fn settings_from_older_versions_keep_their_values() {
        let dir = tempfile::tempdir().unwrap();
        let paths = LauncherPaths::from_root(dir.path());
        std::fs::create_dir_all(&paths.config_dir).unwrap();
        std::fs::write(paths.settings_file(), "ram_mb = 8192\n").unwrap();
        let expected = Settings {
            ram_mb: 8192,
            ..Settings::default()
        };
        assert_eq!(Settings::load(&paths), expected);
    }

    #[test]
    fn window_settings_become_minecraft_arguments() {
        assert_eq!(Settings::default().game_arguments(), []);
        let settings = Settings {
            resolution: Some((1920, 1080)),
            fullscreen: true,
            ..Settings::default()
        };
        let expected = [("width", "1920"), ("height", "1080"), ("fullscreen", "")]
            .map(|(name, value)| (name, value.to_string()));
        assert_eq!(settings.game_arguments(), expected);
    }

    #[test]
    fn works_without_configuring_anything() {
        let config = LauncherConfig::discover();
        assert!(config.validate_function_url().is_ok());
        assert!(config.validate_azure_client_id().is_ok());
    }

    #[test]
    fn config_rejects_insecure_and_missing_urls() {
        let mut config = LauncherConfig {
            function_url: String::new(),
            azure_client_id: "id".into(),
        };
        assert!(config.validate_function_url().is_err());
        config.function_url = "http://example.com/function".into();
        assert!(config.validate_function_url().is_err());
        config.function_url = "http://localhost:3000/function".into();
        assert!(config.validate_function_url().is_ok());
        config.function_url = "https://example.com/function".into();
        assert!(config.validate_function_url().is_ok());
    }
}
