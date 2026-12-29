//! Estado de la aplicación y máquina de estados del lanzador.

use std::hash::{BuildHasher, RandomState};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    ClipboardItem, Context, FocusHandle, Image, KeyDownEvent, Render, Task, Window, actions, div,
    prelude::*,
};
use launcher_core::{
    Account, CoreEvent, InstalledPack, LauncherError, LauncherPaths, Settings, clear_session,
    system_ram_mb,
};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::task::AbortHandle;

use crate::components::titlebar::{resize_grips, titlebar};
use crate::phrases;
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

/// Secciones del diálogo de ajustes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsTab {
    Game,
    Launcher,
    Account,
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
    stage: String,
    phrases: &'static [&'static str],
    phrase: usize,
}

impl ProgressView {
    fn new(stage: impl Into<String>) -> Self {
        let mut view = Self {
            downloaded: 0,
            total: 0,
            stage: String::new(),
            phrases: &[],
            phrase: 0,
        };
        view.set_stage(stage.into());
        view
    }

    /// Guarda el estado nuevo. Si su tabla de frases es otra, empieza por una al azar y devuelve `true`.
    fn set_stage(&mut self, stage: String) -> bool {
        let phrases = phrases::for_stage(&stage);
        self.stage = stage;
        if self.phrases == phrases {
            return false;
        }
        self.phrases = phrases;
        // Un hash con semilla aleatoria evita añadir una dependencia solo para esto.
        self.phrase = usize::from(RandomState::new().hash_one(0).to_le_bytes()[0]);
        true
    }

    /// Lo que se lee encima de la barra: una frase o, si el estado no tiene, su texto real.
    pub fn text(&self) -> String {
        match self.phrases {
            [] => self.stage.clone(),
            phrases => phrases[self.phrase % phrases.len()].to_string(),
        }
    }
}

/// Lo que dura cada frase antes de pasar a la siguiente.
const PHRASE_TIME: Duration = Duration::from_secs(4);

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
    /// Al reemplazarla se cancela el turno anterior.
    phrase_timer: Option<Task<()>>,
    pub(crate) modal: Option<Modal>,
    pub(crate) settings_tab: SettingsTab,
    pub(crate) device_code: Option<DeviceCodeInfo>,
    pub(crate) copied_code: bool,
    pub(crate) notice: Option<String>,
    pub(crate) error: Option<String>,
    pub(crate) ram_max_mb: u32,
    /// Lo que se está escribiendo en el campo de memoria; se aplica al salir de él.
    pub(crate) ram_draft: Option<String>,
    pub(crate) ram_focus: FocusHandle,
}

impl LauncherApp {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        paths: LauncherPaths,
        runtime: CoreRuntime,
        rx: UnboundedReceiver<RuntimeMessage>,
    ) -> Self {
        let mut settings = Settings::load(&paths);
        let ram_max_mb = u32::try_from(system_ram_mb()).unwrap_or(u32::MAX);
        settings.ram_mb = clamp_ram(settings.ram_mb, ram_max_mb);
        let ram_focus = cx.focus_handle().tab_stop(true);
        cx.on_blur(&ram_focus, window, |app, _, cx| app.commit_ram(cx))
            .detach();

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
            phrase_timer: None,
            modal: None,
            settings_tab: SettingsTab::Game,
            device_code: None,
            copied_code: false,
            notice: None,
            error: None,
            ram_max_mb,
            ram_draft: None,
            ram_focus,
        };

        app.start_prepare(cx);
        window.focus(&app.focus_handle, cx);

        cx.spawn_in(window, async move |this, cx| {
            let mut rx = rx;
            while let Some(message) = rx.recv().await {
                if this
                    .update_in(cx, |app, window, cx| {
                        app.handle_message(message, window, cx);
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        app
    }

    fn handle_message(
        &mut self,
        message: RuntimeMessage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
            JobMessage::Core(event) => self.handle_core_event(event, window, cx),
            JobMessage::PackPrepared(result) => self.on_pack_prepared(result, cx),
            JobMessage::Authenticated(result) => self.on_authenticated(result, cx),
            JobMessage::LaunchFinished(result) => self.on_launch_finished(result, cx),
        }
    }

    fn handle_core_event(&mut self, event: CoreEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            CoreEvent::Stage(stage) => {
                if self.shows_core_progress() {
                    self.set_stage(stage, cx);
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
                    self.set_stage(stage, cx);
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
                if self.settings.minimize_on_play {
                    window.minimize_window();
                }
                cx.notify();
            }
            CoreEvent::GameExited { code } => {
                tracing::info!(?code, "Minecraft terminó");
                if matches!(self.phase, Phase::Running | Phase::Launching) {
                    self.phase = Phase::PackReady;
                    if self.settings.minimize_on_play {
                        window.activate_window();
                    }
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

    fn start_progress(&mut self, stage: &str, cx: &mut Context<Self>) {
        self.progress = ProgressView::new(stage);
        self.rotate_phrases(cx);
    }

    fn set_stage(&mut self, stage: String, cx: &mut Context<Self>) {
        if self.progress.set_stage(stage) {
            self.rotate_phrases(cx);
        }
    }

    /// Pasa de frase cada cierto tiempo mientras se vea la barra.
    fn rotate_phrases(&mut self, cx: &mut Context<Self>) {
        // Sin frases no hay nada que rotar; soltar el turno anterior lo cancela.
        if self.progress.phrases.is_empty() {
            self.phrase_timer = None;
            return;
        }
        self.phrase_timer = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(PHRASE_TIME).await;
                let visible = this.update(cx, |app, cx| {
                    app.progress.phrase += 1;
                    cx.notify();
                    app.shows_core_progress()
                });
                if !visible.unwrap_or(false) {
                    break;
                }
            }
        }));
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
        self.start_progress("Preparando descarga…", cx);
        self.runtime.prepare_pack(job, self.account.is_none());
        cx.notify();
    }

    /// Vuelve a comprobar el modpack y descarga lo que falte o esté dañado.
    pub(crate) fn verify_pack(&mut self, cx: &mut Context<Self>) {
        if self.is_busy() {
            return;
        }
        self.modal = None;
        self.notice = None;
        self.start_prepare(cx);
    }

    pub(crate) fn start_auth(&mut self, cx: &mut Context<Self>) {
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
        self.start_progress("Iniciando sesión con Microsoft…", cx);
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
        self.start_progress("Preparando Minecraft…", cx);
        self.runtime
            .launch(job, pack, account, self.settings.clone());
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
        self.commit_ram(cx);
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

    /// Aplica un cambio a los ajustes y lo guarda en el momento.
    pub(crate) fn change_settings(
        &mut self,
        change: impl FnOnce(&mut Settings),
        cx: &mut Context<Self>,
    ) {
        // Cualquier cambio aplicado descarta lo escrito en el campo de memoria.
        self.ram_draft = None;
        let previous = self.settings.clone();
        change(&mut self.settings);
        self.settings.ram_mb = clamp_ram(self.settings.ram_mb, self.ram_max_mb);
        cx.notify();
        if self.settings == previous {
            return;
        }
        if let Err(error) = self.settings.save(&self.paths) {
            tracing::warn!(%error, "no se pudieron guardar los ajustes");
            self.notice = Some(format!("No se pudieron guardar los ajustes: {error}"));
        }
    }

    pub(crate) fn set_ram(&mut self, mb: u32, cx: &mut Context<Self>) {
        self.change_settings(|settings| settings.ram_mb = mb, cx);
    }

    /// Aplica lo escrito en el campo de memoria; vacío deja el valor que había.
    fn commit_ram(&mut self, cx: &mut Context<Self>) {
        if let Some(draft) = self.ram_draft.take() {
            self.set_ram(draft.parse().unwrap_or(self.settings.ram_mb), cx);
        }
    }

    /// Teclado del campo de memoria. Al empezar a escribir se sustituye el valor actual.
    pub(crate) fn on_ram_key(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = &event.keystroke;
        let draft = self.ram_draft.as_deref();
        let typed = match key.key.as_str() {
            "enter" => return self.commit_ram(cx),
            "up" | "down" => {
                self.commit_ram(cx);
                let mb = self.settings.ram_mb;
                return self.set_ram(
                    if key.key == "up" {
                        mb.saturating_add(RAM_STEP)
                    } else {
                        mb.saturating_sub(RAM_STEP)
                    },
                    cx,
                );
            }
            "backspace" => {
                let mut text = draft.map_or_else(|| self.settings.ram_mb.to_string(), String::from);
                text.pop();
                text
            }
            "v" if key.modifiers.secondary(cx) => {
                let pasted = cx.read_from_clipboard().and_then(|item| item.text());
                let digits = with_digits("", &pasted.unwrap_or_default());
                if digits.is_empty() {
                    return;
                }
                digits
            }
            _ => {
                let text = key.key_char.as_deref().unwrap_or_default();
                if !text.contains(|c: char| c.is_ascii_digit()) {
                    return;
                }
                with_digits(draft.unwrap_or_default(), text)
            }
        };
        self.ram_draft = Some(typed);
        cx.notify();
    }

    /// Carpeta de Minecraft del modpack, o la que contiene las instancias si aún no está instalado.
    pub(crate) fn game_dir(&self) -> PathBuf {
        self.pack.as_ref().map_or_else(
            || self.paths.instances_dir(),
            |pack| pack.instance_dir.clone(),
        )
    }

    /// Abre una carpeta en el explorador de archivos; la crea si el juego aún no lo ha hecho.
    pub(crate) fn open_folder(&mut self, folder: &Path, cx: &mut Context<Self>) {
        if let Err(error) =
            std::fs::create_dir_all(folder).and_then(|()| open::that_detached(folder))
        {
            tracing::warn!(%error, folder = %folder.display(), "no se pudo abrir la carpeta");
            self.notice = Some(format!("No se pudo abrir {}: {error}", folder.display()));
            cx.notify();
        }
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
}

impl Render for LauncherApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(theme::window())
            .font_family(theme::FONT)
            .text_size(theme::TEXT_BODY)
            .text_color(theme::text())
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|app, _: &CloseModal, _, cx| app.dismiss_modal(cx)))
            .on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
            .children(titlebar(window))
            // Los diálogos solo cubren esta parte: la ventana siempre se puede mover y cerrar.
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(views::home::render_header(self, cx))
                    .child(views::home::render_hero(self))
                    .child(views::home::render_dock(self, cx))
                    .children(views::modals::render_modal(self, window, cx)),
            )
            .children(resize_grips(window))
    }
}

/// Memoria mínima que se puede elegir.
const RAM_MIN: u32 = 1024;
/// Salto del deslizador y de las flechas del teclado.
const RAM_STEP: u32 = 256;

fn clamp_ram(mb: u32, max: u32) -> u32 {
    mb.clamp(RAM_MIN, max.max(RAM_MIN))
}

/// Memoria que corresponde a una posición del deslizador (de 0 a 1).
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "el deslizador va a saltos y la fracción nunca es negativa"
)]
pub(crate) fn ram_at(fraction: f32, max: u32) -> u32 {
    if fraction >= 1. {
        return clamp_ram(max, max);
    }
    let mb = RAM_MIN as f32 + fraction * max.saturating_sub(RAM_MIN) as f32;
    clamp_ram((mb / RAM_STEP as f32).round() as u32 * RAM_STEP, max)
}

/// Posición del deslizador (de 0 a 1) para una cantidad de memoria.
#[allow(clippy::cast_precision_loss, reason = "solo se usa para dibujar")]
pub(crate) fn ram_fraction(mb: u32, max: u32) -> f32 {
    let range = max.saturating_sub(RAM_MIN).max(1);
    (mb.saturating_sub(RAM_MIN) as f32 / range as f32).min(1.)
}

/// Añade a `text` los dígitos de `added`, hasta seis cifras en total.
fn with_digits(text: &str, added: &str) -> String {
    let digits = added.chars().filter(char::is_ascii_digit);
    text.chars().chain(digits).take(6).collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_stays_between_the_minimum_and_what_the_computer_has() {
        assert_eq!(clamp_ram(5000, 12_000), 5000);
        assert_eq!(clamp_ram(99_999, 12_000), 12_000);
        assert_eq!(clamp_ram(5, 12_000), 1024);
        assert_eq!(clamp_ram(4096, 700), 1024);
    }

    #[test]
    fn slider_moves_in_steps_and_reaches_both_ends() {
        assert_eq!(ram_at(0., 23_846), 1024);
        assert_eq!(ram_at(1., 23_846), 23_846);
        assert_eq!(ram_at(0.5, 23_846), 12_544);
        assert_eq!(ram_at(0.3, 700), 1024);
    }

    #[test]
    fn slider_handle_matches_the_saved_memory() {
        assert!((ram_fraction(8192, 15_360) - 0.5).abs() < 0.001);
        assert!(ram_fraction(1024, 1024).abs() < 0.001);
    }

    #[test]
    fn memory_field_only_accepts_a_few_digits() {
        assert_eq!(with_digits("40", "9a6 MB"), "4096");
        assert_eq!(with_digits("", "123456789"), "123456");
    }
}
