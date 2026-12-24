//! Cliente del Worker de Cloudflare que indica qué modpack está publicado.

use std::time::Duration;

use serde::Deserialize;

use crate::error::{LauncherError, Result};
use crate::settings::LauncherConfig;

/// Datos del modpack publicado.
#[derive(Debug, Clone)]
pub struct PackTicket {
    pub url: String,
    pub version: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct RawTicket {
    url: String,
    version: String,
    #[serde(default)]
    sha1: Option<String>,
    #[serde(default)]
    size: Option<u64>,
}

impl RawTicket {
    fn validate(self) -> Result<PackTicket> {
        let parsed = url::Url::parse(&self.url).map_err(|e| {
            LauncherError::InvalidResponse(format!("URL de descarga inválida: {e}"))
        })?;
        if !matches!(parsed.scheme(), "https" | "http") {
            return Err(LauncherError::InvalidResponse(
                "la URL de descarga debe usar http(s)".to_string(),
            ));
        }
        if self.version.trim().is_empty() {
            return Err(LauncherError::InvalidResponse(
                "la función no devolvió la versión del pack".to_string(),
            ));
        }
        let sha1 = self
            .sha1
            .map(|value| value.trim().to_ascii_lowercase())
            .filter(|value| !value.is_empty());
        if let Some(hash) = &sha1
            && (hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(LauncherError::InvalidResponse(
                "SHA-1 del pack inválido".to_string(),
            ));
        }
        Ok(PackTicket {
            url: self.url,
            version: self.version.trim().to_string(),
            sha1,
            size: self.size,
        })
    }
}

/// Pregunta qué versión del modpack está publicada y de dónde descargarla.
pub async fn request_pack_ticket(
    client: &reqwest::Client,
    config: &LauncherConfig,
) -> Result<PackTicket> {
    let function_url = config.validate_function_url()?;

    let response = client
        .get(function_url)
        .header(reqwest::header::ACCEPT, "application/json")
        .timeout(Duration::from_secs(20))
        .send()
        .await?;

    let status = response.status();
    if !status.is_success() {
        return Err(LauncherError::InvalidResponse(format!(
            "la función respondió HTTP {}",
            status.as_u16()
        )));
    }

    let raw: RawTicket = response.json().await?;
    raw.validate()
}
