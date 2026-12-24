//! Errores del núcleo del lanzador.

/// Error de cualquier operación del lanzador.
#[derive(Debug, thiserror::Error)]
pub enum LauncherError {
    #[error("No se pudo conectar con el servidor. Revisa tu conexión a internet.")]
    Http(#[source] reqwest::Error),

    #[error("Error de E/S: {0}")]
    Io(#[from] std::io::Error),

    #[error("Error de formato JSON: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Respuesta inválida del servidor: {0}")]
    InvalidResponse(String),

    #[error("Error al leer el modpack: {0}")]
    PackArchive(#[from] zip::result::ZipError),

    #[error("Modpack inválido: {0}")]
    InvalidPack(String),

    #[error("El modpack usa un cargador no soportado ({0}); solo se admite Fabric")]
    UnsupportedLoader(String),

    #[error("Error de autenticación con Microsoft: {0}")]
    Auth(String),

    #[error("Error al lanzar Minecraft: {0}")]
    Launch(String),

    #[error("Error de configuración: {0}")]
    Config(String),

    #[error("No se pudo acceder al llavero del sistema: {0}")]
    Keyring(String),
}

impl From<reqwest::Error> for LauncherError {
    fn from(error: reqwest::Error) -> Self {
        // Las URL internas no ayudan al jugador: el mensaje se muestra sin ellas.
        Self::Http(error.without_url())
    }
}

/// Resultado del lanzador.
pub type Result<T> = std::result::Result<T, LauncherError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn network_errors_hide_the_url() {
        let cause = reqwest::Client::new()
            .get("http://127.0.0.1:1/pack?token=secreto")
            .send()
            .await
            .unwrap_err();
        let error = LauncherError::from(cause);
        assert!(!format!("{error} {error:?}").contains("secreto"));
    }
}
