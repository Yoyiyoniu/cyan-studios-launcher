//! Diálogos: inicio de sesión de Microsoft y ajustes.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, Context, Div, Role, SharedString, Window, div,
    ease_out_quint, prelude::*, px,
};

use launcher_core::Settings;

use crate::app::{LauncherApp, Modal, SettingsTab, ram_at, ram_fraction};
use crate::components::button::{Button, ButtonKind};
use crate::components::modal::{backdrop, card, description, footer, title};
use crate::components::ore::{field, group, panel};
use crate::components::slider::Slider;
use crate::components::switch::switch;
use crate::theme;
use crate::views::home::avatar;

pub fn render_modal(
    app: &LauncherApp,
    window: &Window,
    cx: &mut Context<LauncherApp>,
) -> Option<AnyElement> {
    let (id, content) = match app.modal? {
        Modal::DeviceCode => ("device-code", device_code(app, cx)),
        Modal::Settings => ("settings", settings(app, window, cx)),
    };
    let content = div().child(content).with_animation(
        id,
        Animation::new(Duration::from_millis(320)).with_easing(ease_out_quint()),
        |content, delta| content.opacity(delta).top(px(12. * (1. - delta))),
    );
    Some(backdrop().child(content).into_any_element())
}

fn device_code(app: &LauncherApp, cx: &mut Context<LauncherApp>) -> AnyElement {
    let cancel = Button::new("Cancelar", ButtonKind::Secondary)
        .on_click(cx.listener(|app, _, _, cx| app.dismiss_modal(cx)));
    let dialog = card().child(title("Inicia sesión con Microsoft"));

    let Some(info) = &app.device_code else {
        return dialog
            .child(description("Pidiendo un código a Microsoft…"))
            .child(footer().child(cancel))
            .into_any_element();
    };
    let (copy_label, copy_icon) = if app.copied_code {
        ("Copiado", "status-good")
    } else {
        ("Copiar", "copy")
    };
    dialog
        .child(description(format!(
            "Abre {} y escribe este código. El lanzador seguirá solo cuando termines.",
            info.url
        )))
        .child(
            div()
                .flex()
                .gap(px(6.))
                .children(info.code.chars().map(|letter| {
                    field()
                        .flex_1()
                        .h(px(60.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(theme::TEXT_TITLE)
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
                        .icon("shortcut")
                        .on_click(cx.listener(LauncherApp::open_device_url)),
                ),
        )
        .into_any_element()
}

fn settings(app: &LauncherApp, window: &Window, cx: &mut Context<LauncherApp>) -> AnyElement {
    let tabs = [
        ("Juego", "minecraft", SettingsTab::Game),
        ("Launcher", "launcher", SettingsTab::Launcher),
        ("Cuenta", "accounts", SettingsTab::Account),
    ]
    .map(|(label, icon, tab)| {
        Button::new(label, ButtonKind::Page)
            .icon(icon)
            .selected(tab == app.settings_tab)
            .on_click(cx.listener(move |app, _, _, cx| {
                app.settings_tab = tab;
                cx.notify();
            }))
    });
    let (name, content) = match app.settings_tab {
        SettingsTab::Game => ("Juego", game_settings(app, window, cx)),
        SettingsTab::Launcher => ("Launcher", launcher_settings(app, cx)),
        SettingsTab::Account => ("Cuenta", account_settings(app, cx)),
    };

    card()
        .child(
            div()
                .flex()
                .gap_4()
                // Altura fija para que el diálogo no salte al cambiar de sección.
                .h(px(408.))
                .child(panel().flex_none().w(px(200.)).p_2().children(tabs))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .text_size(theme::TEXT_SMALL)
                        .child(title(name))
                        .child(content.flex().flex_col().gap_4()),
                ),
        )
        .child(
            footer()
                .child(
                    Button::new("Restablecer ajustes", ButtonKind::Danger).on_click(cx.listener(
                        |app, _, _, cx| {
                            app.change_settings(|settings| *settings = Settings::default(), cx);
                        },
                    )),
                )
                .child(
                    Button::new("Listo", ButtonKind::Accent)
                        .on_click(cx.listener(|app, _, _, cx| app.dismiss_modal(cx))),
                ),
        )
        .into_any_element()
}

fn game_settings(app: &LauncherApp, window: &Window, cx: &mut Context<LauncherApp>) -> Div {
    let entity = cx.entity();
    let resolutions = [
        None,
        Some((1280, 720)),
        Some((1600, 900)),
        Some((1920, 1080)),
    ]
    .map(|resolution| {
        let label = resolution.map_or_else(
            || "Automático".to_string(),
            |(width, height)| format!("{width}×{height}"),
        );
        Button::new(label, ButtonKind::Choice)
            .selected(resolution == app.settings.resolution)
            .on_click(cx.listener(move |app, _, _, cx| {
                app.change_settings(|settings| settings.resolution = resolution, cx);
            }))
    });

    div()
        .child(group(
            "Memoria",
            div()
                .child(row(
                    label(
                        "Memoria para el juego",
                        format!(
                            "Hasta {} MB. Deja algo libre para el sistema",
                            app.ram_max_mb
                        ),
                    ),
                    memory_field(app, window, cx),
                ))
                .child(Slider::new(
                    "Memoria para el juego",
                    ram_fraction(app.settings.ram_mb, app.ram_max_mb),
                    move |fraction, _, cx| {
                        entity.update(cx, |app, cx| {
                            app.set_ram(ram_at(fraction, app.ram_max_mb), cx);
                        });
                    },
                )),
        ))
        .child(group(
            "Ventana de Minecraft",
            div().child(choices(resolutions)).child(row(
                label(
                    "Pantalla completa",
                    "Abre Minecraft ocupando toda la pantalla",
                ),
                switch(
                    "Pantalla completa",
                    app.settings.fullscreen,
                    cx.listener(|app, _, _, cx| {
                        app.change_settings(
                            |settings| settings.fullscreen = !settings.fullscreen,
                            cx,
                        );
                    }),
                ),
            )),
        ))
}

/// Campo para escribir la memoria en MB. Enfocado y sin escribir, el valor aparece seleccionado.
fn memory_field(app: &LauncherApp, window: &Window, cx: &mut Context<LauncherApp>) -> AnyElement {
    let focused = app.ram_focus.is_focused(window);
    let text = app
        .ram_draft
        .clone()
        .unwrap_or_else(|| app.settings.ram_mb.to_string());
    field()
        .id("memory-field")
        .role(Role::SpinButton)
        .aria_label("Memoria en MB")
        .aria_numeric_value(f64::from(app.settings.ram_mb))
        .aria_max_numeric_value(f64::from(app.ram_max_mb))
        .track_focus(&app.ram_focus)
        .on_key_down(cx.listener(LauncherApp::on_ram_key))
        .flex()
        .flex_none()
        .items_center()
        .justify_end()
        .gap_2()
        .w(px(120.))
        .h(px(36.))
        .pt_1()
        .px_2()
        .cursor_text()
        .focus(|style| style.border_color(theme::text()))
        .child(
            div()
                .flex()
                .items_center()
                .when(focused && app.ram_draft.is_none(), |value| {
                    value.bg(theme::accent())
                })
                .child(text)
                .when(focused && app.ram_draft.is_some(), |value| {
                    value.child(div().w(px(2.)).h(px(16.)).bg(theme::text()))
                }),
        )
        .child(div().text_color(theme::text_muted()).child("MB"))
        .into_any_element()
}

fn launcher_settings(app: &LauncherApp, cx: &mut Context<LauncherApp>) -> Div {
    div()
        .child(group(
            "Al jugar",
            div().child(row(
                label(
                    "Minimizar al jugar",
                    "El launcher se aparta cuando se abre Minecraft",
                ),
                switch(
                    "Minimizar al jugar",
                    app.settings.minimize_on_play,
                    cx.listener(|app, _, _, cx| {
                        app.change_settings(
                            |settings| settings.minimize_on_play = !settings.minimize_on_play,
                            cx,
                        );
                    }),
                ),
            )),
        ))
        .child(group(
            "Archivos",
            div()
                .child(row(
                    label(
                        "Archivos del modpack",
                        "Descarga lo que falte o esté dañado",
                    ),
                    Button::new("Comprobar", ButtonKind::Secondary)
                        .icon("refresh")
                        .enabled(!app.is_busy())
                        .on_click(cx.listener(|app, _, _, cx| app.verify_pack(cx))),
                ))
                .child(row(
                    label("Carpeta del juego", "Mundos, capturas y mods"),
                    Button::new("Abrir carpeta", ButtonKind::Secondary)
                        .icon("viewfolder")
                        .on_click(cx.listener(|app, _, _, cx| {
                            let folder = app.game_dir();
                            app.open_folder(&folder, cx);
                        })),
                ))
                .child(row(
                    label("Registro", "Útil para pedir ayuda si el juego falla"),
                    Button::new("Abrir registro", ButtonKind::Secondary)
                        .icon("log")
                        .on_click(cx.listener(|app, _, _, cx| {
                            let folder = app.paths.logs_dir();
                            app.open_folder(&folder, cx);
                        })),
                )),
        ))
}

fn account_settings(app: &LauncherApp, cx: &mut Context<LauncherApp>) -> Div {
    let content = match &app.account {
        None => row(
            label("Sin sesión iniciada", "Hace falta para jugar"),
            Button::new("Iniciar sesión", ButtonKind::Accent)
                .icon("accounts")
                .enabled(app.pack.is_some() && !app.is_busy())
                .on_click(cx.listener(|app, _, _, cx| app.start_auth(cx))),
        ),
        Some(account) => row(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(avatar(app, account, 44.))
                .child(label(account.username.clone(), "Cuenta de Microsoft")),
            Button::new("Cerrar sesión", ButtonKind::Secondary)
                .icon("status-bad")
                .enabled(!app.is_busy())
                .on_click(cx.listener(LauncherApp::on_logout_click)),
        ),
    };
    div().child(group("Microsoft", div().child(content)))
}

/// Fila de opciones excluyentes.
fn choices(buttons: impl IntoIterator<Item = Button>) -> Div {
    div().flex().gap_1().children(buttons)
}

/// Nombre de un ajuste y su explicación.
fn label(name: impl Into<SharedString>, detail: impl Into<String>) -> Div {
    div().child(name.into()).child(description(detail))
}

/// Ajuste con su control a la derecha.
fn row(text: Div, control: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .child(text.min_w_0())
        .child(control)
}
