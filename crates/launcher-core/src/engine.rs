//! Autenticación de Microsoft y lanzamiento de Minecraft Fabric mediante Lighty.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use lighty_event::EventReceiveError;
use lighty_launcher::auth::AuthProvider;
use lighty_launcher::prelude::*;
use secrecy::{ExposeSecret, SecretString};
use tokio::sync::mpsc::UnboundedSender;

use crate::error::{LauncherError, Result};
use crate::pack::InstalledPack;
use crate::progress::{CoreEvent as UiEvent, EventSink, ProgressTracker};
use crate::settings::{
    LauncherConfig, LauncherPaths, Settings, load_refresh_token, save_refresh_token,
};

const APP_STATE_NAME: &str = "CyanStudiosLauncher";
const RESTORE_TIMEOUT: Duration = Duration::from_secs(20);

const INSTALL_STAGE: &str = "Descargando Minecraft y Fabric…";

static LIGHTY_INIT: OnceLock<()> = OnceLock::new();

/// Cuenta autenticada con Microsoft, opaca para la capa de presentación.
#[derive(Clone)]
pub struct Account {
    profile: UserProfile,
    pub username: String,
    pub uuid: String,
}

fn init_lighty() -> Result<()> {
    if LIGHTY_INIT.get().is_some() {
        return Ok(());
    }
    match AppState::init(APP_STATE_NAME) {
        Ok(()) | Err(lighty_launcher::core::AppStateError::AlreadyInitialized) => {}
        Err(error) => return Err(LauncherError::Launch(error.to_string())),
    }
    let _ = LIGHTY_INIT.set(());
    Ok(())
}

impl From<UserProfile> for Account {
    fn from(profile: UserProfile) -> Self {
        Self {
            username: profile.username.clone(),
            uuid: profile.uuid.clone(),
            profile,
        }
    }
}

fn auth_error(message: &str) -> LauncherError {
    // Respuesta de Minecraft a las aplicaciones de Azure que Mojang no ha aprobado.
    if message.contains("Invalid app registration") {
        return LauncherError::Auth(
            "Mojang todavía no ha aprobado este launcher. Tu cuenta está bien; inténtalo más adelante"
                .to_string(),
        );
    }
    LauncherError::Auth(message.to_string())
}

/// Inicia sesión con Microsoft usando device code y recuerda la sesión en el llavero.
pub async fn authenticate_microsoft(config: &LauncherConfig, sink: &EventSink) -> Result<Account> {
    let client_id = config.validate_azure_client_id()?;
    let mut auth = MicrosoftAuth::new(client_id);
    let callback_sink = sink.clone();
    auth.set_device_code_callback(move |code, url| {
        callback_sink.emit(UiEvent::DeviceCode {
            code: code.to_string(),
            url: url.to_string(),
        });
    });
    let profile = auth
        .authenticate(None)
        .await
        .map_err(|error| auth_error(&error.to_string()))?;
    remember_session(&profile).await;
    Ok(profile.into())
}

/// Recupera la sesión guardada sin molestar al jugador. `None` si hay que volver a iniciarla.
pub async fn restore_session(config: &LauncherConfig) -> Option<Account> {
    let client_id = config.validate_azure_client_id().ok()?;
    let token = tokio::task::spawn_blocking(load_refresh_token)
        .await
        .ok()?
        .inspect_err(|error| tracing::warn!(%error, "no se pudo leer la sesión guardada"))
        .ok()??;
    let mut auth = MicrosoftAuth::new(client_id);
    let token = SecretString::from(token);
    let refresh = auth.authenticate_with_refresh_token(&token, None);
    match tokio::time::timeout(RESTORE_TIMEOUT, refresh).await {
        Ok(Ok(profile)) => {
            remember_session(&profile).await;
            Some(profile.into())
        }
        Ok(Err(error)) => {
            tracing::warn!(%error, "no se pudo renovar la sesión de Microsoft");
            None
        }
        Err(_) => {
            tracing::warn!("la renovación de la sesión de Microsoft tardó demasiado");
            None
        }
    }
}

/// Microsoft rota el refresh token en cada uso, así que se guarda siempre el último.
async fn remember_session(profile: &UserProfile) {
    let AuthProvider::Microsoft {
        refresh_token: Some(token),
        ..
    } = &profile.provider
    else {
        return;
    };
    let token = token.clone();
    let saved =
        tokio::task::spawn_blocking(move || save_refresh_token(token.expose_secret())).await;
    if let Ok(Err(error)) = saved {
        tracing::warn!(%error, "no se pudo guardar la sesión de Microsoft");
    }
}

/// Instala dependencias de Minecraft/Fabric con Lighty y arranca el juego en su propia ventana.
pub async fn launch_game(
    paths: &LauncherPaths,
    pack: &InstalledPack,
    account: &Account,
    settings: &Settings,
    events: UnboundedSender<UiEvent>,
) -> Result<()> {
    init_lighty()?;
    let sink = EventSink::new(events);
    sink.stage("Preparando instancia de Fabric…");

    let bus = EventBus::new(1024);
    let receiver = bus.subscribe();
    let log_path = paths.log_file();
    let listener_sink = sink.clone();
    tokio::spawn(forward_events(receiver, listener_sink, log_path));

    let mut version = VersionBuilder::new(
        &pack.name,
        Loader::Fabric,
        &pack.fabric_loader,
        &pack.minecraft_version,
    );
    // Lighty deriva las rutas de AppState; usamos nuestra instancia gestionada.
    version.game_dirs = pack.instance_dir.clone();
    version.runtime_dir = pack.instance_dir.clone();
    version.java_dirs = paths.java_dir();

    let mut jvm = version
        .launch(&account.profile, JavaDistribution::Temurin)
        .with_event_bus(&bus)
        .with_jvm_options();
    for (name, value) in jvm_options(settings, &pack.instance_dir) {
        jvm = jvm.set(name, value);
    }
    let mut arguments = jvm.done().with_arguments();
    for (name, value) in settings.game_arguments() {
        arguments = arguments.set(name, value);
    }

    Box::pin(arguments.done().run())
        .await
        .map_err(|error| LauncherError::Launch(error.to_string()))?;

    Ok(())
}

fn jvm_options(settings: &Settings, instance_dir: &Path) -> Vec<(&'static str, String)> {
    vec![
        ("Xmx", format!("{}M", settings.ram_mb)),
        ("Xms", format!("{}M", settings.ram_mb.clamp(256, 1024))),
        // Minecraft 26 busca en `natives/java`, pero Lighty extrae las librerías en `natives`.
        (
            "Djava.library.path",
            instance_dir.join("natives").display().to_string(),
        ),
    ]
}

async fn forward_events(
    mut receiver: lighty_launcher::event::EventReceiver,
    sink: EventSink,
    log_path: PathBuf,
) {
    let mut log_file = open_log(&log_path);
    let mut install = ProgressTracker::new(sink.clone(), 0, INSTALL_STAGE);
    let mut total = 0u64;

    loop {
        let event = match receiver.next().await {
            Ok(event) => event,
            Err(EventReceiveError::Lagged { skipped }) => {
                tracing::warn!(skipped, "se perdieron eventos del motor de juego");
                continue;
            }
            Err(EventReceiveError::BusDropped) => break,
        };
        match event {
            Event::Launch(LaunchEvent::InstallStarted { total_bytes, .. }) => {
                install = ProgressTracker::new(sink.clone(), total_bytes, INSTALL_STAGE);
                install.flush();
            }
            Event::Launch(LaunchEvent::InstallProgress { bytes }) => {
                install.advance(bytes);
            }
            Event::Launch(LaunchEvent::InstallCompleted { .. }) => install.flush(),
            Event::Launch(LaunchEvent::Launching { .. }) => {
                sink.stage("Iniciando Minecraft…");
            }
            Event::Java(JavaEvent::JavaDownloadStarted { total_bytes, .. }) => {
                total = total_bytes;
                sink.progress(0, total_bytes, "Descargando Java…");
            }
            Event::Java(JavaEvent::JavaDownloadProgress { bytes }) => {
                sink.progress(bytes, total, "Descargando Java…");
            }
            Event::Java(JavaEvent::JavaExtractionStarted { .. }) => {
                sink.stage("Instalando Java…");
            }
            Event::Loader(LoaderEvent::FetchingData { .. }) => {
                sink.stage("Obteniendo datos de Fabric…");
            }
            Event::Loader(LoaderEvent::MergingLoaderData { .. }) => {
                sink.stage("Combinando datos de Minecraft y Fabric…");
            }
            Event::InstanceLaunched(event) => {
                write_log(
                    &mut log_file,
                    &format!(
                        "[launch] Minecraft iniciado (pid {}) en {}",
                        event.pid,
                        pack_instance_label(&event.instance_name)
                    ),
                );
                sink.stage("Minecraft en ejecución");
                sink.emit(UiEvent::GameLaunched { pid: event.pid });
            }
            Event::ConsoleOutput(event) => {
                write_log(&mut log_file, &event.line);
            }
            Event::InstanceExited(event) => {
                write_log(
                    &mut log_file,
                    &format!("[launch] Minecraft terminó (código {:?})", event.exit_code),
                );
                sink.emit(UiEvent::GameExited {
                    code: event.exit_code,
                });
                break;
            }
            Event::Launch(LaunchEvent::NotLaunched { error, .. }) => {
                write_log(
                    &mut log_file,
                    &format!("[launch] no se pudo iniciar: {error}"),
                );
            }
            Event::Launch(LaunchEvent::ProcessExited { pid, exit_code }) => {
                write_log(
                    &mut log_file,
                    &format!("[launch] proceso {pid} terminó con código {exit_code}"),
                );
            }
            _ => {}
        }
    }
}

fn pack_instance_label(name: &str) -> &str {
    if name.is_empty() { "instancia" } else { name }
}

fn open_log(path: &Path) -> Option<std::fs::File> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    OpenOptions::new().create(true).append(true).open(path).ok()
}

fn write_log(file: &mut Option<std::fs::File>, line: &str) {
    if let Some(file) = file.as_mut() {
        let _ = writeln!(file, "{line}");
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use lighty_event::InstanceExitedEvent;

    use super::*;

    #[test]
    fn pending_mojang_approval_is_explained() {
        let raw = r#"Invalid response from server: { "errorMessage" : "Invalid app registration, see https://aka.ms/AppRegInfo" }"#;
        assert!(auth_error(raw).to_string().contains("Mojang"));
        assert!(auth_error("otro fallo").to_string().contains("otro fallo"));
    }

    #[test]
    fn java_looks_for_natives_where_lighty_extracts_them() {
        let options = jvm_options(&Settings::default(), Path::new("instancia"));
        let natives = Path::new("instancia").join("natives").display().to_string();
        assert!(options.contains(&("Djava.library.path", natives)));
    }

    async fn forwarded(capacity: usize, events: Vec<Event>) -> Vec<UiEvent> {
        let bus = EventBus::new(capacity);
        let receiver = bus.subscribe();
        for event in events {
            bus.emit(event);
        }
        drop(bus);
        let dir = tempfile::tempdir().unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        forward_events(receiver, EventSink::new(tx), dir.path().join("latest.log")).await;
        let mut out = Vec::new();
        while let Ok(event) = rx.try_recv() {
            out.push(event);
        }
        out
    }

    fn exited() -> Event {
        Event::InstanceExited(InstanceExitedEvent {
            pid: 1,
            instance_name: "pack".into(),
            exit_code: Some(0),
            timestamp: SystemTime::now(),
        })
    }

    #[tokio::test]
    async fn install_progress_accumulates_chunks() {
        let events = forwarded(
            16,
            vec![
                Event::Launch(LaunchEvent::InstallStarted {
                    version: "1.21.1".into(),
                    total_bytes: 100,
                }),
                Event::Launch(LaunchEvent::InstallProgress { bytes: 40 }),
                Event::Launch(LaunchEvent::InstallProgress { bytes: 30 }),
                Event::Launch(LaunchEvent::InstallCompleted {
                    version: "1.21.1".into(),
                    total_bytes: 100,
                }),
                exited(),
            ],
        )
        .await;
        let last = events.iter().rev().find_map(|event| match event {
            UiEvent::Progress { downloaded, .. } => Some(*downloaded),
            _ => None,
        });
        assert_eq!(last, Some(70));
    }

    #[tokio::test]
    async fn exit_is_reported_after_an_event_overflow() {
        let mut flood = vec![Event::Launch(LaunchEvent::InstallProgress { bytes: 1 }); 20];
        flood.push(exited());
        let events = forwarded(4, flood).await;
        assert!(
            events
                .iter()
                .any(|event| matches!(event, UiEvent::GameExited { code: Some(0) }))
        );
    }
}
