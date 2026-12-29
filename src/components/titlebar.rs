//! Barra de título propia para los escritorios que no la ponen, como GNOME en Wayland.

use gpui::{
    CursorStyle, Decorations, Div, Hsla, MouseButton, ResizeEdge, Role, Window, div, img,
    prelude::*, px,
};

use crate::assets::{WINDOW_CLOSE, WINDOW_MAXIMIZE, WINDOW_MINIMIZE};
use crate::theme;

/// Grosor de la zona del borde desde la que se cambia el tamaño.
const GRIP: f32 = 6.;

/// Barra para mover la ventana, con sus botones. `None` si ya la pone el sistema.
pub fn titlebar(window: &Window) -> Option<Div> {
    let Decorations::Client { .. } = window.window_decorations() else {
        return None;
    };
    let controls = window.window_controls();
    let bar = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .h(px(32.))
        .bg(theme::window())
        .text_size(theme::TEXT_SMALL)
        .on_mouse_down(MouseButton::Left, |event, window, _| {
            if event.click_count == 2 {
                window.zoom_window();
            } else {
                window.start_window_move();
            }
        })
        .on_mouse_down(MouseButton::Right, |event, window, _| {
            window.show_window_menu(event.position);
        })
        .child(div().px_3().child("Cyan Studios Launcher"))
        .child(
            div()
                .flex()
                .h_full()
                .when(controls.minimize, |buttons| {
                    buttons.child(control(
                        "Minimizar",
                        WINDOW_MINIMIZE,
                        theme::control(),
                        |window| window.minimize_window(),
                    ))
                })
                .when(controls.maximize, |buttons| {
                    buttons.child(control(
                        "Maximizar",
                        WINDOW_MAXIMIZE,
                        theme::control(),
                        |window| window.zoom_window(),
                    ))
                })
                .child(control(
                    "Cerrar",
                    WINDOW_CLOSE,
                    theme::danger(),
                    Window::remove_window,
                )),
        );
    Some(bar)
}

fn control(
    label: &'static str,
    glyph: &'static str,
    hover: Hsla,
    action: fn(&mut Window),
) -> impl IntoElement {
    div()
        .id(label)
        .role(Role::Button)
        .aria_label(label)
        .flex()
        .items_center()
        .justify_center()
        .w(px(44.))
        .h_full()
        .hover(move |style| style.bg(hover))
        // Pulsar un botón no debe empezar a mover la ventana.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, _| action(window))
        .child(img(glyph).size(px(10.)))
}

/// Bordes para cambiar el tamaño; van encima de todo. Vacío si los pone el sistema.
pub fn resize_grips(window: &Window) -> Vec<Div> {
    let Decorations::Client { tiling } = window.window_decorations() else {
        return Vec::new();
    };
    if tiling.is_tiled() || window.is_maximized() {
        return Vec::new();
    }
    let strip = || div().absolute();
    let grip = px(GRIP);
    // Las esquinas van al final para quedar por encima de los lados.
    [
        (ResizeEdge::Top, strip().top_0().left_0().w_full().h(grip)),
        (
            ResizeEdge::Bottom,
            strip().bottom_0().left_0().w_full().h(grip),
        ),
        (ResizeEdge::Left, strip().top_0().left_0().h_full().w(grip)),
        (
            ResizeEdge::Right,
            strip().top_0().right_0().h_full().w(grip),
        ),
        (ResizeEdge::TopLeft, strip().top_0().left_0().size(grip)),
        (ResizeEdge::TopRight, strip().top_0().right_0().size(grip)),
        (
            ResizeEdge::BottomLeft,
            strip().bottom_0().left_0().size(grip),
        ),
        (
            ResizeEdge::BottomRight,
            strip().bottom_0().right_0().size(grip),
        ),
    ]
    .map(|(edge, strip)| {
        strip
            .occlude()
            .cursor(match edge {
                ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
                ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
                ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
                ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
            })
            .on_mouse_down(MouseButton::Left, move |_, window, _| {
                window.start_window_resize(edge);
            })
    })
    .into()
}
