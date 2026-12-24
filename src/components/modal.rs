//! Piezas compartidas por los modales.

use gpui::{Div, div, prelude::*, px};

use crate::components::glass::glass;
use crate::theme;

/// Velo que cubre la ventana y centra el contenido.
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
    glass(24.).w(px(480.)).flex().flex_col().gap_6().p_8()
}

/// Título del modal.
pub fn title(text: impl Into<String>) -> Div {
    div()
        .text_size(px(28.))
        .line_height(px(32.))
        .font_weight(gpui::FontWeight::MEDIUM)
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
    div().flex().items_center().justify_end().gap_2()
}
