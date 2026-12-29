//! Interruptor de encendido y apagado.

use gpui::{
    App, ClickEvent, IntoElement, Role, SharedString, Toggled, Window, div, img, prelude::*, px,
};

use crate::assets::{SWITCH_OFF, SWITCH_ON};
use crate::theme;

/// Interruptor del tema; `label` lo identifica y lo describe a los lectores de pantalla.
pub fn switch(
    label: impl Into<SharedString>,
    on: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label = label.into();
    div()
        .id(gpui::ElementId::Name(label.clone()))
        .role(Role::Switch)
        .aria_label(label)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .flex_none()
        .p(px(2.))
        .border_2()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .tab_index(0)
        .focus_visible(|style| style.border_color(theme::text()))
        .on_click(on_click)
        .child(
            img(if on { SWITCH_ON } else { SWITCH_OFF })
                .w(px(38.))
                .h(px(24.)),
        )
}
