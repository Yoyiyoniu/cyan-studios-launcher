//! Pantalla principal: cabecera, título del modpack y panel inferior con estado y botón de jugar.

use gpui::{
    AnyElement, Context, Div, FontWeight, Hsla, ObjectFit, SharedString, div, img, prelude::*, px,
};
use launcher_core::Account;

use crate::app::{LauncherApp, Phase, human_bytes};
use crate::components::button::{Button, ButtonKind};
use crate::components::glass::glass;
use crate::components::icon::icon;
use crate::components::progress::progress_blocks;
use crate::theme;

const DEFAULT_PACK_NAME: &str = "Cyantunieland";

pub fn render_header(app: &LauncherApp, cx: &mut Context<LauncherApp>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .px_2()
                .text_size(px(20.))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Cyan Studios"),
        )
        .child(
            glass(16.)
                .flex()
                .items_center()
                .gap_2()
                .p_1()
                .children(app.account.as_ref().map(|account| {
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .pl_1()
                        .pr_2()
                        .child(avatar(app, account, 36.))
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(account.username.clone()),
                        )
                }))
                .child(
                    Button::new("Ajustes", ButtonKind::Ghost)
                        .icon("settings")
                        .enabled(app.modal.is_none())
                        .on_click(cx.listener(LauncherApp::on_settings_click)),
                ),
        )
}

/// Cara de la skin del jugador, o su inicial mientras llega.
pub fn avatar(app: &LauncherApp, account: &Account, size: f32) -> AnyElement {
    match &app.avatar {
        Some(image) => img(image.clone())
            .size(px(size))
            .flex_none()
            .rounded(px(8.))
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        None => div()
            .size(px(size))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(px(8.))
            .bg(theme::well())
            .font_weight(FontWeight::MEDIUM)
            .child(
                account
                    .username
                    .chars()
                    .take(1)
                    .collect::<String>()
                    .to_uppercase(),
            )
            .into_any_element(),
    }
}

pub fn render_hero(app: &LauncherApp) -> Div {
    let name = app
        .pack
        .as_ref()
        .map_or_else(|| DEFAULT_PACK_NAME.to_string(), |pack| pack.name.clone());
    let facts = app.pack.iter().flat_map(|pack| {
        [
            ("Versión", pack.version_id.clone()),
            ("Minecraft", pack.minecraft_version.clone()),
            ("Fabric", pack.fabric_loader.clone()),
        ]
    });

    div()
        .flex_1()
        .flex()
        .flex_col()
        .justify_end()
        .gap_4()
        .px_2()
        .pb_8()
        .child(
            div()
                .text_size(px(88.))
                .line_height(px(92.))
                .font_weight(FontWeight::MEDIUM)
                .child(name),
        )
        .child(
            div()
                .flex()
                .gap_2()
                // Reserva el sitio para que el título no salte cuando llegan los datos.
                .h(px(36.))
                .children(facts.map(|(label, value)| {
                    glass(10.)
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .text_size(px(14.))
                        .child(div().text_color(theme::text_muted()).child(label))
                        .child(div().font_weight(FontWeight::MEDIUM).child(value))
                })),
        )
}

/// Panel inferior: a la izquierda qué está pasando, a la derecha el botón de jugar.
pub fn render_dock(app: &LauncherApp, cx: &mut Context<LauncherApp>) -> Div {
    let (label, icon_name, busy) = play_button(app);
    let mut button = Button::new(label, ButtonKind::Primary)
        .busy(busy)
        .enabled(!busy && app.modal.is_none())
        .on_click(cx.listener(LauncherApp::on_play_click));
    if let Some(name) = icon_name {
        button = button.icon(name);
    }

    glass(24.)
        .flex()
        .items_center()
        .gap_6()
        .p_3()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_2()
                .pl_3()
                .child(render_status(app))
                .children(app.notice.clone().map(|notice| {
                    div()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .text_color(theme::warning())
                        .child(notice)
                })),
        )
        .child(button)
}

/// Texto e icono del botón principal, y si hay trabajo en curso.
fn play_button(app: &LauncherApp) -> (&'static str, Option<&'static str>, bool) {
    match app.phase {
        Phase::PreparingPack | Phase::Launching => ("Preparando…", None, true),
        Phase::Authenticating => ("Esperando…", None, true),
        Phase::Running => ("En ejecución", None, true),
        Phase::Failed => ("Reintentar", Some("rotate-cw"), false),
        Phase::PackReady if app.account.is_none() => ("Iniciar sesión", Some("log-in"), false),
        Phase::PackReady => ("Jugar", Some("play"), false),
    }
}

fn render_status(app: &LauncherApp) -> AnyElement {
    match app.phase {
        Phase::PreparingPack | Phase::Launching => render_progress(app),
        Phase::Authenticating => message(
            "log-in",
            theme::accent(),
            "Esperando a Microsoft",
            "Escribe el código en el navegador para continuar",
        ),
        Phase::Running => message(
            "play",
            theme::success(),
            "Minecraft está abierto",
            "Vuelve aquí cuando cierres el juego",
        ),
        Phase::Failed => message(
            "circle-alert",
            theme::danger(),
            "No se pudo completar",
            app.error.clone().unwrap_or_default(),
        ),
        Phase::PackReady if app.account.is_none() => message(
            "check",
            theme::success(),
            "Modpack listo",
            "Inicia sesión con tu cuenta de Minecraft para jugar",
        ),
        Phase::PackReady => message(
            "check",
            theme::success(),
            "Todo listo",
            format!("Minecraft usará {} GB de memoria", app.ram_mb / 1024),
        ),
    }
}

fn message(
    icon_name: &str,
    color: Hsla,
    title: &'static str,
    detail: impl Into<SharedString>,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap_3()
        .child(
            div()
                .size(px(40.))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .rounded(px(12.))
                .bg(theme::well())
                .child(icon(icon_name, color)),
        )
        .child(
            div()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(16.))
                        .line_height(px(24.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .text_color(theme::text_muted())
                        .child(detail.into()),
                ),
        )
        .into_any_element()
}

fn render_progress(app: &LauncherApp) -> AnyElement {
    let progress = &app.progress;
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "solo se usa para dibujar"
    )]
    let fraction =
        (progress.total > 0).then(|| (progress.downloaded as f64 / progress.total as f64) as f32);
    let amount = fraction.map(|fraction| {
        format!(
            "{} de {} · {:.0} %",
            human_bytes(progress.downloaded),
            human_bytes(progress.total),
            fraction * 100.
        )
    });
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .line_height(px(24.))
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(progress.stage.clone()),
                )
                .children(amount.map(|amount| {
                    div()
                        .flex_none()
                        .text_size(px(14.))
                        .text_color(theme::text_muted())
                        .child(amount)
                })),
        )
        .child(progress_blocks("progress", fraction))
        .into_any_element()
}
