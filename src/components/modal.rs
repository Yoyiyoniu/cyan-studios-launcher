//! Piezas compartidas por los modales.

use gpui::{Div, div, prelude::*, px};

use crate::theme;

/// Velo oscuro que cubre la ventana y centra el contenido.
pub fn backdrop() -> Div {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme::scrim())
        .occlude()
}

/// Tarjeta del modal.
pub fn card() -> Div {
    div()
        .w(px(480.))
        .flex()
        .flex_col()
        .gap_5()
        .p_8()
        .rounded_2xl()
        .bg(theme::modal())
        .border_1()
        .border_color(theme::border())
        .shadow_xl()
        .text_color(theme::text())
}

/// Título del modal.
pub fn title(text: impl Into<String>) -> Div {
    div()
        .text_size(px(28.))
        .line_height(px(34.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(theme::text())
        .child(text.into())
}

/// Texto descriptivo.
pub fn description(text: impl Into<String>) -> Div {
    div()
        .text_size(px(15.))
        .line_height(px(22.))
        .text_color(theme::text_muted())
        .child(text.into())
}

/// Fila de acciones al pie del modal.
pub fn footer() -> Div {
    div().flex().items_center().justify_end().gap_3().pt_1()
}
