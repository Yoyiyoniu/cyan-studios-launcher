//! Botones del lanzador.

use std::rc::Rc;

use gpui::{
    App, BoxShadow, ClickEvent, FontWeight, IntoElement, RenderOnce, SharedString, Window, div,
    prelude::*, px, rgba,
};

use crate::components::icon::icon;
use crate::theme;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// Botón grande de "Jugar": lo único brillante de la pantalla.
    Primary,
    /// Acción principal de modales.
    Accent,
    /// Acción secundaria sobre cristal.
    Secondary,
    /// Acción terciaria, sin superficie.
    Ghost,
    /// Opción de un grupo excluyente; reparte el ancho del grupo.
    Choice,
}

#[derive(IntoElement)]
pub struct Button {
    label: SharedString,
    icon: Option<&'static str>,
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
            icon: None,
            kind,
            enabled: true,
            busy: false,
            selected: false,
            on_click: None,
        }
    }

    /// Icono de Lucide delante del texto.
    pub fn icon(mut self, name: &'static str) -> Self {
        self.icon = Some(name);
        self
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
        let kind = self.kind;
        // Mientras trabaja, el botón grande se apaga y cede el protagonismo al progreso.
        let bright = matches!(kind, ButtonKind::Primary | ButtonKind::Accent) && !self.busy;
        let color = match kind {
            _ if bright => theme::on_accent(),
            ButtonKind::Choice if self.selected => theme::accent_hover(),
            ButtonKind::Ghost => theme::text_muted(),
            _ => theme::text(),
        };

        let mut root = div()
            .id(gpui::ElementId::Name(self.label.clone()))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap_2()
            .h(px(44.))
            .px_4()
            .rounded(px(12.))
            .border_1()
            .border_color(gpui::transparent_black())
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(15.))
            .text_color(color);

        root = match kind {
            ButtonKind::Primary => root
                .h(px(64.))
                .w(px(216.))
                .gap_3()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(20.)),
            ButtonKind::Choice => root.flex_1().rounded(px(8.)).h(px(40.)),
            ButtonKind::Accent | ButtonKind::Secondary | ButtonKind::Ghost => root,
        };
        root = if bright {
            root.bg(theme::accent()).shadow(vec![
                BoxShadow::new(px(0.), px(1.), rgba(0xffffff99).into()).inset(),
            ])
        } else {
            match kind {
                ButtonKind::Choice if self.selected => {
                    root.bg(theme::accent_soft()).border_color(theme::accent())
                }
                ButtonKind::Ghost | ButtonKind::Choice => root,
                _ => root.bg(theme::control()).border_color(theme::edge()),
            }
        };

        if self.enabled {
            root = root
                .hover(move |style| {
                    style.bg(if bright {
                        theme::accent_hover()
                    } else {
                        theme::control_hover()
                    })
                })
                .active(|style| style.opacity(0.85))
                .cursor_pointer()
                .tab_index(0)
                .focus_visible(|style| style.border_color(theme::text()));
            if let Some(handler) = self.on_click {
                root = root.on_click(move |event, window, cx| handler(event, window, cx));
            }
        } else {
            root = root
                .cursor_default()
                .opacity(if self.busy { 0.8 } else { 0.55 });
        }

        root.children(self.icon.map(|name| icon(name, color)))
            .child(self.label)
    }
}
