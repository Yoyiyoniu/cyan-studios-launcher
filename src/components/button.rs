//! Botones con la paleta de Cyan Studios.

use std::rc::Rc;

use gpui::{
    App, ClickEvent, FontWeight, IntoElement, RenderOnce, SharedString, Window, div, prelude::*,
    px, rgba,
};

use crate::components::pulsing_dot;
use crate::theme;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// Botón grande de "Jugar" (`#1e1e1e`, píldora completa de 68px de alto).
    Primary,
    /// Acción principal de modales (cian sólido).
    Accent,
    /// Acción secundaria (cristal).
    Secondary,
    /// Enlace o acción terciaria.
    Ghost,
    /// Opción de un grupo excluyente.
    Choice,
}

#[derive(IntoElement)]
pub struct Button {
    label: SharedString,
    kind: ButtonKind,
    enabled: bool,
    busy: bool,
    selected: bool,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn new(label: impl Into<SharedString>, kind: ButtonKind) -> Self {
        Self {
            label: label.into(),
            kind,
            enabled: true,
            busy: false,
            selected: false,
            on_click: None,
        }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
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
        let enabled = self.enabled;
        let kind = self.kind;
        let busy = self.busy;
        let label = self.label;

        let mut root = div()
            .id(gpui::ElementId::Name(label.clone()))
            .flex()
            .items_center()
            .justify_center()
            .gap_2()
            .border_1()
            .border_color(gpui::transparent_black());

        root = match kind {
            ButtonKind::Primary => root
                .h(px(68.))
                .min_w(px(320.))
                .px_10()
                .rounded_full()
                .bg(theme::button())
                .border_color(rgba(0x5fe6f255))
                .shadow_xl()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(24.))
                .line_height(px(30.))
                .text_color(theme::text()),
            ButtonKind::Accent => root
                .h(px(46.))
                .px_6()
                .rounded_full()
                .bg(theme::cyan())
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(16.))
                .text_color(gpui::rgb(0x05222a)),
            ButtonKind::Secondary => root
                .h(px(46.))
                .px_6()
                .rounded_full()
                .bg(theme::chip())
                .border_color(theme::border())
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(15.))
                .text_color(theme::text()),
            ButtonKind::Ghost => root
                .h(px(40.))
                .px_4()
                .rounded_full()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(14.))
                .text_color(theme::cyan()),
            ButtonKind::Choice => root
                .h(px(40.))
                .px_5()
                .rounded_full()
                .bg(if self.selected {
                    theme::chip_active()
                } else {
                    theme::chip()
                })
                .when(self.selected, |root| root.border_color(theme::cyan()))
                .text_size(px(15.))
                .text_color(theme::text()),
        };

        if enabled {
            root = match kind {
                ButtonKind::Primary => root
                    .hover(|style| style.bg(theme::button_hover()).border_color(theme::cyan()))
                    .active(|style| style.opacity(0.88)),
                ButtonKind::Accent => root
                    .hover(|style| style.bg(theme::cyan_light()))
                    .active(|style| style.opacity(0.85)),
                ButtonKind::Secondary | ButtonKind::Choice => root
                    .hover(|style| style.bg(theme::chip_active()).border_color(theme::cyan()))
                    .active(|style| style.opacity(0.85)),
                ButtonKind::Ghost => root
                    .hover(|style| style.bg(rgba(0x5fe6f21f)))
                    .active(|style| style.opacity(0.8)),
            };
            root = root
                .cursor_pointer()
                .tab_index(0)
                .focus_visible(|style| style.border_color(theme::text()));
            if let Some(handler) = self.on_click {
                root = root.on_click(move |event, window, cx| handler(event, window, cx));
            }
        } else {
            root = root.opacity(0.55).cursor_default();
        }

        if busy {
            root = root
                .child(pulsing_dot("button-busy", theme::cyan_light()))
                .child(label);
        } else {
            root = root.child(label);
        }

        root
    }
}
