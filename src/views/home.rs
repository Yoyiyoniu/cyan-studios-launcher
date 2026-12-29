//! Pantalla principal: cabecera, título del modpack y panel inferior con estado y botón de jugar.

use gpui::{
    AnyElement, Context, Div, ObjectFit, Role, SharedString, div, img, linear_color_stop,
    linear_gradient, prelude::*, px, rgba,
};
use launcher_core::Account;

use crate::app::{LauncherApp, Phase, human_bytes};
use crate::assets;
use crate::components::button::{Button, ButtonKind};
use crate::components::icon::icon;
use crate::components::ore::{field, panel};
use crate::components::progress::progress_bar;
use crate::theme;

pub fn render_header(app: &LauncherApp, cx: &mut Context<LauncherApp>) -> Div {
    panel()
        .p_2()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_1()
                .text_size(theme::TEXT_BODY)
                .child(img(assets::LOGO).w(px(27.)).h(px(36.)))
                .child("Cyan Studios"),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .children(app.account.as_ref().map(|account| {
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(avatar(app, account, 36.))
                        .child(
                            div()
                                .text_size(theme::TEXT_SMALL)
                                .child(account.username.clone()),
                        )
                }))
                .child(
                    Button::new("Ajustes", ButtonKind::Secondary)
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
            .border_2()
            .border_color(theme::outline())
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        None => field()
            .size(px(size))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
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
    div()
        .relative()
        .overflow_hidden()
        .flex_1()
        .flex()
        .flex_col()
        .justify_end()
        .gap_4()
        .p_6()
        .child(
            img(assets::BACKGROUND)
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Cover),
        )
        // Oscurece solo la parte baja, donde va el título.
        .child(div().absolute().inset_0().bg(linear_gradient(
            180.,
            linear_color_stop(rgba(0x1c1d1d00), 0.4),
            linear_color_stop(rgba(0x1c1d1de6), 1.),
        )))
        .child(
            img(assets::WORDMARK)
                .id("wordmark")
                .role(Role::Image)
                .aria_label("Cyanuront")
                .w(px(620.))
                .h(px(95.)),
        )
        .child(
            div()
                .flex()
                // Reserva el sitio para que el título no salte cuando llega la versión.
                .h(px(36.))
                .children(app.pack.as_ref().map(|pack| {
                    div()
                        .bg(theme::control())
                        .border_2()
                        .border_color(theme::control_edge())
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .text_size(theme::TEXT_SMALL)
                        .child(div().text_color(theme::text_muted()).child("Versión"))
                        .child(pack.version_id.clone())
                })),
        )
}

/// Panel inferior: a la izquierda qué está pasando, a la derecha el botón de jugar.
pub fn render_dock(app: &LauncherApp, cx: &mut Context<LauncherApp>) -> Div {
    let (label, icon_name, busy) = play_button(app);
    let mut button = Button::new(label, ButtonKind::Primary)
        .enabled(!busy && app.modal.is_none())
        .on_click(cx.listener(LauncherApp::on_play_click));
    if let Some(name) = icon_name {
        button = button.icon(name);
    }

    panel()
        .flex()
        .items_center()
        .gap_6()
        .p_4()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_2()
                .child(render_status(app))
                .children(app.notice.clone().map(|notice| {
                    div()
                        .text_size(theme::TEXT_SMALL)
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
        Phase::Failed => ("Reintentar", Some("refresh"), false),
        Phase::PackReady if app.account.is_none() => ("Iniciar sesión", Some("accounts"), false),
        Phase::PackReady => ("Jugar", Some("launch"), false),
    }
}

fn render_status(app: &LauncherApp) -> AnyElement {
    match app.phase {
        Phase::PreparingPack | Phase::Launching => render_progress(app),
        Phase::Authenticating => message(
            "accounts",
            "Esperando a Microsoft",
            "Escribe el código en el navegador para continuar",
        ),
        Phase::Running => message(
            "status-running",
            "Minecraft está abierto",
            "Vuelve aquí cuando cierres el juego",
        ),
        Phase::Failed => message(
            "status-bad",
            "No se pudo completar",
            app.error.clone().unwrap_or_default(),
        ),
        Phase::PackReady if app.account.is_none() => message(
            "status-good",
            "Modpack listo",
            "Inicia sesión con tu cuenta de Minecraft para jugar",
        ),
        Phase::PackReady => message(
            "status-good",
            "Todo listo",
            format!("Minecraft usará {} MB de memoria", app.settings.ram_mb),
        ),
    }
}

fn message(icon_name: &str, title: &'static str, detail: impl Into<SharedString>) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap_3()
        .child(icon(icon_name).size(px(48.)))
        .child(
            div()
                .min_w_0()
                .child(
                    div()
                        .text_size(theme::TEXT_BODY)
                        .line_height(px(24.))
                        .child(title),
                )
                .child(
                    div()
                        .text_size(theme::TEXT_SMALL)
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
                .text_size(theme::TEXT_BODY)
                .truncate()
                .child(progress.text()),
        )
        .child(progress_bar("progress", fraction, amount))
        .into_any_element()
}
