//! Descarga, validación e instalación de modpacks `.mrpack` (formato Modrinth).

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use futures_util::{StreamExt, TryStreamExt, stream};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use sha2::Sha512;
use tokio::io::AsyncWriteExt;

use crate::error::{LauncherError, Result};
use crate::gate::{self, PackTicket};
use crate::progress::{EventSink, ProgressTracker};
use crate::settings::{LauncherConfig, LauncherPaths};

const INDEX_FILE: &str = "modrinth.index.json";
const MANIFEST_FILE: &str = ".cyan-manifest.json";
const OVERRIDE_PREFIXES: [&str; 2] = ["overrides/", "client-overrides/"];
const DOWNLOAD_CONCURRENCY: usize = 6;

/// Modpack ya instalado en disco, listo para que Lighty lo arranque.
#[derive(Debug, Clone)]
pub struct InstalledPack {
    pub name: String,
    pub version: String,
    pub version_id: String,
    pub minecraft_version: String,
    pub fabric_loader: String,
    pub instance_dir: PathBuf,
}

#[derive(Debug, Clone, Deserialize)]
struct ModrinthIndex {
    #[serde(rename = "formatVersion")]
    format_version: u32,
    game: String,
    #[serde(rename = "versionId")]
    version_id: String,
    name: String,
    #[serde(default)]
    files: Vec<PackFile>,
    #[serde(default)]
    dependencies: HashMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
struct PackFile {
    path: String,
    #[serde(default)]
    hashes: HashMap<String, String>,
    #[serde(default)]
    env: Option<FileEnv>,
    #[serde(default)]
    downloads: Vec<String>,
    #[serde(rename = "fileSize", default)]
    file_size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
struct FileEnv {
    #[serde(default)]
    client: Option<String>,
}

#[derive(Debug)]
struct ValidatedPack {
    name: String,
    version_id: String,
    minecraft_version: String,
    fabric_loader: String,
    files: Vec<PackFile>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
struct Manifest {
    version: String,
    files: Vec<String>,
}

/// Descarga el pack publicado, lo valida y lo instala en su instancia.
pub async fn prepare_pack(
    paths: &LauncherPaths,
    config: &LauncherConfig,
    client: &reqwest::Client,
    sink: &EventSink,
) -> Result<InstalledPack> {
    sink.stage("Buscando la última versión…");
    let ticket = gate::request_pack_ticket(client, config).await?;
    let archive_path = download_pack_archive(paths, client, &ticket, sink).await?;

    let index = read_index(archive_path.clone()).await?;
    let validated = validate_index(index)?;

    let instance_dir = paths
        .instances_dir()
        .join(sanitize_component(&validated.name));

    let files = validated.files.clone();
    let mut managed = install_files(client, &instance_dir, files, sink).await?;

    // Con la misma versión ya instalada se respetan los archivos que el jugador haya cambiado.
    let keep_existing = installed_version(&instance_dir).as_deref() == Some(&ticket.version);
    let overrides =
        extract_overrides(archive_path, instance_dir.clone(), keep_existing, sink).await?;
    managed.extend(overrides);

    let dir = instance_dir.clone();
    let version = ticket.version.clone();
    tokio::task::spawn_blocking(move || reconcile_manifest(&dir, &version, &managed))
        .await
        .map_err(|e| LauncherError::InvalidPack(format!("tarea de manifiesto falló: {e}")))??;

    Ok(InstalledPack {
        name: validated.name,
        version: ticket.version,
        version_id: validated.version_id,
        minecraft_version: validated.minecraft_version,
        fabric_loader: validated.fabric_loader,
        instance_dir,
    })
}

async fn read_index(archive_path: PathBuf) -> Result<ModrinthIndex> {
    tokio::task::spawn_blocking(move || -> Result<ModrinthIndex> {
        let file = File::open(&archive_path)?;
        let mut archive = zip::ZipArchive::new(file)?;
        let mut entry = archive.by_name(INDEX_FILE).map_err(|_| {
            LauncherError::InvalidPack(format!("el archivo no contiene {INDEX_FILE}"))
        })?;
        let mut raw = String::new();
        entry.read_to_string(&mut raw)?;
        let index: ModrinthIndex = serde_json::from_str(&raw)?;
        Ok(index)
    })
    .await
    .map_err(|e| LauncherError::InvalidPack(format!("lectura del índice falló: {e}")))?
}

fn validate_index(index: ModrinthIndex) -> Result<ValidatedPack> {
    if index.format_version != 1 {
        return Err(LauncherError::InvalidPack(format!(
            "versión de formato {} no soportada (se esperaba 1)",
            index.format_version
        )));
    }
    if index.game != "minecraft" {
        return Err(LauncherError::InvalidPack(format!(
            "juego '{}' no soportado (se esperaba minecraft)",
            index.game
        )));
    }
    for loader in ["forge", "neoforge", "quilt-loader"] {
        if index.dependencies.contains_key(loader) {
            return Err(LauncherError::UnsupportedLoader(loader.to_string()));
        }
    }
    let minecraft_version = index
        .dependencies
        .get("minecraft")
        .cloned()
        .ok_or_else(|| LauncherError::InvalidPack("falta la dependencia 'minecraft'".into()))?;
    let fabric_loader = index
        .dependencies
        .get("fabric-loader")
        .cloned()
        .ok_or_else(|| {
            LauncherError::InvalidPack(
                "el modpack no declara 'fabric-loader' (solo se admite Fabric)".into(),
            )
        })?;
    if index.name.trim().is_empty() {
        return Err(LauncherError::InvalidPack(
            "el modpack no tiene nombre".into(),
        ));
    }
    if index.version_id.trim().is_empty() {
        return Err(LauncherError::InvalidPack(
            "el modpack no tiene versionId".into(),
        ));
    }
    validate_version_token("minecraft", &minecraft_version)?;
    validate_version_token("fabric-loader", &fabric_loader)?;

    let mut files = Vec::with_capacity(index.files.len());
    for mut file in index.files {
        if let Some(env) = &file.env
            && env
                .client
                .as_deref()
                .is_some_and(|v| v.eq_ignore_ascii_case("unsupported"))
        {
            continue;
        }
        validate_relative_path(&file.path)?;
        if file.downloads.is_empty() {
            return Err(LauncherError::InvalidPack(format!(
                "el archivo '{}' no tiene URL de descarga",
                file.path
            )));
        }
        for url in &file.downloads {
            let parsed = url::Url::parse(url).map_err(|e| {
                LauncherError::InvalidPack(format!("URL inválida para '{}': {e}", file.path))
            })?;
            if !matches!(parsed.scheme(), "https" | "http") {
                return Err(LauncherError::InvalidPack(format!(
                    "URL con esquema no permitido para '{}'",
                    file.path
                )));
            }
        }
        validate_hashes(&file)?;
        // Normaliza la ruta para usarla de forma consistente en el manifiesto.
        file.path = normalize_relative_path(&file.path)?;
        files.push(file);
    }

    Ok(ValidatedPack {
        name: index.name.trim().to_string(),
        version_id: index.version_id.trim().to_string(),
        minecraft_version,
        fabric_loader,
        files,
    })
}

fn validate_hashes(file: &PackFile) -> Result<()> {
    let mut verifiable = false;
    for (algorithm, len) in [("sha1", 40), ("sha512", 128)] {
        if let Some(hash) = file.hashes.get(algorithm) {
            if !is_hex_hash(hash, len) {
                return Err(LauncherError::InvalidPack(format!(
                    "{algorithm} inválido para '{}'",
                    file.path
                )));
            }
            verifiable = true;
        }
    }
    if verifiable {
        Ok(())
    } else {
        Err(LauncherError::InvalidPack(format!(
            "el archivo '{}' no tiene SHA-1 ni SHA-512 para verificar",
            file.path
        )))
    }
}

fn validate_version_token(field: &str, value: &str) -> Result<()> {
    let value = value.trim();
    if value.is_empty()
        || value.len() > 64
        || !value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | '_'))
    {
        return Err(LauncherError::InvalidPack(format!(
            "valor inválido para '{field}': '{value}'"
        )));
    }
    Ok(())
}

fn is_hex_hash(hash: &str, len: usize) -> bool {
    hash.len() == len && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Valida y convierte una ruta relativa del pack en un `PathBuf` seguro.
pub fn validate_relative_path(raw: &str) -> Result<PathBuf> {
    if raw.is_empty()
        || raw.contains('\0')
        || raw.contains('\\')
        || raw.contains(':')
        || raw.starts_with('/')
        || raw.eq_ignore_ascii_case(INDEX_FILE)
        || raw
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
    {
        return Err(LauncherError::InvalidPack(format!(
            "ruta de archivo no permitida: '{raw}'"
        )));
    }
    let path = Path::new(raw);
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => {
                let text = part.to_str().ok_or_else(|| {
                    LauncherError::InvalidPack(format!("ruta no UTF-8 en el pack: '{raw}'"))
                })?;
                if text.is_empty() || text == "." || text == ".." {
                    return Err(LauncherError::InvalidPack(format!(
                        "ruta no permitida: '{raw}'"
                    )));
                }
                out.push(text);
            }
            _ => {
                return Err(LauncherError::InvalidPack(format!(
                    "ruta no permitida: '{raw}'"
                )));
            }
        }
    }
    if out.as_os_str().is_empty() {
        return Err(LauncherError::InvalidPack(format!(
            "ruta vacía no permitida: '{raw}'"
        )));
    }
    Ok(out)
}

fn normalize_relative_path(raw: &str) -> Result<String> {
    let path = validate_relative_path(raw)?;
    Ok(path
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/"))
}

fn sanitize_component(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .take(80)
        .collect();
    let trimmed = cleaned.trim_matches('.');
    if trimmed.is_empty() {
        "pack".to_string()
    } else {
        trimmed.to_string()
    }
}

async fn download_pack_archive(
    paths: &LauncherPaths,
    client: &reqwest::Client,
    ticket: &PackTicket,
    sink: &EventSink,
) -> Result<PathBuf> {
    let cache_dir = paths.packs_cache_dir();
    tokio::fs::create_dir_all(&cache_dir).await?;
    let safe_version = sanitize_component(&ticket.version);
    let dest = cache_dir.join(format!("{safe_version}.mrpack"));

    if let Ok(meta) = tokio::fs::metadata(&dest).await {
        let size = meta.len();
        let valid = if let Some(expected) = ticket.sha1.clone() {
            let path = dest.clone();
            tokio::task::spawn_blocking(move || verify_sha1_file(&path, &expected))
                .await
                .unwrap_or(false)
        } else {
            // El archivo solo existe con este nombre tras una descarga completa (rename atómico).
            ticket.size.is_none_or(|expected| expected == size)
        };
        if valid {
            let tracker = ProgressTracker::new(sink.clone(), size, "Modpack en caché");
            tracker.advance(size);
            tracker.flush();
            return Ok(dest);
        }
    }

    sink.stage("Descargando modpack…");
    let response = client
        .get(&ticket.url)
        .timeout(Duration::from_secs(600))
        .send()
        .await?;
    let status = response.status();
    if !status.is_success() {
        return Err(LauncherError::InvalidResponse(format!(
            "descarga del modpack falló: HTTP {}",
            status.as_u16()
        )));
    }

    let total = response.content_length().or(ticket.size).unwrap_or(0);
    let tracker = ProgressTracker::new(sink.clone(), total, "Descargando modpack…");
    let part = cache_dir.join(format!("{safe_version}.mrpack.part"));
    let result: Result<u64> = async {
        let mut file = tokio::fs::File::create(&part).await?;
        let mut hasher = Sha1::new();
        let mut written = 0u64;
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            hasher.update(&chunk);
            file.write_all(&chunk).await?;
            written += chunk.len() as u64;
            tracker.advance(chunk.len() as u64);
        }
        file.flush().await?;
        file.sync_all().await?;
        drop(file);

        if let Some(expected) = &ticket.sha1 {
            let actual = hex::encode(hasher.finalize());
            if !actual.eq_ignore_ascii_case(expected) {
                return Err(LauncherError::InvalidResponse(
                    "el SHA-1 del modpack descargado no coincide".to_string(),
                ));
            }
        }
        tokio::fs::rename(&part, &dest).await?;
        tracker.flush();
        Ok(written)
    }
    .await;

    if result.is_err() {
        let _ = tokio::fs::remove_file(&part).await;
    }
    result.map(|_| dest)
}

fn verify_sha1_file(path: &Path, expected: &str) -> bool {
    let Ok(file) = File::open(path) else {
        return false;
    };
    let mut reader = std::io::BufReader::new(file);
    let mut hasher = Sha1::new();
    let mut buf = [0u8; 16 * 1024];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buf[..n]),
            Err(_) => return false,
        }
    }
    hex::encode(hasher.finalize()).eq_ignore_ascii_case(expected)
}

async fn install_files(
    client: &reqwest::Client,
    instance_dir: &Path,
    files: Vec<PackFile>,
    sink: &EventSink,
) -> Result<HashSet<String>> {
    tokio::fs::create_dir_all(instance_dir).await?;
    let known_total = files.iter().try_fold(0u64, |acc, f| {
        f.file_size.map(|size| acc.saturating_add(size))
    });
    let total = known_total.unwrap_or(0);
    let tracker = ProgressTracker::new(sink.clone(), total, "Comprobando mods…");

    let managed = stream::iter(files.into_iter().map(|file| {
        let tracker = &tracker;
        async move {
            install_one_file(client, instance_dir, &file, tracker).await?;
            Ok::<_, LauncherError>(file.path)
        }
    }))
    .buffer_unordered(DOWNLOAD_CONCURRENCY)
    .try_collect()
    .await?;
    tracker.flush();
    Ok(managed)
}

async fn install_one_file(
    client: &reqwest::Client,
    instance_dir: &Path,
    file: &PackFile,
    tracker: &ProgressTracker,
) -> Result<()> {
    let rel = validate_relative_path(&file.path)?;
    let dest = instance_dir.join(&rel);

    if let Ok(meta) = tokio::fs::metadata(&dest).await
        && meta.is_file()
    {
        let dest_for_check = dest.clone();
        let hashes = file.hashes.clone();
        let valid = tokio::task::spawn_blocking(move || {
            verify_file_hashes(&dest_for_check, &hashes).unwrap_or(false)
        })
        .await
        .unwrap_or(false);
        if valid {
            tracker.advance(meta.len());
            return Ok(());
        }
    }

    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    tracker.set_stage("Descargando mods…");
    let mut last_error = None;
    for url in &file.downloads {
        match download_pack_file(client, url, &dest, &file.hashes, tracker).await {
            Ok(()) => return Ok(()),
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error.unwrap_or_else(|| {
        LauncherError::InvalidPack(format!("sin URL de descarga para '{}'", file.path))
    }))
}

fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest
        .file_name()
        .map_or_default(std::ffi::OsStr::to_os_string);
    name.push(".part");
    dest.with_file_name(name)
}

async fn download_pack_file(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    hashes: &HashMap<String, String>,
    tracker: &ProgressTracker,
) -> Result<()> {
    let part = part_path(dest);
    let result: Result<()> = async {
        let response = client
            .get(url)
            .timeout(Duration::from_secs(600))
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            return Err(LauncherError::InvalidResponse(format!(
                "descarga de '{}' falló: HTTP {}",
                dest.display(),
                status.as_u16()
            )));
        }
        let mut file = tokio::fs::File::create(&part).await?;
        let mut sha1 = Sha1::new();
        let mut sha512 = Sha512::new();
        let mut stream = response.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            sha1.update(&chunk);
            sha512.update(&chunk);
            file.write_all(&chunk).await?;
            tracker.advance(chunk.len() as u64);
        }
        file.flush().await?;
        file.sync_all().await?;
        drop(file);

        verify_digest(hashes, "sha1", &hex::encode(sha1.finalize()))?;
        verify_digest(hashes, "sha512", &hex::encode(sha512.finalize()))?;
        tokio::fs::rename(&part, dest).await?;
        Ok(())
    }
    .await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&part).await;
    }
    result
}

fn verify_digest(hashes: &HashMap<String, String>, algo: &str, actual: &str) -> Result<()> {
    if let Some(expected) = hashes.get(algo)
        && !actual.eq_ignore_ascii_case(expected.trim())
    {
        return Err(LauncherError::InvalidPack(format!(
            "el {algo} de un archivo descargado no coincide"
        )));
    }
    Ok(())
}

fn verify_file_hashes(path: &Path, hashes: &HashMap<String, String>) -> std::io::Result<bool> {
    let file = File::open(path)?;
    let mut reader = std::io::BufReader::new(file);
    let mut sha1 = Sha1::new();
    let mut sha512 = Sha512::new();
    let mut buf = [0u8; 16 * 1024];
    loop {
        let read = reader.read(&mut buf)?;
        if read == 0 {
            break;
        }
        sha1.update(&buf[..read]);
        sha512.update(&buf[..read]);
    }
    let sha1_ok = hashes
        .get("sha1")
        .is_none_or(|expected| hex::encode(sha1.finalize()).eq_ignore_ascii_case(expected.trim()));
    let sha512_ok = hashes.get("sha512").is_none_or(|expected| {
        hex::encode(sha512.finalize()).eq_ignore_ascii_case(expected.trim())
    });
    Ok(sha1_ok && sha512_ok)
}

async fn extract_overrides(
    archive_path: PathBuf,
    instance_dir: PathBuf,
    keep_existing: bool,
    sink: &EventSink,
) -> Result<HashSet<String>> {
    let sink = sink.clone();
    tokio::task::spawn_blocking(move || {
        extract_overrides_blocking(&archive_path, &instance_dir, keep_existing, &sink)
    })
    .await
    .map_err(|e| LauncherError::InvalidPack(format!("extracción falló: {e}")))?
}

fn extract_overrides_blocking(
    archive_path: &Path,
    instance_dir: &Path,
    keep_existing: bool,
    sink: &EventSink,
) -> Result<HashSet<String>> {
    let file = File::open(archive_path)?;
    let mut archive = zip::ZipArchive::new(file)?;

    // Primero calculamos el total para la barra de progreso.
    let mut total = 0u64;
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        if override_entry(&entry).is_some() {
            total = total.saturating_add(entry.size());
        }
    }
    let tracker = ProgressTracker::new(sink.clone(), total, "Extrayendo overrides…");
    let mut managed = HashSet::new();

    // `overrides` primero y `client-overrides` después, para que el específico de cliente gane.
    for prefix in OVERRIDE_PREFIXES {
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let Some(rel) = override_entry(&entry) else {
                continue;
            };
            if !entry.name().starts_with(prefix) {
                continue;
            }
            // Rechaza enlaces simbólicos dentro del zip.
            if entry
                .unix_mode()
                .is_some_and(|mode| (mode & 0o170000) == 0o120000)
            {
                return Err(LauncherError::InvalidPack(format!(
                    "el pack contiene un enlace simbólico no permitido: '{}'",
                    entry.name()
                )));
            }
            let dest = instance_dir.join(&rel);
            if keep_existing && dest.exists() {
                tracker.advance(entry.size());
            } else {
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let mut out = File::create(&dest)?;
                tracker.advance(std::io::copy(&mut entry, &mut out)?);
            }
            managed.insert(
                rel.components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/"),
            );
        }
    }
    tracker.flush();
    Ok(managed)
}

fn override_entry<R: Read>(entry: &zip::read::ZipFile<'_, R>) -> Option<PathBuf> {
    let name = entry.name();
    if entry.is_dir() {
        return None;
    }
    let relative = OVERRIDE_PREFIXES
        .iter()
        .find_map(|prefix| name.strip_prefix(prefix))?;
    if relative.is_empty() {
        return None;
    }
    validate_relative_path(relative).ok()
}

fn installed_version(instance_dir: &Path) -> Option<String> {
    let raw = std::fs::read_to_string(instance_dir.join(MANIFEST_FILE)).ok()?;
    serde_json::from_str::<Manifest>(&raw)
        .ok()
        .map(|manifest| manifest.version)
}

fn reconcile_manifest(instance_dir: &Path, version: &str, managed: &HashSet<String>) -> Result<()> {
    let manifest_path = instance_dir.join(MANIFEST_FILE);
    if let Ok(raw) = std::fs::read_to_string(&manifest_path)
        && let Ok(old) = serde_json::from_str::<Manifest>(&raw)
    {
        for old_path in old.files {
            if managed.contains(&old_path) {
                continue;
            }
            if let Ok(rel) = validate_relative_path(&old_path) {
                let _ = std::fs::remove_file(instance_dir.join(rel));
            }
        }
    }
    let mut files: Vec<String> = managed.iter().cloned().collect();
    files.sort();
    let manifest = Manifest {
        version: version.to_string(),
        files,
    };
    std::fs::write(&manifest_path, serde_json::to_vec_pretty(&manifest)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths_reject_traversal_and_absolute() {
        assert!(validate_relative_path("mods/sodium.jar").is_ok());
        for bad in [
            "../evil.jar",
            "mods/../../evil",
            "/etc/passwd",
            "C:/Windows/system32",
            "mods\\evil.jar",
            "modrinth.index.json",
            "",
            ".",
            "a/./b",
        ] {
            assert!(
                validate_relative_path(bad).is_err(),
                "debió rechazar {bad:?}"
            );
        }
    }

    fn index_with(deps: &[(&str, &str)], files: Vec<PackFile>) -> ModrinthIndex {
        ModrinthIndex {
            format_version: 1,
            game: "minecraft".into(),
            version_id: "1.0.0".into(),
            name: "Prueba".into(),
            files,
            dependencies: deps
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect(),
        }
    }

    fn sample_file(path: &str, client: Option<&str>) -> PackFile {
        PackFile {
            path: path.into(),
            hashes: HashMap::from([("sha1".to_string(), "a".repeat(40))]),
            env: client.map(|c| FileEnv {
                client: Some(c.to_string()),
            }),
            downloads: vec!["https://example.com/file.jar".into()],
            file_size: Some(10),
        }
    }

    #[test]
    fn validation_rejects_other_loaders() {
        let index = index_with(
            &[
                ("minecraft", "1.21.1"),
                ("fabric-loader", "0.16.5"),
                ("forge", "50.0.0"),
            ],
            vec![],
        );
        assert!(matches!(
            validate_index(index),
            Err(LauncherError::UnsupportedLoader(loader)) if loader == "forge"
        ));
    }

    #[test]
    fn validation_requires_fabric_loader() {
        let index = index_with(&[("minecraft", "1.21.1")], vec![]);
        assert!(matches!(
            validate_index(index),
            Err(LauncherError::InvalidPack(_))
        ));
    }

    #[test]
    fn validation_filters_unsupported_client_files() {
        let index = index_with(
            &[("minecraft", "1.21.1"), ("fabric-loader", "0.16.5")],
            vec![
                sample_file("mods/cliente.jar", Some("required")),
                sample_file("mods/servidor.jar", Some("unsupported")),
                sample_file("mods/opcional.jar", None),
            ],
        );
        let validated = validate_index(index).unwrap();
        let paths: Vec<_> = validated.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["mods/cliente.jar", "mods/opcional.jar"]);
    }

    #[test]
    fn validation_rejects_unsafe_file_paths_and_bad_hashes() {
        let deps = [("minecraft", "1.21.1"), ("fabric-loader", "0.16.5")];
        let mut bad_path = sample_file("../evil.jar", None);
        bad_path.path = "../evil.jar".into();
        assert!(matches!(
            validate_index(index_with(&deps, vec![bad_path])),
            Err(LauncherError::InvalidPack(_))
        ));

        let mut bad_hash = sample_file("mods/a.jar", None);
        bad_hash.hashes.insert("sha1".into(), "xyz".into());
        assert!(matches!(
            validate_index(index_with(&deps, vec![bad_hash])),
            Err(LauncherError::InvalidPack(_))
        ));
    }

    #[test]
    fn sanitize_component_strips_unsafe_characters() {
        assert_eq!(sanitize_component("1.0.0-beta/../x"), "1.0.0-beta_.._x");
        assert_eq!(sanitize_component("..."), "pack");
    }
}
