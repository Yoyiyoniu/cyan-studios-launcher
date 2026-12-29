//! Deslizador horizontal.

use std::rc::Rc;

use gpui::{
    App, DispatchPhase, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, RenderOnce, Role, SharedString, Window, canvas, div, prelude::*, px, relative,
};

use crate::components::ore::Look;
use crate::theme;

const HANDLE_WIDTH: Pixels = px(13.);
const HANDLE: Look = Look::thin(0x47484a, 0x646567, 0x2a2b2c);
const HANDLE_HOVER: Look = Look::thin(0x646567, 0x737476, 0x2a2b2c);

type ChangeHandler = Rc<dyn Fn(f32, &mut Window, &mut App)>;

/// Deslizador; la posición y los cambios son fracciones de 0 a 1. `label` lo identifica.
#[derive(IntoElement)]
pub struct Slider {
    label: SharedString,
    fraction: f32,
    on_change: ChangeHandler,
}

impl Slider {
    pub fn new(
        label: impl Into<SharedString>,
        fraction: f32,
        on_change: impl Fn(f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            fraction,
            on_change: Rc::new(on_change),
        }
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let dragging = window.use_keyed_state(self.label.clone(), cx, |_, _| false);
        let on_change = self.on_change;
        // Se escucha en la ventana para poder seguir arrastrando fuera del deslizador.
        let listener = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let move_to = Rc::new(move |x: Pixels, window: &mut Window, cx: &mut App| {
                    let start = bounds.left() + HANDLE_WIDTH / 2.;
                    let fraction = (x - start) / (bounds.size.width - HANDLE_WIDTH);
                    on_change(fraction.clamp(0., 1.), window, cx);
                });
                window.on_mouse_event({
                    let (dragging, move_to) = (dragging.clone(), move_to.clone());
                    move |event: &MouseDownEvent, phase, window, cx| {
                        if phase == DispatchPhase::Bubble
                            && event.button == MouseButton::Left
                            && bounds.contains(&event.position)
                        {
                            dragging.write(cx, true);
                            move_to(event.position.x, window, cx);
                        }
                    }
                });
                window.on_mouse_event({
                    let dragging = dragging.clone();
                    move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase == DispatchPhase::Bubble && event.dragging() && *dragging.read(cx)
                        {
                            move_to(event.position.x, window, cx);
                        }
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                    if *dragging.read(cx) {
                        dragging.write(cx, false);
                    }
                });
            },
        )
        .absolute()
        .inset_0();

        div()
            .id(self.label.clone())
            .role(Role::Slider)
            .aria_label(self.label)
            .aria_numeric_value(f64::from(self.fraction))
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(1.)
            .relative()
            .h(px(24.))
            .flex()
            .items_center()
            .px(HANDLE_WIDTH / 2.)
            .cursor_pointer()
            .child(listener)
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(8.))
                    .bg(theme::window())
                    .border_2()
                    .border_color(theme::outline())
                    .child(
                        div()
                            .h_full()
                            .w(relative(self.fraction))
                            .bg(theme::control()),
                    )
                    .child(
                        HANDLE
                            .apply(div().id("handle"))
                            .absolute()
                            .top(px(-6.5))
                            .left(relative(self.fraction))
                            .ml(-HANDLE_WIDTH / 2.)
                            .w(HANDLE_WIDTH)
                            .h(px(17.))
                            .border_2()
                            .border_color(theme::outline())
                            .hover(|style| HANDLE_HOVER.apply(style)),
                    ),
            )
    }
}
