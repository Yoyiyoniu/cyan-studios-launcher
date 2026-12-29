//! Botones del lanzador.

use std::rc::Rc;

use gpui::{App, ClickEvent, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px};

use crate::components::icon::icon;
use crate::components::ore::Look;
use crate::theme;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// Botón grande de "Jugar".
    Primary,
    /// Acción principal de modales.
    Accent,
    /// Acción secundaria.
    Secondary,
    /// Acción que descarta algo.
    Danger,
    /// Opción de un grupo excluyente; reparte el ancho del grupo.
    Choice,
    /// Sección de una lista lateral.
    Page,
}

/// Aspecto en reposo, con el ratón encima y pulsado.
struct Looks {
    rest: Look,
    hover: Look,
    pressed: Look,
}

const DEFAULT: Looks = Looks {
    rest: Look::raised(0x39393b, 0x47484a, 0x2a2b2c),
    hover: Look::raised(0x47484a, 0x565758, 0x2a2b2c),
    pressed: Look::flat(0x2a2b2c, 0x39393b),
};
const ACCENT: Looks = Looks {
    rest: Look::raised(0x491ac0, 0x5c2dd5, 0x190155),
    hover: Look::raised(0x5c2dd5, 0x7245e6, 0x190155),
    pressed: Look::flat(0x2c068d, 0x491ac0),
};
const DANGER: Looks = Looks {
    rest: Look::raised(0xb62323, 0xc93636, 0x520202),
    hover: Look::raised(0xc93636, 0xd94b4b, 0x520202),
    pressed: Look::flat(0x870b0b, 0xb62323),
};
const SELECTED: Look = Look::flat(0x2c068d, 0x491ac0);
const ITEM: Looks = Looks {
    rest: Look::flat(0x39393b, 0x47484a),
    hover: Look::flat(0x47484a, 0x565758),
    pressed: SELECTED,
};
const DISABLED: Look = Look::raised(0x47484a, 0x47484a, 0x2a2b2c);

#[derive(IntoElement)]
pub struct Button {
    label: SharedString,
    icon: Option<&'static str>,
    kind: ButtonKind,
    enabled: bool,
    selected: bool,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn new(label: impl Into<SharedString>, kind: ButtonKind) -> Self {
        Self {
            label: label.into(),
            icon: None,
            kind,
            enabled: true,
            selected: false,
            on_click: None,
        }
    }

    /// Icono delante del texto.
    pub fn icon(mut self, name: &'static str) -> Self {
        self.icon = Some(name);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Marca la opción elegida de un grupo.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let kind = self.kind;
        let item = matches!(kind, ButtonKind::Choice | ButtonKind::Page);
        let looks = match kind {
            ButtonKind::Primary | ButtonKind::Accent => ACCENT,
            ButtonKind::Secondary => DEFAULT,
            ButtonKind::Danger => DANGER,
            ButtonKind::Choice | ButtonKind::Page => ITEM,
        };
        let (height, text_size) = match kind {
            ButtonKind::Primary => (px(56.), theme::TEXT_BODY),
            _ => (px(36.), theme::TEXT_SMALL),
        };
        let (rest, hover) = if self.selected {
            (SELECTED, SELECTED)
        } else if self.enabled {
            (looks.rest, looks.hover)
        } else {
            (DISABLED, DISABLED)
        };

        let mut root = rest
            .apply(div().id(gpui::ElementId::Name(self.label.clone())))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap_2()
            .h(height)
            .px_3()
            .border_2()
            .border_color(theme::outline())
            // El canto inferior no cuenta para centrar el texto.
            .when(!item, Styled::pb_1)
            .text_size(text_size)
            .text_color(if self.enabled {
                theme::text()
            } else {
                theme::text_disabled()
            });
        root = match kind {
            ButtonKind::Primary => root.min_w(px(232.)),
            ButtonKind::Choice => root.flex_1(),
            ButtonKind::Page => root.w_full().justify_start(),
            ButtonKind::Accent | ButtonKind::Secondary | ButtonKind::Danger => root,
        };

        if self.enabled {
            root = root
                .hover(move |style| hover.apply(style))
                .active(move |style| {
                    let style = looks.pressed.apply(style);
                    if item {
                        style
                    } else {
                        // Al pulsarlo pierde el canto y baja esos 4px.
                        style.h(height - px(4.)).mt(px(4.)).pb_0()
                    }
                })
                .cursor_pointer()
                .tab_index(0)
                .focus_visible(|style| style.border_color(theme::text()));
            if let Some(handler) = self.on_click {
                root = root.on_click(move |event, window, cx| handler(event, window, cx));
            }
        } else {
            root = root.cursor_default();
        }

        let faded = !self.enabled;
        root.children(
            self.icon
                .map(|name| icon(name).when(faded, |icon| icon.opacity(0.4))),
        )
        .child(self.label)
    }
}
