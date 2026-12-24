//! Diálogos: inicio de sesión de Microsoft y ajustes.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, Context, FontWeight, div, ease_out_quint, prelude::*, px,
};

use crate::app::{LauncherApp, Modal};
use crate::components::button::{Button, ButtonKind};
use crate::components::modal::{backdrop, card, description, footer, title};
use crate::theme;
use crate::views::home::avatar;

pub fn render_modal(app: &LauncherApp, cx: &mut Context<LauncherApp>) -> Option<AnyElement> {
    let (id, content) = match app.modal? {
        Modal::DeviceCode => ("device-code", device_code(app, cx)),
        Modal::Settings => ("settings", settings(app, cx)),
    };
    let content = div().child(content).with_animation(
        id,
        Animation::new(Duration::from_millis(320)).with_easing(ease_out_quint()),
        |content, delta| content.opacity(delta).top(px(12. * (1. - delta))),
    );
    Some(backdrop().child(content).into_any_element())
}

fn device_code(app: &LauncherApp, cx: &mut Context<LauncherApp>) -> AnyElement {
    let cancel = Button::new("Cancelar", ButtonKind::Ghost)
        .on_click(cx.listener(|app, _, _, cx| app.dismiss_modal(cx)));
    let card = card().child(title("Inicia sesión con Microsoft"));

    let Some(info) = &app.device_code else {
        return card
            .child(description("Pidiendo un código a Microsoft…"))
            .child(footer().child(cancel))
            .into_any_element();
    };
    let (copy_label, copy_icon) = if app.copied_code {
        ("Copiado", "check")
    } else {
        ("Copiar", "copy")
    };
    card.child(description(format!(
        "Abre {} y escribe este código. El lanzador seguirá solo cuando termines.",
        info.url
    )))
    .child(
        div()
            .flex()
            .gap(px(6.))
            .children(info.code.chars().map(|letter| {
                div()
                    .flex_1()
                    .h(px(60.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.))
                    .bg(theme::well())
                    .border_1()
                    .border_color(theme::edge())
                    .text_size(px(28.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(letter.to_string())
            })),
    )
    .child(
        footer()
            .child(cancel)
            .child(
                Button::new(copy_label, ButtonKind::Secondary)
                    .icon(copy_icon)
                    .on_click(cx.listener(LauncherApp::copy_device_code)),
            )
            .child(
                Button::new("Abrir navegador", ButtonKind::Accent)
                    .icon("external-link")
                    .on_click(cx.listener(LauncherApp::open_device_url)),
            ),
    )
    .into_any_element()
}

fn settings(app: &LauncherApp, cx: &mut Context<LauncherApp>) -> AnyElement {
    let ram_buttons: Vec<_> = app
        .ram_options
        .iter()
        .map(|&mb| {
            Button::new(format!("{} GB", mb / 1024), ButtonKind::Choice)
                .selected(mb == app.ram_mb)
                .on_click(cx.listener(move |app, _, _, cx| app.select_ram(mb, cx)))
        })
        .collect();

    card()
        .child(title("Ajustes"))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child("Memoria para Minecraft"),
                )
                .child(
                    div()
                        .flex()
                        .gap_1()
                        .p_1()
                        .rounded(px(12.))
                        .bg(theme::well())
                        .children(ram_buttons),
                )
                .child(description(format!(
                    "Este equipo tiene {} GB. El cambio se aplica la próxima vez que juegues.",
                    app.system_ram_mb.div_ceil(1024)
                ))),
        )
        .children(app.account.as_ref().map(|account| {
            div()
                .flex()
                .items_center()
                .gap_3()
                .pt_6()
                .border_t_1()
                .border_color(theme::edge())
                .child(avatar(app, account, 40.))
                .child(div().flex_1().truncate().child(account.username.clone()))
                .children((!app.is_busy()).then(|| {
                    Button::new("Cerrar sesión", ButtonKind::Secondary)
                        .icon("log-out")
                        .on_click(cx.listener(LauncherApp::on_logout_click))
                }))
        }))
        .child(
            footer().child(
                Button::new("Listo", ButtonKind::Accent)
                    .on_click(cx.listener(|app, _, _, cx| app.dismiss_modal(cx))),
            ),
        )
        .into_any_element()
}
