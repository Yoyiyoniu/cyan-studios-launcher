use std::io::{Cursor, Write};
use std::time::{Duration, Instant};

use launcher_core::progress::{CoreEvent, EventSink};
use launcher_core::settings::{LauncherConfig, LauncherPaths};
use launcher_core::{LauncherError, prepare_pack};
use sha1::{Digest, Sha1};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};
use zip::write::SimpleFileOptions;

fn sha1_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn sha512_hex(bytes: &[u8]) -> String {
    use sha2::{Digest as _, Sha512};
    let mut hasher = Sha512::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn build_pack(base_url: &str, mod_bytes: &[u8]) -> Vec<u8> {
    let index = serde_json::json!({
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": "1.0.0",
        "name": "Cyantunieland",
        "dependencies": {
            "minecraft": "1.21.1",
            "fabric-loader": "0.16.5"
        },
        "files": [
            {
                "path": "mods/example.jar",
                "hashes": {
                    "sha1": sha1_hex(mod_bytes),
                    "sha512": sha512_hex(mod_bytes)
                },
                "env": { "client": "required", "server": "required" },
                "downloads": [format!("{base_url}/mods/example.jar")],
                "fileSize": mod_bytes.len()
            },
            {
                "path": "mods/cached.jar",
                "hashes": { "sha1": sha1_hex(b"cached") },
                "downloads": [format!("{base_url}/mods/cached.jar")],
                "fileSize": 6
            },
            {
                "path": "mods/only-server.jar",
                "hashes": { "sha1": "a".repeat(40) },
                "env": { "client": "unsupported", "server": "required" },
                "downloads": [format!("{base_url}/mods/only-server.jar")],
                "fileSize": 10
            }
        ]
    });

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    writer.start_file("modrinth.index.json", options).unwrap();
    writer
        .write_all(serde_json::to_string(&index).unwrap().as_bytes())
        .unwrap();
    // El orden del zip no debe decidir quién gana: `client-overrides` va antes a propósito.
    writer
        .start_file("client-overrides/config/cyan.txt", options)
        .unwrap();
    writer.write_all(b"from-client-overrides").unwrap();
    writer
        .start_file("overrides/config/cyan.txt", options)
        .unwrap();
    writer.write_all(b"from-overrides").unwrap();
    writer.finish().unwrap().into_inner()
}

#[tokio::test]
async fn prepare_pack_downloads_verifies_and_installs() {
    let server = MockServer::start().await;
    let mod_bytes = b"mod-content-1234567890";
    let pack_bytes = build_pack(&server.uri(), mod_bytes);
    let pack_sha1 = sha1_hex(&pack_bytes);

    Mock::given(method("GET"))
        .and(path("/pack.mrpack"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(pack_bytes.clone()))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/mods/example.jar"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(mod_bytes.to_vec()))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/mods/cached.jar"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"cached".to_vec()))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/function"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "url": format!("{}/pack.mrpack", server.uri()),
            "version": "2026.12.23",
            "sha1": pack_sha1,
            "size": pack_bytes.len()
        })))
        .mount(&server)
        .await;

    let dir = tempfile::tempdir().unwrap();
    let paths = LauncherPaths::from_root(dir.path());
    let config = LauncherConfig {
        function_url: format!("{}/function", server.uri()),
        azure_client_id: "client-id".into(),
    };
    let client = reqwest::Client::new();
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let sink = EventSink::new(tx);

    let pack = prepare_pack(&paths, &config, &client, &sink)
        .await
        .expect("prepare_pack debe completarse");

    assert_eq!(pack.name, "Cyantunieland");
    assert_eq!(pack.minecraft_version, "1.21.1");
    assert_eq!(pack.fabric_loader, "0.16.5");
    assert_eq!(pack.version, "2026.12.23");

    assert_eq!(
        std::fs::read(pack.instance_dir.join("mods/example.jar")).unwrap(),
        mod_bytes
    );
    assert!(!pack.instance_dir.join("mods/only-server.jar").exists());
    assert_eq!(
        std::fs::read_to_string(pack.instance_dir.join("config/cyan.txt")).unwrap(),
        "from-client-overrides"
    );
    assert!(pack.instance_dir.join(".cyan-manifest.json").exists());
    assert!(paths.packs_cache_dir().join("2026.12.23.mrpack").exists());

    // Una segunda ejecución reutiliza el pack en caché y los mods ya verificados.
    let pack_again = prepare_pack(&paths, &config, &client, &sink).await.unwrap();
    assert_eq!(pack_again.instance_dir, pack.instance_dir);
}

/// Pack servido sin SHA-1, como hace el Worker: solo versión y tamaño.
struct Fixture {
    server: MockServer,
    paths: LauncherPaths,
    config: LauncherConfig,
    _dir: tempfile::TempDir,
}

impl Fixture {
    async fn new(mod_delay: Duration) -> Self {
        let server = MockServer::start().await;
        let mod_bytes = b"mod-content-1234567890";
        let pack_bytes = build_pack(&server.uri(), mod_bytes);
        Mock::given(path("/function"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "url": format!("{}/pack.mrpack", server.uri()),
                "version": "v1",
                "size": pack_bytes.len()
            })))
            .mount(&server)
            .await;
        Mock::given(path("/pack.mrpack"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(pack_bytes))
            .mount(&server)
            .await;
        Mock::given(path("/mods/example.jar"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_bytes(mod_bytes.to_vec())
                    .set_delay(mod_delay),
            )
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/mods/cached.jar"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(b"cached".to_vec()))
            .mount(&server)
            .await;
        let dir = tempfile::tempdir().unwrap();
        Self {
            paths: LauncherPaths::from_root(dir.path()),
            config: LauncherConfig {
                function_url: format!("{}/function", server.uri()),
                azure_client_id: "client-id".into(),
            },
            server,
            _dir: dir,
        }
    }

    async fn prepare(&self, sink: &EventSink) -> launcher_core::InstalledPack {
        prepare_pack(&self.paths, &self.config, &reqwest::Client::new(), sink)
            .await
            .unwrap()
    }
}

#[tokio::test]
async fn relaunch_keeps_player_changes_and_cached_archive() {
    let fixture = Fixture::new(Duration::ZERO).await;
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let sink = EventSink::new(tx);

    let pack = fixture.prepare(&sink).await;
    let config_file = pack.instance_dir.join("config/cyan.txt");
    std::fs::write(&config_file, "ajuste del jugador").unwrap();
    fixture.prepare(&sink).await;

    assert_eq!(
        std::fs::read_to_string(config_file).unwrap(),
        "ajuste del jugador"
    );
    let archive_downloads = fixture
        .server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|request| request.url.path() == "/pack.mrpack")
        .count();
    assert_eq!(archive_downloads, 1);
}

#[tokio::test]
async fn cached_mods_report_progress_while_others_download() {
    let fixture = Fixture::new(Duration::from_millis(600)).await;
    let index_dir = fixture.paths.instances_dir().join("Cyantunieland/mods");
    std::fs::create_dir_all(&index_dir).unwrap();
    std::fs::write(index_dir.join("cached.jar"), b"cached").unwrap();

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let first_bytes = tokio::spawn(async move {
        while let Some(event) = rx.recv().await {
            if matches!(&event, CoreEvent::Progress { downloaded, stage, .. }
                if *downloaded > 0 && stage.ends_with(" mods…"))
            {
                return Some(Instant::now());
            }
        }
        None
    });
    fixture.prepare(&EventSink::new(tx)).await;
    let finished = Instant::now();
    let first = first_bytes.await.unwrap().expect("sin progreso de mods");
    assert!(finished.duration_since(first) > Duration::from_millis(300));
}

#[tokio::test]
async fn relaunch_does_not_claim_to_download_installed_mods() {
    let fixture = Fixture::new(Duration::ZERO).await;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    fixture.prepare(&EventSink::new(tx)).await;
    let stages = |rx: &mut tokio::sync::mpsc::UnboundedReceiver<CoreEvent>| {
        let mut stages = Vec::new();
        while let Ok(event) = rx.try_recv() {
            if let CoreEvent::Progress { stage, .. } = event {
                stages.push(stage);
            }
        }
        stages
    };
    assert!(stages(&mut rx).contains(&"Descargando mods…".to_string()));

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    fixture.prepare(&EventSink::new(tx)).await;
    assert!(!stages(&mut rx).contains(&"Descargando mods…".to_string()));
}

#[tokio::test]
async fn rejected_request_is_reported_as_server_error() {
    let server = MockServer::start().await;
    Mock::given(path("/function"))
        .respond_with(ResponseTemplate::new(403))
        .mount(&server)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let error = prepare_pack(
        &LauncherPaths::from_root(dir.path()),
        &LauncherConfig {
            function_url: format!("{}/function", server.uri()),
            azure_client_id: "client-id".into(),
        },
        &reqwest::Client::new(),
        &EventSink::new(tx),
    )
    .await
    .unwrap_err();
    assert!(matches!(error, LauncherError::InvalidResponse(_)));
}
