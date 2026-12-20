//! Noir design system UI primitives for GPUI — 1:1 visual parity with @noirlang/components.

use gpui::{div, prelude::*, px, AnyElement, FontWeight, Hsla, SharedString};

use crate::ui::assets::{icon, FONT_DISPLAY, FONT_MONO};
use crate::ui::theme::Theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonTone {
    Primary,
    Secondary,
    Quiet,
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonSize {
    Sm,
    Md,
    Lg,
}

pub fn button_base(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    tone: ButtonTone,
    theme: Theme,
) -> gpui::Stateful<gpui::Div> {
    button_sized(id, label, None, tone, ButtonSize::Sm, theme)
}

pub fn button_with_icon(
    id: impl Into<SharedString>,
    icon_name: &str,
    label: impl Into<SharedString>,
    tone: ButtonTone,
    size: ButtonSize,
    theme: Theme,
) -> gpui::Stateful<gpui::Div> {
    button_sized(id, label, Some(icon_name), tone, size, theme)
}

pub fn button_sized(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    icon_name: Option<&str>,
    tone: ButtonTone,
    size: ButtonSize,
    theme: Theme,
) -> gpui::Stateful<gpui::Div> {
    let (bg, fg, border, hover_bg, hover_fg) = match tone {
        ButtonTone::Primary => (
            theme.accent,
            theme.on_accent,
            theme.accent,
            theme.bright,
            theme.on_accent,
        ),
        ButtonTone::Secondary => (
            theme.sunk,
            theme.bright,
            theme.line,
            theme.raised,
            theme.bright,
        ),
        ButtonTone::Quiet => (
            gpui::transparent_black(),
            theme.dim,
            gpui::transparent_black(),
            theme.raised,
            theme.bright,
        ),
        ButtonTone::Danger => (theme.sunk, theme.red, theme.line, theme.red_soft, theme.red),
    };

    let (height, pad_x, radius, font_px, icon_px) = match size {
        ButtonSize::Sm => (32.0, 11.0, 8.0, 12.5, 14.0),
        ButtonSize::Md => (36.0, 14.0, 10.0, 13.5, 15.0),
        ButtonSize::Lg => (46.0, 20.0, 14.0, 14.5, 17.0),
    };

    let mut el = div()
        .id(id.into())
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(7.0))
        .h(px(height))
        .px(px(pad_x))
        .rounded(px(radius))
        .bg(bg)
        .text_color(fg)
        .border_1()
        .border_color(border)
        .text_size(px(font_px))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .flex_shrink_0()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg));

    if let Some(iname) = icon_name {
        el = el.child(icon(iname, icon_px, fg));
    }

    el.child(label.into())
}

pub fn icon_button(
    id: impl Into<SharedString>,
    icon_name: &str,
    tone: ButtonTone,
    theme: Theme,
) -> gpui::Stateful<gpui::Div> {
    let (bg, fg, border, hover_bg) = match tone {
        ButtonTone::Primary => (theme.accent, theme.on_accent, theme.accent, theme.bright),
        ButtonTone::Secondary => (theme.sunk, theme.bright, theme.line, theme.raised),
        ButtonTone::Quiet => (
            gpui::transparent_black(),
            theme.dim,
            gpui::transparent_black(),
            theme.raised,
        ),
        ButtonTone::Danger => (
            gpui::transparent_black(),
            theme.red,
            gpui::transparent_black(),
            theme.red_soft,
        ),
    };

    div()
        .id(id.into())
        .flex()
        .items_center()
        .justify_center()
        .w(px(30.0))
        .h(px(30.0))
        .rounded(px(8.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex_shrink_0()
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .child(icon(icon_name, 15.0, fg))
}

pub fn pill(label: impl Into<SharedString>, color: Hsla, bg: Hsla) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.0))
        .px(px(8.0))
        .py(px(2.0))
        .rounded(px(999.0))
        .bg(bg)
        .text_color(color)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .flex_shrink_0()
        .child(label.into())
        .into_any_element()
}

pub fn pill_with_icon(
    icon_name: &str,
    label: impl Into<SharedString>,
    color: Hsla,
    bg: Hsla,
) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.0))
        .px(px(8.0))
        .py(px(2.0))
        .rounded(px(999.0))
        .bg(bg)
        .text_color(color)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .flex_shrink_0()
        .child(icon(icon_name, 11.0, color))
        .child(label.into())
        .into_any_element()
}

pub fn kbd_badge(label: impl Into<SharedString>, theme: Theme) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_center()
        .min_w(px(20.0))
        .h(px(20.0))
        .px(px(5.0))
        .rounded(px(6.0))
        .bg(theme.sunk)
        .border_1()
        .border_b_2()
        .border_color(theme.muted)
        .font_family(FONT_MONO)
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.bright)
        .child(label.into())
        .into_any_element()
}

pub fn section_label(text: impl Into<SharedString>, theme: Theme) -> AnyElement {
    div()
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.dim)
        .child(text.into())
        .into_any_element()
}

pub fn empty_state(
    title: impl Into<SharedString>,
    body: impl Into<SharedString>,
    theme: Theme,
) -> AnyElement {
    empty_state_with_icon("git-branch", title, body, theme)
}

pub fn empty_state_with_icon(
    icon_name: &str,
    title: impl Into<SharedString>,
    body: impl Into<SharedString>,
    theme: Theme,
) -> AnyElement {
    let body_str: SharedString = body.into();
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .px(px(24.0))
        .py(px(32.0))
        .rounded(px(16.0))
        .border_1()
        .border_color(theme.line)
        .bg(theme.surface)
        .child(div().mb(px(4.0)).child(icon(icon_name, 22.0, theme.dim)))
        .child(
            div()
                .font_family(FONT_DISPLAY)
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.bright)
                .child(title.into()),
        )
        .when(!body_str.is_empty(), |el| {
            el.child(
                div()
                    .text_size(px(13.0))
                    .text_color(theme.dim)
                    .max_w(px(340.0))
                    .child(body_str),
            )
        })
        .into_any_element()
}
