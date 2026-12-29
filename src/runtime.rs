//! Puente entre la UI GPUI y las tareas asíncronas del núcleo (Tokio).
//!
//! Cada operación recibe un `job` incremental; la UI descarta los mensajes de
//! trabajos viejos para que reintentos o cancelaciones nunca pisen el estado actual.

use std::sync::Arc;
use std::time::Duration;

use gpui::Image;
use launcher_core::engine::{Account, authenticate_microsoft, launch_game, restore_session};
use launcher_core::{
    CoreEvent, EventSink, InstalledPack, LauncherConfig, LauncherError, LauncherPaths, Settings,
    prepare_pack,
};
use tokio::runtime::Runtime;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::AbortHandle;

use crate::avatar;

/// Resultado de una operación del núcleo o evento de progreso.
pub enum JobMessage {
    Core(CoreEvent),
    /// Pack instalado y, si se pudo recuperar, la sesión guardada.
    PackPrepared(Result<(InstalledPack, Option<Account>), LauncherError>),
    Authenticated(Result<Account, LauncherError>),
    LaunchFinished(Result<(), LauncherError>),
    Avatar {
        uuid: String,
        image: Arc<Image>,
    },
}

/// Mensaje etiquetado con el trabajo que lo originó.
pub struct RuntimeMessage {
    pub job: u64,
    pub message: JobMessage,
}

/// Runtime de Tokio + canales hacia la UI.
pub struct CoreRuntime {
    runtime: Runtime,
    tx: UnboundedSender<RuntimeMessage>,
    paths: LauncherPaths,
    config: LauncherConfig,
    client: reqwest::Client,
}

impl CoreRuntime {
    pub fn new(
        paths: LauncherPaths,
        config: LauncherConfig,
    ) -> Result<(Self, UnboundedReceiver<RuntimeMessage>), String> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("cyan-core")
            .enable_all()
            .build()
            .map_err(|error| format!("no se pudo iniciar el runtime asíncrono: {error}"))?;
        let client = reqwest::Client::builder()
            .user_agent(concat!("CyanStudiosLauncher/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(15))
            .build()
            .map_err(|error| format!("no se pudo crear el cliente HTTP: {error}"))?;
        let (tx, rx) = unbounded_channel();
        Ok((
            Self {
                runtime,
                tx,
                paths,
                config,
                client,
            },
            rx,
        ))
    }

    /// Prepara el modpack y, si se pide, recupera la sesión guardada.
    pub fn prepare_pack(&self, job: u64, restore: bool) {
        let (core_tx, core_rx) = unbounded_channel::<CoreEvent>();
        let sink = EventSink::new(core_tx);
        let paths = self.paths.clone();
        let config = self.config.clone();
        let client = self.client.clone();
        let tx = self.tx.clone();

        self.runtime.spawn(async move {
            let forwarder = spawn_forwarder(job, core_rx, tx.clone());
            let result = prepare_pack(&paths, &config, &client, &sink).await;
            let result = match result {
                Ok(pack) if restore => {
                    sink.stage("Recuperando tu sesión…");
                    Ok((pack, restore_session(&config).await))
                }
                other => other.map(|pack| (pack, None)),
            };
            drop(sink);
            let _ = forwarder.await;
            let _ = tx.send(RuntimeMessage {
                job,
                message: JobMessage::PackPrepared(result),
            });
        });
    }

    /// Inicia el flujo device code de Microsoft.
    pub fn authenticate(&self, job: u64) -> AbortHandle {
        let (core_tx, core_rx) = unbounded_channel::<CoreEvent>();
        let sink = EventSink::new(core_tx);
        let config = self.config.clone();
        let tx = self.tx.clone();

        let task = self.runtime.spawn(async move {
            let forwarder = spawn_forwarder(job, core_rx, tx.clone());
            let result = authenticate_microsoft(&config, &sink).await;
            drop(sink);
            let _ = forwarder.await;
            let _ = tx.send(RuntimeMessage {
                job,
                message: JobMessage::Authenticated(result),
            });
        });
        task.abort_handle()
    }

    /// Descarga la cara del jugador; si falla, la UI sigue mostrando su inicial.
    pub fn fetch_avatar(&self, uuid: String) {
        let client = self.client.clone();
        let tx = self.tx.clone();
        self.runtime.spawn(async move {
            match avatar::fetch(&client, &uuid).await {
                Ok(image) => {
                    let _ = tx.send(RuntimeMessage {
                        job: 0,
                        message: JobMessage::Avatar { uuid, image },
                    });
                }
                Err(error) => tracing::warn!(%error, "no se pudo cargar la skin del jugador"),
            }
        });
    }

    /// Instala dependencias con Lighty y lanza Minecraft en su propia ventana.
    ///
    /// El reenviador de eventos sigue vivo mientras el juego se ejecuta para
    /// entregar `GameExited` a la UI.
    pub fn launch(&self, job: u64, pack: InstalledPack, account: Account, settings: Settings) {
        let (core_tx, core_rx) = unbounded_channel::<CoreEvent>();
        let paths = self.paths.clone();
        let tx = self.tx.clone();

        self.runtime.spawn(async move {
            let _forwarder = spawn_forwarder(job, core_rx, tx.clone());
            let result = Box::pin(launch_game(&paths, &pack, &account, &settings, core_tx)).await;
            let _ = tx.send(RuntimeMessage {
                job,
                message: JobMessage::LaunchFinished(result),
            });
        });
    }
}

fn spawn_forwarder(
    job: u64,
    mut core_rx: UnboundedReceiver<CoreEvent>,
    tx: UnboundedSender<RuntimeMessage>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        while let Some(event) = core_rx.recv().await {
            if tx
                .send(RuntimeMessage {
                    job,
                    message: JobMessage::Core(event),
                })
                .is_err()
            {
                break;
            }
        }
    })
}
