//! GPUI view layer.
//!
//! `app.rs` owns the state; this module draws it. Every screen is a plain
//! function taking `&mut AppRoot`, `&mut Window` and `&mut Context<AppRoot>`,
//! which keeps the borrow graph simple and the state machine in one place.

pub mod appmode;
pub mod markdown;
pub mod modals;
pub mod pages;
pub mod setup;
pub mod shell;

pub use shell::{apply_component_theme, backdrop, dialog_surface, img};

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::{AppRoot, BootStage};
use crate::core::types::{Theme, ToastKind};

// ---------------------------------------------------------------------------
// Layout constants
// ---------------------------------------------------------------------------

pub const TITLEBAR_H: f32 = 40.0;
pub const SIDEBAR_W: f32 = 236.0;
pub const SIDEBAR_W_COLLAPSED: f32 = 58.0;
pub const STATUS_H: f32 = 26.0;

// ---------------------------------------------------------------------------
// Palette
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: u32,
    pub sidebar: u32,
    pub panel: u32,
    pub card: u32,
    pub card_hover: u32,
    pub border: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub accent_fg: u32,
    pub accent_soft: u32,
    pub success: u32,
    pub warning: u32,
    pub error: u32,
    pub info: u32,
    pub terminal: u32,
}

pub fn palette(theme: Theme) -> Palette {
    match theme {
        Theme::Dark => Palette {
            bg: 0x0B0E14,
            sidebar: 0x0E1219,
            panel: 0x11151D,
            card: 0x161B25,
            card_hover: 0x1B2130,
            border: 0x232936,
            text: 0xE7EAF0,
            muted: 0x8B94A7,
            accent: 0x4F8DFD,
            accent_fg: 0xFFFFFF,
            accent_soft: 0x1B2740,
            success: 0x36C46F,
            warning: 0xE7B416,
            error: 0xEF5E5E,
            info: 0x59A6F5,
            terminal: 0x080A0F,
        },
        Theme::Light => Palette {
            bg: 0xF3F4F7,
            sidebar: 0xFFFFFF,
            panel: 0xFFFFFF,
            card: 0xFFFFFF,
            card_hover: 0xF2F4F8,
            border: 0xDFE3EA,
            text: 0x1B1F27,
            muted: 0x6B7280,
            accent: 0x2563EB,
            accent_fg: 0xFFFFFF,
            accent_soft: 0xDEE8FF,
            success: 0x17914E,
            warning: 0xB7791F,
            error: 0xCE3B3B,
            info: 0x2470D0,
            terminal: 0x101318,
        },
    }
}

/// Translucent overlay so dialogs sit above the shell on both themes.
pub fn scrim(p: &Palette) -> gpui::Hsla {
    match p.terminal {
        0x080A0F => hsla(0.0, 0.0, 0.0, 0.62),
        _ => hsla(0.0, 0.0, 0.05, 0.32),
    }
}

// ---------------------------------------------------------------------------
// Text primitives
// ---------------------------------------------------------------------------

pub fn txt(text: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(size * 1.45))
        .text_color(rgb(color))
        .child(text.into())
}

pub fn title(text: impl Into<SharedString>, color: u32) -> Div {
    div()
        .text_size(px(20.0))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(color))
        .child(text.into())
}

pub fn heading(text: impl Into<SharedString>, color: u32) -> Div {
    div()
        .text_size(px(15.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(color))
        .child(text.into())
}

pub fn body(text: impl Into<SharedString>, color: u32) -> Div {
    txt(text, 13.0, color)
}

pub fn hint(text: impl Into<SharedString>, color: u32) -> Div {
    txt(text, 12.0, color)
}

pub fn section_title(text: impl Into<SharedString>, color: u32) -> Div {
    div()
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(color))
        .child(text.into())
}

// ---------------------------------------------------------------------------
// Containers
// ---------------------------------------------------------------------------

pub fn card(theme: Theme) -> Div {
    let p = palette(theme);
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded_lg()
        .bg(rgb(p.card))
        .border_1()
        .border_color(rgb(p.border))
}

pub fn rule(theme: Theme) -> Div {
    let p = palette(theme);
    div().h(px(1.0)).w_full().bg(rgb(p.border))
}

/// Colour pill used for frameworks, statuses and tags.
pub fn chip(label: impl Into<SharedString>, fg: u32, bg: u32) -> Div {
    div()
        .px_2()
        .py(px(2.0))
        .rounded_full()
        .bg(rgba((bg << 8) | 0x33))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(fg))
        .child(label.into())
}

pub fn dot(color: u32) -> Div {
    div().w(px(8.0)).h(px(8.0)).rounded_full().bg(rgb(color))
}

/// Empty-state block: icon + message.
pub fn empty_state(icon: IconName, text: impl Into<SharedString>, theme: Theme) -> Div {
    let p = palette(theme);
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .p_8()
        .text_color(rgb(p.muted))
        .child(Icon::new(icon).with_size(px(28.0)).text_color(rgb(p.muted)))
        .child(hint(text, p.muted))
}

/// Small stat tile used across Home / Dashboard.
pub fn stat_tile(
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    icon: IconName,
    tone: u32,
    theme: Theme,
) -> Div {
    let p = palette(theme);
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .p_3()
        .flex_1()
        .rounded_lg()
        .bg(rgb(p.card))
        .border_1()
        .border_color(rgb(p.border))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .w(px(34.0))
                .h(px(34.0))
                .rounded_md()
                .bg(rgba((tone << 8) | 0x22))
                .child(Icon::new(icon).with_size(px(17.0)).text_color(rgb(tone))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .child(body(value, p.text).font_weight(FontWeight::SEMIBOLD))
                .child(hint(label, p.muted)),
        )
}

/// Monospace code / log block.
pub fn code_block(text: impl Into<SharedString>, theme: Theme) -> Div {
    let p = palette(theme);
    div()
        .p_3()
        .rounded_md()
        .bg(rgb(p.terminal))
        .font_family("monospace")
        .text_size(px(11.5))
        .line_height(px(17.0))
        .text_color(rgb(0xD6DEEA))
        .child(text.into())
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

/// Button variant controlling the generated colours.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Btn {
    Primary,
    Ghost,
    Danger,
    Subtle,
}

/// Clickable button.
pub fn button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    icon: Option<IconName>,
    kind: Btn,
    disabled: bool,
    theme: Theme,
    cx: &mut Context<AppRoot>,
    action: impl Fn(&mut AppRoot, &mut Window, &mut Context<AppRoot>) + 'static,
) -> Stateful<Div> {
    let p = palette(theme);
    let (fg, bg, border) = match kind {
        Btn::Primary => (p.accent_fg, p.accent, p.accent),
        Btn::Ghost => (p.text, p.card, p.border),
        Btn::Danger => (0xFFFFFF, p.error, p.error),
        Btn::Subtle => (p.muted, p.card, p.border),
    };
    let hover_bg = match kind {
        Btn::Primary => p.accent,
        _ => p.card_hover,
    };

    let mut el = div()
        .id(ElementId::Name(id.into()))
        .flex()
        .flex_row()
        .items_center()
        .flex_shrink_0()
        .gap_2()
        .px_3()
        .py(px(6.0))
        .rounded_md()
        .bg(rgb(bg))
        .border_1()
        .border_color(rgb(border))
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(fg))
        .opacity(if disabled { 0.45 } else { 1.0 });

    if !disabled {
        el = el
            .cursor_pointer()
            .hover(move |s| s.bg(rgb(hover_bg)))
            .on_click(cx.listener(move |app, _ev: &ClickEvent, window, cx| action(app, window, cx)));
    }

    if let Some(icon) = icon {
        el = el.child(Icon::new(icon).with_size(px(14.0)).text_color(rgb(fg)));
    }
    el.child(label.into())
}

/// Square icon-only button.
pub fn icon_button(
    id: impl Into<SharedString>,
    icon: IconName,
    size: f32,
    color: u32,
    hover_bg: u32,
    cx: &mut Context<AppRoot>,
    action: impl Fn(&mut AppRoot, &mut Window, &mut Context<AppRoot>) + 'static,
) -> Stateful<Div> {
    div()
        .id(ElementId::Name(id.into()))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .w(px(size))
        .h(px(size))
        .rounded_md()
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(hover_bg)))
        .on_click(cx.listener(move |app, _ev: &ClickEvent, window, cx| action(app, window, cx)))
        .child(Icon::new(icon).with_size(px(size * 0.5)).text_color(rgb(color)))
}

// ---------------------------------------------------------------------------
// Form controls
// ---------------------------------------------------------------------------

/// A labelled row containing a gpui-component input.
pub fn field(label: impl Into<SharedString>, control: impl IntoElement, theme: Theme) -> Div {
    let p = palette(theme);
    div()
        .flex()
        .flex_col()
        .gap_1()
        .w_full()
        .child(hint(label, p.muted))
        .child(control)
}

/// Segmented single-choice control.
pub fn segmented(
    id: &'static str,
    options: Vec<(String, bool)>,
    theme: Theme,
    cx: &mut Context<AppRoot>,
    action: impl Fn(&mut AppRoot, &str, &mut Window, &mut Context<AppRoot>) + 'static,
) -> Stateful<Div> {
    let p = palette(theme);
    let action = std::rc::Rc::new(action);
    let mut row = div()
        .id(ElementId::Name(SharedString::from(format!("seg-{}", id))))
        .flex()
        .flex_row()
        .gap_1()
        .p(px(2.0))
        .rounded_md()
        .bg(rgb(p.bg))
        .border_1()
        .border_color(rgb(p.border));

    for (value, selected) in options {
        let a = action.clone();
        let v = value.clone();
        row = row.child(
            div()
                .id(ElementId::Name(SharedString::from(format!("seg-{}-{}", id, value))))
                .flex()
                .items_center()
                .justify_center()
                .px_3()
                .py(px(4.0))
                .rounded_sm()
                .cursor_pointer()
                .bg(if selected {
                    rgb(p.accent)
                } else {
                    rgba(0x00000000)
                })
                .text_color(rgb(if selected { p.accent_fg } else { p.muted }))
                .text_size(px(12.0))
                .font_weight(if selected {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::NORMAL
                })
                .child(value)
                .on_click(cx.listener(move |app, _ev: &ClickEvent, window, cx| {
                    a(app, &v, window, cx)
                })),
        );
    }
    row
}

/// Checkbox row.
pub fn checkbox(
    id: &'static str,
    label: impl Into<SharedString>,
    checked: bool,
    theme: Theme,
    cx: &mut Context<AppRoot>,
    action: impl Fn(&mut AppRoot, &mut Window, &mut Context<AppRoot>) + 'static,
) -> Stateful<Div> {
    let p = palette(theme);
    div()
        .id(ElementId::Name(SharedString::from(format!(
            "cb-{}-{}",
            id, checked
        ))))
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .cursor_pointer()
        .on_click(cx.listener(move |app, _ev: &ClickEvent, window, cx| action(app, window, cx)))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .w(px(16.0))
                .h(px(16.0))
                .rounded_sm()
                .border_1()
                .border_color(rgb(if checked { p.accent } else { p.border }))
                .bg(if checked { rgb(p.accent) } else { rgba(0x00000000) })
                .child(if checked {
                    Icon::new(IconName::Check)
                        .with_size(px(11.0))
                        .text_color(rgb(p.accent_fg))
                        .into_any_element()
                } else {
                    div().into_any_element()
                }),
        )
        .child(body(label, p.text))
}

// ---------------------------------------------------------------------------
// Route metadata
// ---------------------------------------------------------------------------

pub fn toast_color(kind: ToastKind, p: &Palette) -> (IconName, u32) {
    match kind {
        ToastKind::Info => (IconName::Info, p.info),
        ToastKind::Success => (IconName::CircleCheck, p.success),
        ToastKind::Error => (IconName::TriangleAlert, p.error),
        ToastKind::Warning => (IconName::TriangleAlert, p.warning),
    }
}

/// Status colour for a doctor-check / build status string.
pub fn status_color(status: &str, p: &Palette) -> u32 {
    match status.to_ascii_lowercase().as_str() {
        "ok" | "pass" | "passed" | "success" | "ready" | "finished" | "installed" => p.success,
        "warn" | "warning" | "missing" | "outdated" => p.warning,
        "error" | "fail" | "failed" | "not found" => p.error,
        _ => p.muted,
    }
}

// ---------------------------------------------------------------------------
// Root render
// ---------------------------------------------------------------------------

impl Render for AppRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.boot_stage {
            BootStage::Splash => shell::splash(self, window, cx).into_any_element(),
            BootStage::Ready => shell::app_shell(self, window, cx).into_any_element(),
        }
    }
}
