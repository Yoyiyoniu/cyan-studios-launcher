//! Cara del jugador recortada de su skin de Mojang.

use std::io::Cursor;
use std::sync::Arc;

use anyhow::{Context as _, Result};
use base64::prelude::{BASE64_STANDARD, Engine as _};
use gpui::{Image, ImageFormat};
use image::imageops::{self, FilterType};

const PROFILE_URL: &str = "https://sessionserver.mojang.com/session/minecraft/profile";

pub async fn fetch(client: &reqwest::Client, uuid: &str) -> Result<Arc<Image>> {
    let profile: serde_json::Value =
        get(client, &format!("{PROFILE_URL}/{}", uuid.replace('-', "")))
            .await?
            .json()
            .await?;
    let encoded = profile["properties"]
        .as_array()
        .and_then(|properties| properties.iter().find(|entry| entry["name"] == "textures"))
        .and_then(|entry| entry["value"].as_str())
        .context("el perfil no tiene texturas")?;
    let textures: serde_json::Value = serde_json::from_slice(&BASE64_STANDARD.decode(encoded)?)?;
    let skin_url = textures["textures"]["SKIN"]["url"]
        .as_str()
        .context("el perfil no tiene skin")?
        .replacen("http://", "https://", 1);
    let skin = get(client, &skin_url).await?.bytes().await?;
    Ok(Arc::new(Image::from_bytes(ImageFormat::Png, face(&skin)?)))
}

async fn get(client: &reqwest::Client, url: &str) -> reqwest::Result<reqwest::Response> {
    client.get(url).send().await?.error_for_status()
}

/// Cara (8,8) con la capa del sombrero (40,8) encima, ampliada sin difuminar.
fn face(skin: &[u8]) -> Result<Vec<u8>> {
    let skin = image::load_from_memory(skin)?.to_rgba8();
    anyhow::ensure!(
        skin.width() >= 64 && skin.height() >= 16,
        "skin de tamaño inesperado"
    );
    let mut face = imageops::crop_imm(&skin, 8, 8, 8, 8).to_image();
    let hat = imageops::crop_imm(&skin, 40, 8, 8, 8).to_image();
    imageops::overlay(&mut face, &hat, 0, 0);
    let mut png = Cursor::new(Vec::new());
    imageops::resize(&face, 72, 72, FilterType::Nearest)
        .write_to(&mut png, image::ImageFormat::Png)?;
    Ok(png.into_inner())
}
