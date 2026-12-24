//! Pantalla principal: barra superior, héroe y panel de progreso.

use gpui::{AnyElement, Context, FontWeight, ObjectFit, div, img, prelude::*, px};

use crate::app::{LauncherApp, Phase, human_bytes};
use crate::components::button::{Button, ButtonKind};
use crate::components::progress::progress_bar;
use crate::theme;

const DEFAULT_PACK_NAME: &str = "Cyantunieland";

pub fn render_header(app: &LauncherApp, cx: &mut Context<LauncherApp>) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(72.))
        .px_6()
        .bg(theme::nav())
        .child(
            div()
                .text_size(px(20.))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Cyan Studios"),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .children(render_profile(app))
                .child(
                    Button::new("Ajustes", ButtonKind::Ghost)
                        .enabled(app.modal.is_none())
                        .on_click(cx.listener(LauncherApp::on_settings_click)),
                ),
        )
        .into_any_element()
}

fn render_profile(app: &LauncherApp) -> Option<AnyElement> {
    let account = app.account.as_ref()?;
    let avatar = match &app.avatar {
        Some(image) => img(image.clone())
            .size_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        None => account
            .username
            .chars()
            .take(1)
            .collect::<String>()
            .to_uppercase()
            .into_any_element(),
    };
    Some(
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .size(px(36.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_lg()
                    .overflow_hidden()
                    .bg(theme::button())
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(avatar),
            )
            .child(div().text_size(px(16.)).child(account.username.clone()))
            .into_any_element(),
    )
}

pub fn render_hero(app: &LauncherApp, cx: &mut Context<LauncherApp>) -> AnyElement {
    let name = app
        .pack
        .as_ref()
        .map_or_else(|| DEFAULT_PACK_NAME.to_string(), |pack| pack.name.clone());
    let details = app.pack.as_ref().map(|pack| {
        format!(
            "Versión {} · Minecraft {} · Fabric {}",
            pack.version_id, pack.minecraft_version, pack.fabric_loader
        )
    });
    let (label, busy) = play_label(app);

    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .px_6()
        // Compensa la barra superior y deja libre la esquina del progreso.
        .pb(px(72.))
        .child(
            div()
                .text_size(px(72.))
                .line_height(px(80.))
                .text_center()
                .font_weight(FontWeight::SEMIBOLD)
                .child(name),
        )
        .child(
            div()
                .mt_2()
                .h(px(24.))
                .text_size(px(16.))
                .line_height(px(24.))
                .text_color(theme::text_muted())
                .children(details),
        )
        .child(
            div().mt_8().child(
                Button::new(label, ButtonKind::Primary)
                    .busy(busy)
                    .enabled(!busy && app.phase != Phase::Running && app.modal.is_none())
                    .on_click(cx.listener(LauncherApp::on_play_click)),
            ),
        )
        .children(app.notice.clone().map(|notice| {
            div()
                .mt_4()
                .max_w(px(560.))
                .text_center()
                .text_size(px(14.))
                .line_height(px(20.))
                .text_color(theme::warning())
                .child(notice)
        }))
        .into_any_element()
}

/// Texto del botón principal y si hay trabajo en curso.
fn play_label(app: &LauncherApp) -> (&'static str, bool) {
    match app.phase {
        Phase::PreparingPack | Phase::Launching => ("Preparando…", true),
        Phase::Authenticating => ("Iniciando sesión…", true),
        Phase::Running => ("En ejecución", false),
        Phase::Failed => ("Reintentar", false),
        Phase::PackReady if app.account.is_none() => ("Iniciar sesión", false),
        Phase::PackReady => ("Jugar", false),
    }
}

pub fn render_progress_panel(app: &LauncherApp) -> AnyElement {
    let panel = div()
        .absolute()
        .left_6()
        .bottom_6()
        .w(px(400.))
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded_xl()
        .bg(theme::panel())
        .border_1()
        .border_color(theme::border_faint())
        .text_size(px(14.))
        .line_height(px(20.));

    if app.phase == Phase::Failed {
        return panel
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::danger())
                    .child("No se pudo completar"),
            )
            .children(app.error.clone())
            .into_any_element();
    }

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
    panel
        .child(
            div()
                .flex()
                .justify_between()
                .gap_4()
                .child(progress.stage.clone())
                .children(amount.map(|amount| {
                    div()
                        .flex_none()
                        .text_color(theme::text_muted())
                        .child(amount)
                })),
        )
        .child(progress_bar("progress", fraction))
        .into_any_element()
}
