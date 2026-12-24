//! Diálogos: inicio de sesión de Microsoft y ajustes.

use gpui::{AnyElement, Context, FontWeight, div, prelude::*, px};

use crate::app::{LauncherApp, Modal};
use crate::components::button::{Button, ButtonKind};
use crate::components::modal::{backdrop, card, description, footer, title};
use crate::theme;

pub fn render_modal(app: &LauncherApp, cx: &mut Context<LauncherApp>) -> Option<AnyElement> {
    let content = match app.modal? {
        Modal::DeviceCode => device_code(app, cx),
        Modal::Settings => settings(app, cx),
    };
    Some(backdrop().child(content).into_any_element())
}

fn device_code(app: &LauncherApp, cx: &mut Context<LauncherApp>) -> AnyElement {
    let cancel = Button::new("Cancelar", ButtonKind::Secondary)
        .on_click(cx.listener(|app, _, _, cx| app.dismiss_modal(cx)));
    let card = card().child(title("Inicia sesión con Microsoft"));

    let Some(info) = &app.device_code else {
        return card
            .child(description("Pidiendo un código a Microsoft…"))
            .child(footer().child(cancel))
            .into_any_element();
    };
    card.child(description(format!(
        "Abre {} y escribe este código. El lanzador seguirá solo cuando termines.",
        info.url
    )))
    .child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .p_4()
            .rounded_xl()
            .bg(theme::field())
            .child(
                div()
                    .text_size(px(32.))
                    .line_height(px(40.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(info.code.clone()),
            )
            .child(
                Button::new(
                    if app.copied_code { "Copiado" } else { "Copiar" },
                    ButtonKind::Ghost,
                )
                .on_click(cx.listener(LauncherApp::copy_device_code)),
            ),
    )
    .child(
        footer().child(cancel).child(
            Button::new("Abrir navegador", ButtonKind::Accent)
                .on_click(cx.listener(LauncherApp::open_device_url)),
        ),
    )
    .into_any_element()
}

fn settings(app: &LauncherApp, cx: &mut Context<LauncherApp>) -> AnyElement {
    let ram_buttons = app.ram_options.iter().map(|&mb| {
        Button::new(format!("{} GB", mb / 1024), ButtonKind::Choice)
            .selected(mb == app.ram_mb)
            .on_click(cx.listener(move |app, _, _, cx| app.select_ram(mb, cx)))
    });
    let ram_buttons: Vec<_> = ram_buttons.collect();

    card()
        .child(title("Ajustes"))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Memoria para Minecraft"),
                )
                .child(div().flex().gap_2().children(ram_buttons))
                .child(description(format!(
                    "Este equipo tiene {} GB. El cambio se aplica la próxima vez que juegues.",
                    app.system_ram_mb.div_ceil(1024)
                ))),
        )
        .children((!app.is_busy() && app.account.is_some()).then(|| {
            div().flex().child(
                Button::new("Cerrar sesión", ButtonKind::Secondary)
                    .on_click(cx.listener(LauncherApp::on_logout_click)),
            )
        }))
        .child(
            footer().child(
                Button::new("Listo", ButtonKind::Accent)
                    .on_click(cx.listener(|app, _, _, cx| app.dismiss_modal(cx))),
            ),
        )
        .into_any_element()
}
