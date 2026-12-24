//! Presentation-only building blocks shared by the Studio, Flow and Media
//! workspaces. Interactive logic lives in the parent view through callbacks.

use crate::theme::{c, radius, space, text_size, Theme};
use gpui::{div, prelude::*, px, App, ClickEvent, Div, FontWeight, SharedString, Stateful, Window};

pub const TITLEBAR_H: f32 = 44.0;
pub const STATUSBAR_H: f32 = 26.0;
pub const LEFT_W: f32 = 248.0;
pub const RIGHT_W: f32 = 300.0;
pub const FLOW_CATALOG_W: f32 = 236.0;
pub const SLIDER_LABEL_W: f32 = 96.0;
pub const SLIDER_VALUE_W: f32 = 42.0;
pub const SLIDER_PAD: f32 = 12.0;
pub const SLIDER_GAP: f32 = 8.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BtnKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

pub fn txt(text: impl Into<SharedString>, color: u32, size: f32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(size * 1.35))
        .text_color(c(color))
        .child(text.into())
}

pub fn bold(text: impl Into<SharedString>, color: u32, size: f32) -> Div {
    txt(text, color, size).font_weight(FontWeight::SEMIBOLD)
}

pub fn caps(theme: Theme, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(text_size::XS))
        .line_height(px(14.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(c(theme.text_faint))
        .child(text.into())
}

pub fn section_header(theme: Theme, title: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .w_full()
        .px(px(space::MD))
        .pt(px(space::MD))
        .pb(px(space::XS))
        .child(caps(theme, title))
}

pub fn divider(theme: Theme) -> Div {
    div().w_full().h(px(1.0)).bg(c(theme.border))
}

pub fn button(
    id: impl Into<SharedString>,
    theme: Theme,
    label: impl Into<SharedString>,
    kind: BtnKind,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let (bg, hover, fg, border): (Option<u32>, u32, u32, Option<u32>) = match kind {
        BtnKind::Primary => (
            Some(theme.accent),
            theme.accent_hover,
            theme.accent_text,
            None,
        ),
        BtnKind::Secondary => (
            Some(theme.raised_bg),
            theme.hover_bg,
            theme.text,
            Some(theme.border),
        ),
        BtnKind::Ghost => (None, theme.hover_bg, theme.text_muted, None),
        BtnKind::Danger => (Some(theme.danger), theme.danger, theme.accent_text, None),
    };
    let label: SharedString = label.into();
    let mut base = div()
        .id(id.into())
        .flex()
        .items_center()
        .justify_center()
        .gap(px(space::XS))
        .px(px(space::SM + 2.0))
        .h(px(26.0))
        .rounded(px(radius::MD))
        .text_size(px(text_size::MD))
        .font_weight(FontWeight::MEDIUM)
        .text_color(c(fg))
        .cursor_pointer()
        .child(label);
    if let Some(bg) = bg {
        base = base.bg(c(bg));
    }
    if let Some(b) = border {
        base = base.border_1().border_color(c(b));
    }
    base.hover(move |s| s.bg(c(hover))).on_click(on_click)
}

/// Compact ghost icon button for the titlebar and toolbars.
pub fn icon_button(
    id: impl Into<SharedString>,
    theme: Theme,
    glyph: &'static str,
    active: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let hover = theme.hover_bg;
    div()
        .id(id.into())
        .flex()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded(px(radius::MD))
        .text_size(px(text_size::LG))
        .text_color(c(if active {
            theme.accent
        } else {
            theme.text_muted
        }))
        .cursor_pointer()
        .when(active, |s| s.bg(c(theme.accent_soft)))
        .hover(move |s| s.bg(c(hover)))
        .child(glyph)
        .on_click(on_click)
}

pub fn tab_button(
    id: impl Into<SharedString>,
    theme: Theme,
    label: &'static str,
    selected: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let hover = theme.hover_bg;
    div()
        .id(id.into())
        .flex()
        .items_center()
        .justify_center()
        .h(px(26.0))
        .px(px(space::MD))
        .rounded(px(radius::MD))
        .text_size(px(text_size::SM))
        .font_weight(FontWeight::MEDIUM)
        .text_color(c(if selected {
            theme.accent_text
        } else {
            theme.text_muted
        }))
        .when(selected, |s| s.bg(c(theme.accent)))
        .when(!selected, |s| {
            s.hover(move |s| s.bg(c(hover)).text_color(c(theme.text)))
        })
        .cursor_pointer()
        .child(label)
        .on_click(on_click)
}

pub fn chip(theme: Theme, label: impl Into<SharedString>, tone: u32) -> Div {
    div()
        .flex()
        .items_center()
        .h(px(18.0))
        .px(px(6.0))
        .rounded(px(radius::SM))
        .bg(c(theme.accent_soft))
        .text_size(px(text_size::XS))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(c(tone))
        .child(label.into())
}

pub fn keycap(theme: Theme, label: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .h(px(18.0))
        .px(px(5.0))
        .rounded(px(3.0))
        .border_1()
        .border_color(c(theme.border))
        .bg(c(theme.input_bg))
        .text_size(px(text_size::XS))
        .text_color(c(theme.text_faint))
        .child(label.into())
}

pub fn field_display(
    id: impl Into<SharedString>,
    theme: Theme,
    value: &str,
    placeholder: &str,
    focused: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let shown = if value.is_empty() {
        placeholder.to_string()
    } else {
        value.to_string()
    };
    let color = if value.is_empty() {
        theme.text_faint
    } else {
        theme.text
    };
    div()
        .id(id.into())
        .flex()
        .items_center()
        .w_full()
        .h(px(28.0))
        .px(px(space::SM))
        .rounded(px(radius::MD))
        .bg(c(theme.input_bg))
        .border_1()
        .border_color(c(if focused { theme.accent } else { theme.border }))
        .text_size(px(text_size::MD))
        .text_color(c(color))
        .cursor_pointer()
        .overflow_hidden()
        .child(shown)
        .on_click(on_click)
}

pub fn checkbox(
    id: impl Into<SharedString>,
    theme: Theme,
    checked: bool,
    label: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let hover = theme.hover_bg;
    div()
        .id(id.into())
        .flex()
        .items_center()
        .gap(px(space::SM))
        .h(px(24.0))
        .px(px(space::XS))
        .rounded(px(radius::SM))
        .cursor_pointer()
        .hover(move |s| s.bg(c(hover)))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(15.0))
                .rounded(px(3.0))
                .border_1()
                .border_color(c(if checked {
                    theme.accent
                } else {
                    theme.border_strong
                }))
                .when(checked, |s| s.bg(c(theme.accent)))
                .text_size(px(text_size::XS))
                .text_color(c(theme.accent_text))
                .child(if checked { "✓" } else { "" }),
        )
        .child(txt(label, theme.text, text_size::MD))
        .on_click(on_click)
}

/// Horizontal slider track. The value is expressed as 0..1 fill.
pub fn slider_visual(theme: Theme, fill: f32, active: bool) -> Div {
    let fraction = fill.clamp(0.0, 1.0);
    let fill_w = (SLIDER_TRACK_W * fraction).max(2.0);
    div()
        .relative()
        .w(px(SLIDER_TRACK_W))
        .h(px(18.0))
        .flex()
        .items_center()
        .child(
            div()
                .w(px(SLIDER_TRACK_W))
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(c(theme.input_bg))
                .border_1()
                .border_color(c(theme.border))
                .child(
                    div()
                        .w(px(fill_w.min(SLIDER_TRACK_W)))
                        .h(px(2.0))
                        .rounded(px(1.0))
                        .bg(c(if active {
                            theme.accent_hover
                        } else {
                            theme.accent
                        })),
                ),
        )
        .child(
            div()
                .absolute()
                .left(px((SLIDER_TRACK_W - 10.0) * fraction))
                .top(px(4.0))
                .size(px(10.0))
                .rounded(px(5.0))
                .bg(c(if active {
                    theme.accent_hover
                } else {
                    theme.text
                }))
                .border_1()
                .border_color(c(theme.panel_bg)),
        )
}

pub const SLIDER_TRACK_W: f32 =
    RIGHT_W - 2.0 * SLIDER_PAD - SLIDER_LABEL_W - SLIDER_VALUE_W - 2.0 * SLIDER_GAP;

pub fn slider_track_x(viewport_width: f32) -> f32 {
    viewport_width - RIGHT_W + SLIDER_PAD + SLIDER_LABEL_W + SLIDER_GAP
}

pub fn empty_state(theme: Theme, title: &'static str, hint: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(space::SM))
        .p(px(space::XL))
        .child(bold(title, theme.text_muted, text_size::LG))
        .child(txt(hint, theme.text_faint, text_size::SM).text_center())
}
