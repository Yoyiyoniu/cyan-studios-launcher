//! Estado de la aplicación y máquina de estados del lanzador.

use std::sync::Arc;

use gpui::{
    ClipboardItem, Context, FocusHandle, Image, Render, Window, actions, div, img,
    linear_color_stop, linear_gradient, prelude::*, rgba,
};
use launcher_core::{
    Account, CoreEvent, InstalledPack, LauncherError, LauncherPaths, Settings, clear_session,
    system_ram_mb,
};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::task::AbortHandle;

use crate::assets;
use crate::runtime::{CoreRuntime, JobMessage, RuntimeMessage};
use crate::theme;
use crate::views;

actions!(launcher, [CloseModal, FocusNext, FocusPrevious]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    /// Descargando y verificando el modpack.
    PreparingPack,
    /// Modpack listo; falta iniciar sesión o pulsar Jugar.
    PackReady,
    /// Flujo device code de Microsoft en curso.
    Authenticating,
    /// Instalando dependencias y lanzando Minecraft.
    Launching,
    /// Minecraft se está ejecutando en su propia ventana.
    Running,
    /// Alguna operación falló y se puede reintentar.
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Modal {
    DeviceCode,
    Settings,
}

#[derive(Clone)]
pub(crate) struct DeviceCodeInfo {
    pub code: String,
    pub url: String,
}

#[derive(Clone)]
pub(crate) struct ProgressView {
    pub downloaded: u64,
    pub total: u64,
    pub stage: String,
}

impl ProgressView {
    fn new(stage: impl Into<String>) -> Self {
        Self {
            downloaded: 0,
            total: 0,
            stage: stage.into(),
        }
    }
}

pub struct LauncherApp {
    pub(crate) paths: LauncherPaths,
    pub(crate) settings: Settings,
    pub(crate) runtime: CoreRuntime,
    pub(crate) job: u64,
    pub(crate) phase: Phase,
    pub(crate) pack: Option<InstalledPack>,
    pub(crate) account: Option<Account>,
    pub(crate) avatar: Option<Arc<Image>>,
    auth_task: Option<AbortHandle>,
    focus_handle: FocusHandle,
    pub(crate) progress: ProgressView,
    pub(crate) modal: Option<Modal>,
    pub(crate) device_code: Option<DeviceCodeInfo>,
    pub(crate) copied_code: bool,
    pub(crate) notice: Option<String>,
    pub(crate) error: Option<String>,
    pub(crate) ram_options: Vec<u32>,
    pub(crate) ram_mb: u32,
    pub(crate) system_ram_mb: u64,
}

impl LauncherApp {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        paths: LauncherPaths,
        runtime: CoreRuntime,
        rx: UnboundedReceiver<RuntimeMessage>,
    ) -> Self {
        let settings = Settings::load(&paths);
        let total_ram = system_ram_mb();
        let ram_options = ram_options(total_ram);
        let ram_mb = pick_ram(settings.ram_mb, &ram_options);

        let mut app = Self {
            paths,
            settings,
            runtime,
            job: 0,
            phase: Phase::PreparingPack,
            pack: None,
            account: None,
            avatar: None,
            auth_task: None,
            focus_handle: cx.focus_handle(),
            progress: ProgressView::new("Preparando descarga…"),
            modal: None,
            device_code: None,
            copied_code: false,
            notice: None,
            error: None,
            ram_options,
            ram_mb,
            system_ram_mb: total_ram,
        };

        app.start_prepare(cx);
        window.focus(&app.focus_handle, cx);

        cx.spawn(async move |this, cx| {
            let mut rx = rx;
            while let Some(message) = rx.recv().await {
                if this
                    .update(cx, |app, cx| app.handle_message(message, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        app
    }

    fn handle_message(&mut self, message: RuntimeMessage, cx: &mut Context<Self>) {
        // La cara del jugador puede llegar cuando ya hay otro trabajo en marcha.
        if let JobMessage::Avatar { uuid, image } = message.message {
            if self
                .account
                .as_ref()
                .is_some_and(|account| account.uuid == uuid)
            {
                self.avatar = Some(image);
                cx.notify();
            }
            return;
        }
        if message.job != self.job {
            return;
        }
        match message.message {
            JobMessage::Avatar { .. } => {}
            JobMessage::Core(event) => self.handle_core_event(event, cx),
            JobMessage::PackPrepared(result) => self.on_pack_prepared(result, cx),
            JobMessage::Authenticated(result) => self.on_authenticated(result, cx),
            JobMessage::LaunchFinished(result) => self.on_launch_finished(result, cx),
        }
    }

    fn handle_core_event(&mut self, event: CoreEvent, cx: &mut Context<Self>) {
        match event {
            CoreEvent::Stage(stage) => {
                if self.shows_core_progress() {
                    self.progress.stage = stage;
                    cx.notify();
                }
            }
            CoreEvent::Progress {
                downloaded,
                total,
                stage,
            } => {
                if self.shows_core_progress() {
                    self.progress.downloaded = downloaded;
                    self.progress.total = total;
                    self.progress.stage = stage;
                    cx.notify();
                }
            }
            CoreEvent::DeviceCode { code, url } => {
                self.device_code = Some(DeviceCodeInfo { code, url });
                self.copied_code = false;
                if self.phase == Phase::Authenticating {
                    self.modal = Some(Modal::DeviceCode);
                }
                cx.notify();
            }
            CoreEvent::GameLaunched { pid } => {
                tracing::info!(pid, "Minecraft lanzado en su propia ventana");
                self.phase = Phase::Running;
                self.error = None;
                self.modal = None;
                cx.notify();
            }
            CoreEvent::GameExited { code } => {
                tracing::info!(?code, "Minecraft terminó");
                if matches!(self.phase, Phase::Running | Phase::Launching) {
                    self.phase = Phase::PackReady;
                    if code != Some(0) {
                        self.notice = Some(format!(
                            "Minecraft se cerró con un error. El registro está en {}",
                            self.paths.log_file().display()
                        ));
                    }
                    cx.notify();
                }
            }
        }
    }

    fn on_pack_prepared(
        &mut self,
        result: Result<(InstalledPack, Option<Account>), LauncherError>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok((pack, account)) => {
                self.pack = Some(pack);
                if let Some(account) = account {
                    self.set_account(account);
                }
                self.phase = Phase::PackReady;
                self.error = None;
            }
            Err(error) => {
                tracing::error!(?error, "no se pudo preparar el modpack");
                self.phase = Phase::Failed;
                self.error = Some(error.to_string());
                self.modal = None;
            }
        }
        cx.notify();
    }

    fn on_authenticated(&mut self, result: Result<Account, LauncherError>, cx: &mut Context<Self>) {
        if self.modal == Some(Modal::DeviceCode) {
            self.modal = None;
        }
        self.device_code = None;
        self.auth_task = None;
        match result {
            Ok(account) => {
                tracing::info!(username = %account.username, "sesión de Microsoft iniciada");
                self.set_account(account);
                self.phase = Phase::PackReady;
                self.error = None;
            }
            Err(error) => {
                tracing::error!(?error, "falló la autenticación con Microsoft");
                self.phase = Phase::Failed;
                self.error = Some(error.to_string());
            }
        }
        cx.notify();
    }

    fn on_launch_finished(&mut self, result: Result<(), LauncherError>, cx: &mut Context<Self>) {
        match result {
            Ok(()) => {
                if self.phase == Phase::Launching {
                    self.phase = Phase::Running;
                }
                self.error = None;
            }
            Err(error) => {
                tracing::error!(?error, "no se pudo lanzar Minecraft");
                self.phase = Phase::Failed;
                self.error = Some(error.to_string());
            }
        }
        cx.notify();
    }

    /// Abre un trabajo nuevo; los mensajes de trabajos anteriores se descartan en `handle_message`.
    fn next_job(&mut self) -> u64 {
        self.job = self.job.wrapping_add(1);
        self.job
    }

    /// Fases en las que los eventos de progreso del núcleo se muestran en el panel.
    fn shows_core_progress(&self) -> bool {
        matches!(
            self.phase,
            Phase::PreparingPack | Phase::Launching | Phase::Authenticating
        )
    }

    fn set_account(&mut self, account: Account) {
        self.avatar = None;
        self.runtime.fetch_avatar(account.uuid.clone());
        self.account = Some(account);
    }

    fn start_prepare(&mut self, cx: &mut Context<Self>) {
        let job = self.next_job();
        self.phase = Phase::PreparingPack;
        self.pack = None;
        self.error = None;
        self.progress = ProgressView::new("Preparando descarga…");
        self.runtime.prepare_pack(job, self.account.is_none());
        cx.notify();
    }

    fn start_auth(&mut self, cx: &mut Context<Self>) {
        if self.pack.is_none()
            || self.account.is_some()
            || !matches!(self.phase, Phase::PackReady | Phase::Failed)
        {
            return;
        }
        let job = self.next_job();
        self.phase = Phase::Authenticating;
        self.error = None;
        self.device_code = None;
        self.copied_code = false;
        self.modal = Some(Modal::DeviceCode);
        self.progress = ProgressView::new("Iniciando sesión con Microsoft…");
        self.auth_task = Some(self.runtime.authenticate(job));
        cx.notify();
    }

    fn start_launch(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.phase, Phase::PackReady | Phase::Failed) {
            return;
        }
        let (Some(pack), Some(account)) = (self.pack.clone(), self.account.clone()) else {
            return;
        };
        let job = self.next_job();
        self.phase = Phase::Launching;
        self.error = None;
        self.notice = None;
        self.modal = None;
        self.progress = ProgressView::new("Preparando Minecraft…");
        self.runtime.launch(job, pack, account, self.ram_mb);
        cx.notify();
    }

    fn retry(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.phase, Phase::Failed | Phase::PackReady) {
            return;
        }
        if self.pack.is_none() {
            self.start_prepare(cx);
        } else if self.account.is_none() {
            self.start_auth(cx);
        } else {
            self.start_launch(cx);
        }
    }

    pub(crate) fn dismiss_modal(&mut self, cx: &mut Context<Self>) {
        match self.modal {
            Some(Modal::Settings) => self.modal = None,
            Some(Modal::DeviceCode) => self.cancel_auth(),
            None => return,
        }
        cx.notify();
    }

    fn cancel_auth(&mut self) {
        if let Some(task) = self.auth_task.take() {
            task.abort();
        }
        // Un job nuevo descarta cualquier mensaje que el login cancelado dejara en la cola.
        self.next_job();
        self.device_code = None;
        self.modal = None;
        self.phase = Phase::PackReady;
    }

    pub(crate) fn is_busy(&self) -> bool {
        matches!(
            self.phase,
            Phase::PreparingPack | Phase::Authenticating | Phase::Launching | Phase::Running
        )
    }

    pub(crate) fn on_play_click(
        &mut self,
        _: &gpui::ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.phase {
            Phase::PackReady => {
                if self.account.is_none() {
                    self.start_auth(cx);
                } else {
                    self.start_launch(cx);
                }
            }
            Phase::Failed => self.retry(cx),
            _ => {}
        }
    }

    pub(crate) fn on_settings_click(
        &mut self,
        _: &gpui::ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.modal = Some(Modal::Settings);
        cx.notify();
    }

    pub(crate) fn on_logout_click(
        &mut self,
        _: &gpui::ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(error) = clear_session() {
            tracing::warn!(%error, "no se pudo borrar la sesión guardada");
            self.notice = Some(format!("No se pudo borrar la sesión guardada: {error}"));
        }
        self.account = None;
        self.avatar = None;
        cx.notify();
    }

    pub(crate) fn select_ram(&mut self, mb: u32, cx: &mut Context<Self>) {
        if !self.ram_options.contains(&mb) || self.ram_mb == mb {
            return;
        }
        self.ram_mb = mb;
        self.settings.ram_mb = mb;
        if let Err(error) = self.settings.save(&self.paths) {
            tracing::warn!(%error, "no se pudieron guardar los ajustes");
            self.notice = Some(format!("No se pudieron guardar los ajustes: {error}"));
        }
        cx.notify();
    }

    pub(crate) fn copy_device_code(
        &mut self,
        _: &gpui::ClickEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(info) = &self.device_code {
            cx.write_to_clipboard(ClipboardItem::new_string(info.code.clone()));
            self.copied_code = true;
            cx.notify();
        }
    }

    pub(crate) fn open_device_url(
        &mut self,
        _: &gpui::ClickEvent,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
        if let Some(info) = &self.device_code
            && let Err(error) = open::that(&info.url)
        {
            tracing::warn!(%error, url = %info.url, "no se pudo abrir el navegador");
        }
    }

    pub(crate) fn show_progress_panel(&self) -> bool {
        matches!(
            self.phase,
            Phase::PreparingPack | Phase::Launching | Phase::Failed
        )
    }
}

impl Render for LauncherApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(theme::slate())
            .font_family(theme::FONT)
            .text_color(theme::text())
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|app, _: &CloseModal, _, cx| app.dismiss_modal(cx)))
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .child(
                div().absolute().inset_0().child(
                    img(assets::BACKGROUND)
                        .size_full()
                        .object_fit(gpui::ObjectFit::Cover),
                ),
            )
            .child(div().absolute().inset_0().bg(linear_gradient(
                180.,
                linear_color_stop(rgba(0x041a2255), 0.),
                linear_color_stop(rgba(0x03141ac4), 1.),
            )))
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(views::home::render_header(self, cx))
                    .child(views::home::render_hero(self, cx))
                    .children(
                        self.show_progress_panel()
                            .then(|| views::home::render_progress_panel(self)),
                    ),
            )
            .children(views::modals::render_modal(self, cx))
    }
}

/// Opciones de RAM (2, 4, 6 y 8 GB) limitadas por la memoria total del equipo.
fn ram_options(total_mb: u64) -> Vec<u32> {
    let mut options: Vec<u32> = [2048u32, 4096, 6144, 8192]
        .into_iter()
        .filter(|mb| u64::from(*mb) <= total_mb)
        .collect();
    if options.is_empty() {
        options.push(1024);
    }
    options
}

fn pick_ram(desired: u32, options: &[u32]) -> u32 {
    options
        .iter()
        .copied()
        .filter(|mb| *mb <= desired)
        .max()
        .unwrap_or(options[0])
}

/// Formato compacto para tamaños de descarga.
pub(crate) fn human_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.;
    const MIB: f64 = KIB * 1024.;
    const GIB: f64 = MIB * 1024.;
    #[allow(clippy::cast_precision_loss, reason = "solo se usa para mostrar")]
    let value = bytes as f64;
    if value < KIB {
        format!("{bytes} B")
    } else if value < MIB {
        format!("{:.0} KB", value / KIB)
    } else if value < GIB {
        format!("{:.1} MB", value / MIB)
    } else {
        format!("{:.2} GB", value / GIB)
    }
}
