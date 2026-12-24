//! Cristal esmerilado: cada panel enseña desenfocada la parte de la escena que tiene detrás.

use gpui::{
    Bounds, BoxShadow, Corners, Div, ObjectFit, canvas, div, fill, linear_color_stop,
    linear_gradient, point, prelude::*, px, rgba,
};

use crate::assets;
use crate::theme;

/// Panel de cristal. Tiene posición `relative`; el contenido se añade como hijo.
///
/// GPUI no desenfoca lo que hay detrás de un elemento, así que se pinta un recorte de la escena ya
/// desenfocada, colocada igual que el fondo de la ventana.
pub fn glass(radius: f32) -> Div {
    let pane = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let corners = Corners::all(px(radius - 1.));
            if let Some(scene) = assets::blurred_background() {
                let viewport = Bounds::new(point(px(0.), px(0.)), window.viewport_size());
                let scene_bounds = ObjectFit::Cover.get_bounds(viewport, scene.size(0));
                if let Err(error) =
                    window.paint_image(bounds, scene_bounds, corners, scene, 0, false)
                {
                    tracing::warn!(%error, "no se pudo pintar el cristal");
                }
            }
            // Más claro arriba, por donde entra la luz; más denso abajo, para leer el texto.
            window.paint_quad(
                fill(
                    bounds,
                    linear_gradient(
                        180.,
                        linear_color_stop(rgba(0x0b364680), 0.),
                        linear_color_stop(rgba(0x041a24b8), 1.),
                    ),
                )
                .corner_radii(corners),
            );
            window.paint_inset_shadows(
                bounds,
                corners,
                &[BoxShadow::new(px(0.), px(1.), rgba(0xffffff40).into()).inset()],
            );
        },
    )
    .absolute()
    .inset_0();

    div()
        .relative()
        .rounded(px(radius))
        .border_1()
        .border_color(theme::edge())
        .shadow(vec![
            BoxShadow::new(px(0.), px(16.), rgba(0x00080d66).into()).blur_radius(px(40.)),
        ])
        .child(pane)
}
