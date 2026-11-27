//! Modal overlays — ports `src/components/**Modal.tsx` from the Tauri app.
//!
//! Every dialog is rendered as an absolutely-positioned layer inside the
//! shell's root element, so they all share the same dimmed [`backdrop`] and
//! [`dialog_surface`] chrome.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::AppRoot;
use crate::core::brand;
use crate::core::types::{BuildConfig, BundlerPending, RunConfig, Theme};
use crate::core::{project, util};
use crate::ui::{
    backdrop, body, button, checkbox, chip, code_block, dialog_surface, dot, field, heading, hint,
    icon_button, img, palette, section_title, segmented, status_color, title, Btn,
};

// ---------------------------------------------------------------------------
// Shared building blocks
// ---------------------------------------------------------------------------

fn dialog_header(
    id_base: &'static str,
    heading_text: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    theme: Theme,
    cx: &mut Context<AppRoot>,
    on_close: impl Fn(&mut AppRoot, &mut Window, &mut Context<AppRoot>) + 'static,
) -> Div {
    let p = palette(theme);
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .px_4()
        .py_3()
        .flex_shrink_0()
        .border_b_1()
        .border_color(rgb(p.border))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .flex_1()
                .overflow_hidden()
                .child(heading(heading_text, p.text))
                .child(hint(subtitle, p.muted)),
        )
        .child(icon_button(
            format!("close-{}", id_base),
            IconName::X,
            28.0,
            p.muted,
            p.card_hover,
            cx,
            on_close,
        ))
}

fn footer_row(theme: Theme, left: Vec<AnyElement>, right: Vec<AnyElement>) -> Div {
    let p = palette(theme);
    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .px_4()
        .py_3()
        .flex_shrink_0()
        .border_t_1()
        .border_color(rgb(p.border))
        .bg(rgb(p.panel));
    let mut left_wrap = div().flex().flex_row().items_center().gap_2();
    for el in left {
        left_wrap = left_wrap.child(el);
    }
    let mut right_wrap = div().flex().flex_row().items_center().gap_2();
    for el in right {
        right_wrap = right_wrap.child(el);
    }
    row = row.child(left_wrap).child(right_wrap);
    row
}

fn stepper(theme: Theme, labels: Vec<(&'static str, bool)>) -> Div {
    let p = palette(theme);
    let mut row = div().flex().flex_row().items_center().gap_3().w_full();
    for (index, (label, done)) in labels.into_iter().enumerate() {
        if index > 0 {
            row = row.child(div().flex_1().h(px(1.0)).bg(rgb(p.border)));
        }
        row = row.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(dot(if done { p.accent } else { p.border }))
                .child(hint(label, if done { p.text } else { p.muted })),
        );
    }
    row
}

fn scroll_body(id: &'static str, theme: Theme) -> Stateful<Div> {
    let p = palette(theme);
    div()
        .id(ElementId::Name(SharedString::from(format!("mb-{}", id))))
        .flex()
        .flex_col()
        .gap_4()
        .flex_1()
        .overflow_y_scroll()
        .p_4()
        .bg(rgb(p.panel))
}

fn info_line(theme: Theme, label: &'static str, value: impl Into<SharedString>) -> Div {
    let p = palette(theme);
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .py(px(3.0))
        .child(hint(label, p.muted))
        .child(body(value, p.text))
}

fn info_tile(theme: Theme, label: &'static str, value: impl Into<SharedString>) -> Div {
    let p = palette(theme);
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .flex_1()
        .rounded_md()
        .bg(rgb(p.card))
        .border_1()
        .border_color(rgb(p.border))
        .child(section_title(label.to_uppercase(), p.muted))
        .child(body(value, p.text).font_weight(FontWeight::SEMIBOLD))
}

fn platform_status_line(theme: Theme, label: &'static str, available: bool, reason: &str) -> Div {
    let p = palette(theme);
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .py(px(2.0))
        .child(dot(if available { p.success } else { p.error }))
        .child(body(label, p.text))
        .child(hint(
            if available { "available" } else { reason },
            p.muted,
        ))
}

// ---------------------------------------------------------------------------
// Overlay router
// ---------------------------------------------------------------------------

pub fn overlays(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let mut layer = div();

    if app.discover_open {
        layer = layer.child(discover_modal(app, window, cx));
    }
    if app.project_details_path.is_some() {
        layer = layer.child(project_details_modal(app, window, cx));
    }
    if app.build_modal_open {
        layer = layer.child(build_modal(app, window, cx));
    }
    if app.run_modal_open {
        layer = layer.child(run_modal(app, window, cx));
    }
    if app.sync_modal_open {
        layer = layer.child(sync_modal(app, window, cx));
    }
    if app.about_modal_open {
        layer = layer.child(about_modal(app, window, cx));
    }
    if app.manual_install_open {
        layer = layer.child(manual_install_modal(app, window, cx));
    }
    if app.uninstall_target.is_some() {
        layer = layer.child(uninstall_confirm(app, window, cx));
    }
    if app.exit_modal_open {
        layer = layer.child(exit_modal(app, window, cx));
    }
    if app.clear_logs_confirm_open {
        layer = layer.child(clear_logs_confirm(app, window, cx));
    }
    if app.bundler_pending.is_some() {
        layer = layer.child(bundler_confirm(app, window, cx));
    }
    if app.reset_modal_open {
        layer = layer.child(reset_confirm(app, window, cx));
    }

    layer.into_any_element()
}

// ---------------------------------------------------------------------------
// Discover
// ---------------------------------------------------------------------------

fn discover_modal(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    let _ = window;

    let header = dialog_header(
        "discover",
        "Project discovery",
        "Scan results show folders that look like NativeScript projects.",
        theme,
        cx,
        |app, _window, cx| {
            app.discover_open = false;
            app.discover_results.clear();
            cx.notify();
        },
    );

    let mut content = scroll_body("discover", theme);
    if app.discover_loading {
        content = content.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(Icon::new(IconName::Loader).with_size(px(16.0)).text_color(rgb(p.accent)))
                .child(hint("Scanning…", p.muted)),
        );
    } else if app.discover_results.is_empty() {
        content = content.child(
            div()
                .p_4()
                .rounded_md()
                .bg(rgb(p.card))
                .border_1()
                .border_color(rgb(p.border))
                .child(body(
                    "No NativeScript projects found in the selected folder.",
                    p.muted,
                )),
        );
    } else {
        let results = app.discover_results.clone();
        for (index, analysis) in results.into_iter().enumerate() {
            let saved = app.projects.iter().any(|row| row.path == analysis.path);
            let framework = analysis.framework.clone().unwrap_or_else(|| "Unknown".into());
            let version = analysis
                .nativescript_version
                .clone()
                .unwrap_or_else(|| "-".into());

            let import_label = if saved { "Saved" } else { "Import" };
            let import_action = analysis.clone();

            content = content.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_4()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(p.card))
                    .border_1()
                    .border_color(rgb(p.border))
                    .child(
                        img(brand::flavor_icon_path(&framework))
                            .w(px(26.0))
                            .h(px(26.0)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .flex_1()
                            .overflow_hidden()
                            .child(
                                body(analysis.name.clone(), p.text)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate(),
                            )
                            .child(hint(util::shorten_path(&analysis.path, 2), p.muted).truncate()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_end()
                            .gap_1()
                            .child(hint(framework, p.muted))
                            .child(hint(format!("NS {}", version), p.muted)),
                    )
                    .child(button(
                        format!("discover-import-{}", index),
                        import_label,
                        Some(IconName::Download),
                        Btn::Primary,
                        saved,
                        theme,
                        cx,
                        move |app, _window, cx| {
                            app.import_discovered(import_action.clone(), cx);
                        },
                    )),
            );
        }
    }

    backdrop(theme, "discover-backdrop")
        .child(
            dialog_surface(theme, 720.0, 620.0)
                .child(header)
                .child(content)
                .child(footer_row(
                    theme,
                    vec![hint(
                        format!("{} result(s)", app.discover_results.len()),
                        p.muted,
                    )
                    .into_any_element()],
                    vec![button(
                        "discover-close",
                        "Close",
                        None,
                        Btn::Ghost,
                        false,
                        theme,
                        cx,
                        |app, _window, cx| {
                            app.discover_open = false;
                            app.discover_results.clear();
                            cx.notify();
                        },
                    )
                    .into_any_element()],
                )),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Project details
// ---------------------------------------------------------------------------

fn project_details_modal(
    app: &mut AppRoot,
    window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    let _ = window;

    let Some(row) = app
        .project_details_path
        .clone()
        .and_then(|path| app.projects.iter().find(|r| r.path == path).cloned())
    else {
        return div().into_any_element();
    };

    let framework = row.framework_label();
    let header = dialog_header(
        "details",
        row.name.clone(),
        "Project properties",
        theme,
        cx,
        |app, _window, cx| {
            app.project_details_path = None;
            cx.notify();
        },
    );

    let path_card = div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded_md()
        .bg(rgb(p.card))
        .border_1()
        .border_color(rgb(p.border))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(section_title("LOCATION", p.muted))
                .child(icon_button(
                    "details-reveal",
                    IconName::ExternalLink,
                    24.0,
                    p.muted,
                    p.card_hover,
                    cx,
                    {
                        let path = row.path.clone();
                        move |app, _window, _cx| app.reveal(path.clone())
                    },
                )),
        )
        .child(
            hint(row.path.clone(), p.muted)
                .font_family("monospace")
                .text_size(px(11.5)),
        );

    let platforms = row.platforms_vec();
    let mut platform_row = div().flex().flex_row().flex_wrap().gap_2();
    if platforms.is_empty() {
        platform_row = platform_row.child(hint("No platforms configured", p.muted));
    }
    for plat in platforms {
        let color = brand::flavor_color(&framework);
        platform_row = platform_row.child(chip(plat, color, color));
    }

    let body = scroll_body("details", theme)
        .child(path_card)
        .child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .child(info_tile(theme, "Flavor", framework.clone()))
                .child(info_tile(
                    theme,
                    "NS version",
                    row.nativescript_version.clone().unwrap_or_else(|| "N/A".into()),
                )),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .child(info_tile(theme, "Plugins", row.plugins_count.to_string()))
                .child(info_tile(theme, "Permissions", row.permissions_count.to_string())),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_3()
                .child(info_tile(
                    theme,
                    "Version",
                    format!(
                        "{} ({})",
                        row.version_name.clone().unwrap_or_else(|| "1.0.0".into()),
                        row.version_code.clone().unwrap_or_else(|| "1".into())
                    ),
                ))
                .child(info_tile(
                    theme,
                    "SDK (min / target)",
                    format!(
                        "{} / {}",
                        row.min_sdk.clone().unwrap_or_else(|| "N/A".into()),
                        row.target_sdk.clone().unwrap_or_else(|| "N/A".into())
                    ),
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .rounded_md()
                .bg(rgb(p.card))
                .border_1()
                .border_color(rgb(p.border))
                .child(section_title("TARGET PLATFORMS", p.muted))
                .child(platform_row),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .rounded_md()
                .bg(rgb(p.card))
                .border_1()
                .border_color(rgb(p.border))
                .child(info_line(
                    theme,
                    "Last opened",
                    row.last_opened
                        .map(|ms| util::format_timestamp(ms / 1000))
                        .unwrap_or_else(|| "Never".into()),
                ))
                .child(info_line(
                    theme,
                    "Created",
                    row.created_at
                        .map(util::format_timestamp)
                        .unwrap_or_else(|| "Unknown".into()),
                )),
        );

    backdrop(theme, "details-backdrop")
        .child(
            dialog_surface(theme, 680.0, 640.0)
                .child(header)
                .child(body)
                .child(footer_row(
                    theme,
                    vec![],
                    vec![button(
                        "details-close",
                        "Close",
                        None,
                        Btn::Ghost,
                        false,
                        theme,
                        cx,
                        |app, _window, cx| {
                            app.project_details_path = None;
                            cx.notify();
                        },
                    )
                    .into_any_element()],
                )),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Build wizard
// ---------------------------------------------------------------------------

fn build_flags(theme: Theme, config: &BuildConfig, cx: &mut Context<AppRoot>) -> Div {
    let mut grid = div().flex().flex_col().gap_2();
    let flags: [(&'static str, &'static str, bool); 9] = [
        ("build-uglify", "Uglify", config.uglify.unwrap_or(false)),
        ("build-aot", "AOT (Angular)", config.aot.unwrap_or(false)),
        ("build-snapshot", "Snapshot", config.snapshot.unwrap_or(false)),
        (
            "build-compile-snapshot",
            "Compile snapshot",
            config.compile_snapshot.unwrap_or(false),
        ),
        ("build-v8cache", "V8 cache", config.v8cache.unwrap_or(false)),
        ("build-report", "Bundle report", config.report.unwrap_or(false)),
        ("build-source-map", "Source map", config.source_map.unwrap_or(false)),
        (
            "build-hidden-source-map",
            "Hidden source map",
            config.hidden_source_map.unwrap_or(false),
        ),
        ("build-force", "Force rebuild", config.force.unwrap_or(false)),
    ];
    for (id, label, checked) in flags {
        grid = grid.child(
            checkbox(id, label, checked, theme, cx, move |app, _window, cx| {
                let slot = match id {
                    "build-uglify" => &mut app.build_config.uglify,
                    "build-aot" => &mut app.build_config.aot,
                    "build-snapshot" => &mut app.build_config.snapshot,
                    "build-compile-snapshot" => &mut app.build_config.compile_snapshot,
                    "build-v8cache" => &mut app.build_config.v8cache,
                    "build-report" => &mut app.build_config.report,
                    "build-source-map" => &mut app.build_config.source_map,
                    "build-hidden-source-map" => &mut app.build_config.hidden_source_map,
                    _ => &mut app.build_config.force,
                };
                let next = !slot.unwrap_or(false);
                *slot = Some(next);
                cx.notify();
            })
            .into_any_element(),
        );
    }
    grid
}

fn build_command_preview(config: &BuildConfig, flavor: Option<&str>) -> String {
    let mut parts: Vec<String> = vec!["ns".into(), "build".into(), config.platform.clone()];
    if config.mode == "release" {
        parts.push("--release".into());
    }
    if config.platform == "android" {
        if config.format == "aab" {
            parts.push("--aab".into());
        }
        if config.uglify.unwrap_or(false) {
            parts.push("--env.uglify".into());
        }
        if config.aot.unwrap_or(false)
            && flavor
                .map(|f| f.to_lowercase().contains("angular"))
                .unwrap_or(false)
        {
            parts.push("--env.aot".into());
        }
        if config.snapshot.unwrap_or(false) {
            parts.push("--env.snapshot".into());
        }
        if config.v8cache.unwrap_or(false) {
            parts.push("--env.v8cache".into());
        }
        if config.compile_snapshot.unwrap_or(false) {
            parts.push("--env.compileSnapshot".into());
        }
        if config.report.unwrap_or(false) {
            parts.push("--env.report".into());
        }
        if config.source_map.unwrap_or(false) {
            parts.push("--env.sourceMap".into());
        }
        if config.hidden_source_map.unwrap_or(false) {
            parts.push("--env.hiddenSourceMap".into());
        }
        if config.force.unwrap_or(false) {
            parts.push("--force".into());
        }
        if let Some(sdk) = config.compile_sdk.as_ref().filter(|s| !s.is_empty()) {
            parts.push("--compileSdk".into());
            parts.push(sdk.clone());
        }
        if let Some(copy) = config.copy_to.as_ref().filter(|s| !s.is_empty()) {
            parts.push("--copyTo".into());
            parts.push(format!("\"{}\"", copy));
        }
        if config.mode == "release" {
            if let Some(path) = config.key_store_path.as_ref().filter(|s| !s.is_empty()) {
                parts.push("--key-store-path".into());
                parts.push(format!("\"{}\"", path));
            }
            if let Some(pw) = config.key_store_password.as_ref().filter(|s| !s.is_empty()) {
                parts.push("--key-store-password".into());
                parts.push(pw.clone());
            }
            if let Some(alias) = config.key_store_alias.as_ref().filter(|s| !s.is_empty()) {
                parts.push("--key-store-alias".into());
                parts.push(alias.clone());
            }
            if let Some(pw) = config
                .key_store_alias_password
                .as_ref()
                .filter(|s| !s.is_empty())
            {
                parts.push("--key-store-alias-password".into());
                parts.push(pw.clone());
            }
        }
    } else if config.platform == "ios" && config.build_type == "simulator" {
        parts.push("--emulator".into());
    }
    if let Some(extra) = config.additional_options.as_ref().filter(|s| !s.is_empty()) {
        parts.push(extra.clone());
    }
    let command = parts.join(" ");
    if config.clean {
        format!("ns clean && {}", command)
    } else {
        command
    }
}

fn build_modal(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    let step = app.build_step;
    let is_android = app.build_config.platform == "android";
    let total = if is_android { 5 } else { 4 };

    // Restore previously saved signing information for the active project.
    if app.build_config.key_store_path.is_none() {
        let saved = app.actions_project().map(|row| {
            (
                row.ks_path.clone(),
                row.ks_password.clone(),
                row.ks_alias.clone(),
                row.ks_alias_password.clone(),
            )
        });
        if let Some((path, password, alias, alias_password)) = saved {
            app.build_config.key_store_path = path;
            app.build_config.key_store_password = password;
            app.build_config.key_store_alias = alias;
            app.build_config.key_store_alias_password = alias_password;
        }
    }

    let step_label = if is_android {
        step
    } else if step <= 2 {
        step
    } else {
        step - 1
    };

    let header = dialog_header(
        "build",
        "Build configuration",
        format!("Target: {} • Step {} of {}", app.build_config.platform, step_label, total),
        theme,
        cx,
        |app, _window, cx| {
            app.build_modal_open = false;
            app.build_step = 1;
            cx.notify();
        },
    );

    let step_labels: Vec<(&'static str, bool)> = if is_android {
        vec![
            ("Type", step >= 1),
            ("Config", step >= 2),
            ("Signing", step >= 3),
            ("Options", step >= 4),
            ("Review", step >= 5),
        ]
    } else {
        vec![
            ("Type", step >= 1),
            ("Config", step >= 2),
            ("Options", step >= 4),
            ("Review", step >= 5),
        ]
    };
    let stepper_row = div().px_4().pt_3().child(stepper(theme, step_labels));

    let mut content = scroll_body("build", theme);

    match step {
        1 => {
            let type_seg = segmented(
                "build-type",
                vec![
                    ("Local".to_string(), app.build_config.build_type != "cloud"),
                    ("Cloud".to_string(), app.build_config.build_type == "cloud"),
                ],
                theme,
                cx,
                |app, value, _window, cx| {
                    app.build_config.build_type = if value == "Cloud" {
                        "cloud".to_string()
                    } else {
                        "local".to_string()
                    };
                    cx.notify();
                },
            );
            let platform_seg = segmented(
                "build-platform",
                vec![
                    ("Android".to_string(), is_android),
                    ("iOS".to_string(), !is_android),
                ],
                theme,
                cx,
                |app, value, _window, cx| {
                    app.build_config.platform = value.to_lowercase();
                    if app.build_config.platform == "ios" {
                        app.build_config.format = "ipa".to_string();
                    } else if app.build_config.format == "ipa" {
                        app.build_config.format = "apk".to_string();
                    }
                    cx.notify();
                },
            );
            let mode_seg = segmented(
                "build-mode",
                vec![
                    ("Debug".to_string(), app.build_config.mode != "release"),
                    ("Release".to_string(), app.build_config.mode == "release"),
                ],
                theme,
                cx,
                |app, value, _window, cx| {
                    app.build_config.mode = value.to_lowercase();
                    cx.notify();
                },
            );
            content = content
                .child(field("Build type", type_seg, theme))
                .child(field("Target platform", platform_seg, theme))
                .child(field("Build mode", mode_seg, theme));
        }
        2 => {
            let format_seg = if is_android {
                segmented(
                    "build-format",
                    vec![
                        ("APK".to_string(), app.build_config.format != "aab"),
                        ("AAB".to_string(), app.build_config.format == "aab"),
                    ],
                    theme,
                    cx,
                    |app, value, _window, cx| {
                        app.build_config.format = value.to_lowercase();
                        cx.notify();
                    },
                )
            } else {
                segmented(
                    "build-format",
                    vec![("IPA".to_string(), true)],
                    theme,
                    cx,
                    |app, value, _window, cx| {
                        app.build_config.format = value.to_lowercase();
                        cx.notify();
                    },
                )
            };
            content = content.child(field("Output format", format_seg, theme));
            if is_android {
                content = content
                    .child(section_title("BUILD FLAGS", p.muted))
                    .child(build_flags(theme, &app.build_config, cx))
                    .child(field(
                        "Compile SDK (optional)",
                        app.text_input("build-compile-sdk", "e.g. 34", window, cx),
                        theme,
                    ))
                    .child(field(
                        "Copy artifact to (optional)",
                        app.text_input("build-copy-to", "output folder", window, cx),
                        theme,
                    ));
            }
        }
        3 => {
            let keystore_label = app
                .build_config
                .key_store_path
                .clone()
                .unwrap_or_else(|| "No keystore selected".to_string());
            let keystore_box = div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .w_full()
                .child(
                    div()
                        .flex_1()
                        .overflow_hidden()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .bg(rgb(p.bg))
                        .border_1()
                        .border_color(rgb(p.border))
                        .child(hint(keystore_label, p.muted).truncate()),
                )
                .child(button(
                    "build-keystore-browse",
                    "Browse…",
                    Some(IconName::FolderOpen),
                    Btn::Ghost,
                    false,
                    theme,
                    cx,
                    |app, _window, cx| {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_title("Select keystore")
                            .add_filter("Keystore", &["keystore", "jks"])
                            .pick_file()
                        {
                            app.build_config.key_store_path =
                                Some(path.to_string_lossy().to_string());
                        }
                        cx.notify();
                    },
                ));

            content = content
                .child(field("Keystore path", keystore_box, theme))
                .child(field(
                    "Keystore password",
                    app.text_input("build-keystore-password", "••••••", window, cx),
                    theme,
                ))
                .child(field(
                    "Key alias",
                    app.text_input("build-keystore-alias", "my-key-alias", window, cx),
                    theme,
                ))
                .child(field(
                    "Key alias password",
                    app.text_input("build-keystore-alias-password", "••••••", window, cx),
                    theme,
                ))
                .child(
                    div()
                        .p_3()
                        .rounded_md()
                        .bg(rgb(p.accent_soft))
                        .border_1()
                        .border_color(rgb(p.accent))
                        .child(hint(
                            "Signing information is required for release builds and is cached per project.",
                            p.muted,
                        )),
                );
        }
        4 => {
            let clean = checkbox(
                "build-clean",
                "Run `ns clean` before building",
                app.build_config.clean,
                theme,
                cx,
                |app, _window, cx| {
                    app.build_config.clean = !app.build_config.clean;
                    cx.notify();
                },
            );
            content = content
                .child(clean)
                .child(field(
                    "Additional options (optional)",
                    app.text_input("build-options", "--env.* …", window, cx),
                    theme,
                ))
                .child(info_line(
                    theme,
                    "Build type",
                    app.build_config.build_type.clone(),
                ))
                .child(info_line(theme, "Platform", app.build_config.platform.clone()))
                .child(info_line(theme, "Mode", app.build_config.mode.clone()))
                .child(info_line(theme, "Format", app.build_config.format.clone()));
        }
        _ => {
            let flavor = app.actions_project().and_then(|row| row.framework.clone());
            let command = build_command_preview(&app.build_config, flavor.as_deref());
            content = content
                .child(section_title("COMMAND PREVIEW", p.muted))
                .child(code_block(command.clone(), theme))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(button(
                            "build-copy",
                            "Copy command",
                            Some(IconName::Copy),
                            Btn::Ghost,
                            false,
                            theme,
                            cx,
                            move |app, _window, cx| {
                                cx.write_to_clipboard(
                                    gpui_kit::ClipboardItem::new_string(command.clone()),
                                );
                                app.show_toast("Command copied", crate::core::types::ToastKind::Info);
                            },
                        ))
                        .child(button(
                            "build-start",
                            if app.actions_running {
                                "Building…"
                            } else {
                                "Start build"
                            },
                            Some(IconName::Package),
                            Btn::Primary,
                            app.actions_running,
                            theme,
                            cx,
                            |app, _window, cx| {
                                app.build_config.key_store_password =
                                    Some(app.input_value("build-keystore-password", cx));
                                app.build_config.key_store_alias =
                                    Some(app.input_value("build-keystore-alias", cx));
                                app.build_config.key_store_alias_password =
                                    Some(app.input_value("build-keystore-alias-password", cx));
                                app.build_config.compile_sdk =
                                    Some(app.input_value("build-compile-sdk", cx));
                                app.build_config.copy_to =
                                    Some(app.input_value("build-copy-to", cx));
                                app.build_config.additional_options =
                                    Some(app.input_value("build-options", cx));

                                if app.build_config.platform == "android"
                                    && app.build_config.mode == "release"
                                {
                                    if let (Some(db), Some(path)) =
                                        (app.db.as_ref(), app.actions_project_path.clone())
                                    {
                                        let _ = db.update_keystore(
                                            &path,
                                            app.build_config.key_store_path.as_deref(),
                                            app.build_config.key_store_password.as_deref(),
                                            app.build_config.key_store_alias.as_deref(),
                                            app.build_config
                                                .key_store_alias_password
                                                .as_deref(),
                                        );
                                    }
                                }

                                app.build_modal_open = false;
                                app.build_step = 1;
                                app.run_action("build", None, None, None, cx);
                            },
                        )),
                );
        }
    }

    let can_next = match step {
        3 => {
            if app.build_config.mode == "release"
                && app.build_config.platform == "android"
                && app.build_config.key_store_path.is_none()
            {
                false
            } else {
                true
            }
        }
        _ => true,
    };

    let back_disabled = step == 1;
    let back = button(
        "build-back",
        "Back",
        Some(IconName::ChevronRight),
        Btn::Ghost,
        back_disabled,
        theme,
        cx,
        move |app, _window, cx| {
            if app.build_step == 4 && app.build_config.platform != "android" {
                app.build_step = 2;
            } else if app.build_step > 1 {
                app.build_step -= 1;
            }
            cx.notify();
        },
    );

    let next = if step >= 5 {
        None
    } else {
        Some(button(
            "build-next",
            "Next step",
            None,
            Btn::Primary,
            !can_next,
            theme,
            cx,
            |app, _window, cx| {
                if app.build_step == 2 && app.build_config.platform != "android" {
                    app.build_step = 4;
                } else {
                    app.build_step += 1;
                }
                cx.notify();
            },
        ))
    };

    let mut footer_right: Vec<AnyElement> = Vec::new();
    if let Some(next) = next {
        footer_right.push(next.into_any_element());
    }
    let footer = footer_row(theme, vec![back.into_any_element()], footer_right);

    backdrop(theme, "build-backdrop")
        .child(
            dialog_surface(theme, 720.0, 660.0)
                .child(header)
                .child(stepper_row)
                .child(content)
                .child(footer),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Run wizard
// ---------------------------------------------------------------------------

fn run_command_preview(config: &RunConfig, flavor: Option<&str>) -> String {
    let mut parts: Vec<String> = vec!["ns".into(), config.action.clone(), config.platform.clone()];
    if let Some(device) = config.device_id.as_ref().filter(|s| !s.is_empty()) {
        parts.push("--device".into());
        parts.push(device.clone());
    } else if config.emulator.unwrap_or(false) {
        parts.push("--emulator".into());
    }
    if config.action == "debug" {
        if config.debug_brk.unwrap_or(false) {
            parts.push("--debug-brk".into());
        }
        if config.start.unwrap_or(false) {
            parts.push("--start".into());
        }
    }
    if let Some(timeout) = config.timeout {
        parts.push("--timeout".into());
        parts.push(timeout.to_string());
    }
    if config.no_watch.unwrap_or(false) {
        parts.push("--no-watch".into());
    }
    if config.clean.unwrap_or(false) {
        parts.push("--clean".into());
    }
    if config.no_hmr.unwrap_or(false) {
        parts.push("--no-hmr".into());
    }
    if config.force.unwrap_or(false) {
        parts.push("--force".into());
    }
    if config.platform == "android" && config.aab.unwrap_or(false) {
        parts.push("--aab".into());
    }
    if config.uglify.unwrap_or(false) {
        parts.push("--env.uglify".into());
    }
    if config.aot.unwrap_or(false)
        && flavor
            .map(|f| f.to_lowercase().contains("angular"))
            .unwrap_or(false)
    {
        parts.push("--env.aot".into());
    }
    if config.snapshot.unwrap_or(false) && config.platform == "android" {
        parts.push("--env.snapshot".into());
    }
    if config.v8cache.unwrap_or(false) && config.platform == "android" {
        parts.push("--env.v8cache".into());
    }
    if config.compile_snapshot.unwrap_or(false) && config.platform == "android" {
        parts.push("--env.compileSnapshot".into());
    }
    if config.report.unwrap_or(false) {
        parts.push("--env.report".into());
    }
    if config.source_map.unwrap_or(false) {
        parts.push("--env.sourceMap".into());
    }
    if config.hidden_source_map.unwrap_or(false) {
        parts.push("--env.hiddenSourceMap".into());
    }
    if let Some(extra) = config.additional_options.as_ref().filter(|s| !s.is_empty()) {
        parts.push(extra.clone());
    }
    parts.join(" ")
}

fn run_modal(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    let step = app.run_step;
    let is_debug = app.run_config.action == "debug";

    let header = dialog_header(
        "run",
        if is_debug {
            "Debug configuration"
        } else {
            "Run configuration"
        },
        format!(
            "Target: {} • Step {} of 4",
            app.run_config.platform, step
        ),
        theme,
        cx,
        |app, _window, cx| {
            app.run_modal_open = false;
            app.run_step = 1;
            cx.notify();
        },
    );

    let stepper_row = div().px_4().pt_3().child(stepper(
        theme,
        vec![
            ("Mode", step >= 1),
            ("Device", step >= 2),
            ("Options", step >= 3),
            ("Review", step >= 4),
        ],
    ));

    let platform = app.run_config.platform.clone();
    let mut content = scroll_body("run", theme);

    match step {
        1 => {
            let action_seg = segmented(
                "run-action",
                vec![
                    ("Run".to_string(), !is_debug),
                    ("Debug".to_string(), is_debug),
                ],
                theme,
                cx,
                |app, value, _window, cx| {
                    app.run_config.action = value.to_lowercase();
                    cx.notify();
                },
            );
            let platform_seg = segmented(
                "run-platform",
                vec![
                    ("Android".to_string(), platform == "android"),
                    ("iOS".to_string(), platform == "ios"),
                ],
                theme,
                cx,
                |app, value, _window, cx| {
                    app.run_config.platform = value.to_lowercase();
                    app.run_config.device_id = None;
                    cx.notify();
                },
            );
            let mode_seg = segmented(
                "run-mode",
                vec![
                    ("Debug".to_string(), app.run_config.mode.as_deref() != Some("release")),
                    (
                        "Release".to_string(),
                        app.run_config.mode.as_deref() == Some("release"),
                    ),
                ],
                theme,
                cx,
                |app, value, _window, cx| {
                    app.run_config.mode = Some(value.to_lowercase());
                    cx.notify();
                },
            );
            content = content
                .child(field("Action", action_seg, theme))
                .child(field("Target platform", platform_seg, theme))
                .child(field("Build mode", mode_seg, theme))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .p_3()
                        .rounded_md()
                        .bg(rgb(p.card))
                        .border_1()
                        .border_color(rgb(p.border))
                        .child(section_title("PLATFORM STATUS", p.muted))
                        .child(platform_status_line(
                            theme,
                            "Android",
                            app.platform_status.android.available,
                            &app.platform_status.android.reason,
                        ))
                        .child(platform_status_line(
                            theme,
                            "iOS",
                            app.platform_status.ios.available,
                            &app.platform_status.ios.reason,
                        )),
                );
        }
        2 => {
            let mut list = div().flex().flex_col().gap_2();
            if app.adb_loading {
                list = list.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            Icon::new(IconName::Loader)
                                .with_size(px(15.0))
                                .text_color(rgb(p.accent)),
                        )
                        .child(hint("Scanning devices…", p.muted)),
                );
            } else if app.devices.is_empty() {
                list = list.child(hint("No devices detected. Connect a device or start an emulator.", p.muted));
            }
            let devices = app.devices.clone();
            for device in devices {
                let selected = app.run_config.device_id.as_deref() == Some(device.id.as_str());
                let id = device.id.clone();
                list = list.child(
                    div()
                        .id(ElementId::Name(SharedString::from(format!(
                            "run-device-{}",
                            device.id
                        ))))
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .p_3()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(if selected { rgb(p.accent_soft) } else { rgb(p.card) })
                        .border_1()
                        .border_color(rgb(if selected { p.accent } else { p.border }))
                        .hover(move |s| s.bg(rgb(p.card_hover)))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(body(device.model.clone(), p.text))
                                .child(hint(device.id.clone(), p.muted)),
                        )
                        .child(chip(
                            device.status.clone(),
                            status_color(&device.status, &p),
                            status_color(&device.status, &p),
                        ))
                        .on_click(cx.listener(move |app, _ev: &ClickEvent, _window, cx| {
                            app.run_config.device_id = Some(id.clone());
                            cx.notify();
                        })),
                );
            }
            content = content
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(section_title("CONNECTED DEVICES", p.muted))
                        .child(icon_button(
                            "run-scan",
                            IconName::RefreshCw,
                            26.0,
                            p.muted,
                            p.card_hover,
                            cx,
                            |app, _window, cx| app.load_devices(cx),
                        )),
                )
                .child(list);
        }
        3 => {
            let android = platform == "android";
            let mut options = div().flex().flex_col().gap_2();
            options = options.child(
                checkbox(
                    "run-emulator",
                    "Use emulator / simulator",
                    app.run_config.emulator.unwrap_or(false),
                    theme,
                    cx,
                    |app, _window, cx| {
                        let next = !app.run_config.emulator.unwrap_or(false);
                        app.run_config.emulator = Some(next);
                        cx.notify();
                    },
                )
                .into_any_element(),
            );
            options = options.child(
                checkbox(
                    "run-clean",
                    "Clean before running",
                    app.run_config.clean.unwrap_or(false),
                    theme,
                    cx,
                    |app, _window, cx| {
                        let next = !app.run_config.clean.unwrap_or(false);
                        app.run_config.clean = Some(next);
                        cx.notify();
                    },
                )
                .into_any_element(),
            );
            options = options.child(
                checkbox(
                    "run-no-watch",
                    "Disable file watching",
                    app.run_config.no_watch.unwrap_or(false),
                    theme,
                    cx,
                    |app, _window, cx| {
                        let next = !app.run_config.no_watch.unwrap_or(false);
                        app.run_config.no_watch = Some(next);
                        cx.notify();
                    },
                )
                .into_any_element(),
            );
            options = options.child(
                checkbox(
                    "run-no-hmr",
                    "Disable HMR",
                    app.run_config.no_hmr.unwrap_or(false),
                    theme,
                    cx,
                    |app, _window, cx| {
                        let next = !app.run_config.no_hmr.unwrap_or(false);
                        app.run_config.no_hmr = Some(next);
                        cx.notify();
                    },
                )
                .into_any_element(),
            );
            options = options.child(
                checkbox(
                    "run-force",
                    "Force rebuild",
                    app.run_config.force.unwrap_or(false),
                    theme,
                    cx,
                    |app, _window, cx| {
                        let next = !app.run_config.force.unwrap_or(false);
                        app.run_config.force = Some(next);
                        cx.notify();
                    },
                )
                .into_any_element(),
            );
            options = options.child(
                checkbox(
                    "run-uglify",
                    "Uglify",
                    app.run_config.uglify.unwrap_or(false),
                    theme,
                    cx,
                    |app, _window, cx| {
                        let next = !app.run_config.uglify.unwrap_or(false);
                        app.run_config.uglify = Some(next);
                        cx.notify();
                    },
                )
                .into_any_element(),
            );
            if is_debug {
                options = options.child(
                    checkbox(
                        "run-debug-brk",
                        "Break on start (--debug-brk)",
                        app.run_config.debug_brk.unwrap_or(false),
                        theme,
                        cx,
                        |app, _window, cx| {
                            let next = !app.run_config.debug_brk.unwrap_or(false);
                            app.run_config.debug_brk = Some(next);
                            cx.notify();
                        },
                    )
                    .into_any_element(),
                );
                options = options.child(
                    checkbox(
                        "run-start",
                        "Start immediately (--start)",
                        app.run_config.start.unwrap_or(false),
                        theme,
                        cx,
                        |app, _window, cx| {
                            let next = !app.run_config.start.unwrap_or(false);
                            app.run_config.start = Some(next);
                            cx.notify();
                        },
                    )
                    .into_any_element(),
                );
            }
            if android {
                options = options.child(
                    checkbox(
                        "run-aab",
                        "Build AAB",
                        app.run_config.aab.unwrap_or(false),
                        theme,
                        cx,
                        |app, _window, cx| {
                            let next = !app.run_config.aab.unwrap_or(false);
                            app.run_config.aab = Some(next);
                            cx.notify();
                        },
                    )
                    .into_any_element(),
                );
            }
            content = content
                .child(section_title("RUN OPTIONS", p.muted))
                .child(options)
                .child(field(
                    "Timeout (seconds, optional)",
                    app.text_input("run-timeout", "e.g. 60", window, cx),
                    theme,
                ))
                .child(field(
                    "Additional options (optional)",
                    app.text_input("run-options", "--env.* …", window, cx),
                    theme,
                ));
        }
        _ => {
            let flavor = app.actions_project().and_then(|row| row.framework.clone());
            let command = run_command_preview(&app.run_config, flavor.as_deref());
            content = content
                .child(section_title("COMMAND PREVIEW", p.muted))
                .child(code_block(command.clone(), theme))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(button(
                            "run-copy",
                            "Copy command",
                            Some(IconName::Copy),
                            Btn::Ghost,
                            false,
                            theme,
                            cx,
                            move |app, _window, cx| {
                                cx.write_to_clipboard(
                                    gpui_kit::ClipboardItem::new_string(command.clone()),
                                );
                                app.show_toast("Command copied", crate::core::types::ToastKind::Info);
                            },
                        ))
                        .child(button(
                            "run-start",
                            if is_debug {
                                "Start debug"
                            } else {
                                "Start run"
                            },
                            Some(if is_debug {
                                IconName::SquarePlay
                            } else {
                                IconName::Play
                            }),
                            Btn::Primary,
                            app.actions_running,
                            theme,
                            cx,
                            |app, _window, cx| {
                                if let Ok(timeout) = app.input_value("run-timeout", cx).parse::<u32>() {
                                    app.run_config.timeout = Some(timeout);
                                }
                                app.run_config.additional_options =
                                    Some(app.input_value("run-options", cx));
                                if app.run_config.mode.is_none() {
                                    app.run_config.mode = Some("debug".to_string());
                                }
                                if app.run_config.format.is_none() {
                                    app.run_config.format = Some(
                                        if app.run_config.platform == "android" {
                                            "apk".to_string()
                                        } else {
                                            "ipa".to_string()
                                        },
                                    );
                                }
                                if app.run_config.build_type.is_none() {
                                    app.run_config.build_type = Some("local".to_string());
                                }
                                app.run_with_run_config(cx);
                            },
                        )),
                );
        }
    }

    let back = button(
        "run-back",
        "Back",
        Some(IconName::ChevronRight),
        Btn::Ghost,
        step == 1,
        theme,
        cx,
        |app, _window, cx| {
            if app.run_step > 1 {
                app.run_step -= 1;
            }
            cx.notify();
        },
    );

    let next = if step >= 4 {
        None
    } else {
        Some(button(
            "run-next",
            "Next step",
            None,
            Btn::Primary,
            false,
            theme,
            cx,
            |app, _window, cx| {
                app.run_step += 1;
                cx.notify();
            },
        ))
    };

    let mut footer_right: Vec<AnyElement> = Vec::new();
    if let Some(next) = next {
        footer_right.push(next.into_any_element());
    }

    backdrop(theme, "run-backdrop")
        .child(
            dialog_surface(theme, 720.0, 660.0)
                .child(header)
                .child(stepper_row)
                .child(content)
                .child(footer_row(theme, vec![back.into_any_element()], footer_right)),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Synchronization hub
// ---------------------------------------------------------------------------

fn sync_modal(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    let _ = window;

    let header = dialog_header(
        "sync",
        "Synchronization hub",
        "Metadata & cache consistency",
        theme,
        cx,
        |app, _window, cx| {
            app.sync_modal_open = false;
            cx.notify();
        },
    );

    let mut content = scroll_body("sync", theme);
    if app.projects.is_empty() {
        content = content.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .p_6()
                .child(
                    Icon::new(IconName::RefreshCw)
                        .with_size(px(28.0))
                        .text_color(rgb(p.muted)),
                )
                .child(hint("No projects found in library", p.muted)),
        );
    } else {
        let projects = app.projects.clone();
        for row in projects {
            let status = project::check_sync_status(&row.path);
            let tone = if status.is_synced { p.success } else { p.warning };
            let label = if status.is_synced {
                "Synchronized"
            } else {
                "Out of sync"
            };
            let last = status
                .last_synced
                .map(|secs| util::format_timestamp(secs as i64))
                .unwrap_or_else(|| "—".to_string());
            let path = row.path.clone();
            content = content.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(p.card))
                    .border_1()
                    .border_color(rgb(p.border))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .flex_1()
                            .overflow_hidden()
                            .child(dot(tone))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .overflow_hidden()
                                    .child(body(row.name.clone(), p.text).truncate())
                                    .child(hint(util::shorten_path(&path, 2), p.muted).truncate()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_end()
                            .gap_1()
                            .child(hint(label, tone))
                            .child(hint(format!("Last: {}", last), p.muted)),
                    )
                    .child(button(
                        format!("sync-{}", row.id),
                        if status.is_synced { "Sync" } else { "Sync now" },
                        Some(IconName::RefreshCw),
                        if status.is_synced { Btn::Ghost } else { Btn::Primary },
                        false,
                        theme,
                        cx,
                        move |app, _window, cx| {
                            app.sync_project_metadata(path.clone(), cx);
                        },
                    )),
            );
        }
    }

    backdrop(theme, "sync-backdrop")
        .child(
            dialog_surface(theme, 720.0, 620.0)
                .child(header)
                .child(content)
                .child(footer_row(
                    theme,
                    vec![hint("Syncs .nsforge metadata with package.json", p.muted).into_any_element()],
                    vec![button(
                        "sync-close",
                        "Close",
                        None,
                        Btn::Ghost,
                        false,
                        theme,
                        cx,
                        |app, _window, cx| {
                            app.sync_modal_open = false;
                            cx.notify();
                        },
                    )
                    .into_any_element()],
                )),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// About
// ---------------------------------------------------------------------------

fn about_modal(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    let _ = window;

    let body = div()
        .flex()
        .flex_col()
        .items_center()
        .gap_4()
        .p_6()
        .w_full()
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .w(px(76.0))
                .h(px(76.0))
                .p_3()
                .rounded_xl()
                .bg(rgb(p.card))
                .border_1()
                .border_color(rgb(p.border))
                .child(img(brand::icon_path()).w(px(48.0)).h(px(48.0))),
        )
        .child(title(brand::APP_NAME, p.text))
        .child(section_title(
            format!("VERSION {}", brand::APP_VERSION),
            p.muted,
        ))
        .child(body("Visual toolkit for NativeScript developers", p.muted))
        .child(hint("Created by Kang Cahya", p.muted).italic())
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_4()
                .child(about_link(
                    "about-site",
                    "kang-cahya.com",
                    IconName::ExternalLink,
                    brand::APP_HOMEPAGE,
                    p.muted,
                    cx,
                ))
                .child(about_link(
                    "about-github",
                    "dyazincahya",
                    IconName::Github,
                    brand::AUTHOR_GITHUB,
                    p.muted,
                    cx,
                )),
        );

    backdrop(theme, "about-backdrop")
        .child(
            dialog_surface(theme, 400.0, 520.0)
                .child(body)
                .child(footer_row(
                    theme,
                    vec![],
                    vec![button(
                        "about-close",
                        "Close",
                        None,
                        Btn::Primary,
                        false,
                        theme,
                        cx,
                        |app, _window, cx| {
                            app.about_modal_open = false;
                            cx.notify();
                        },
                    )
                    .into_any_element()],
                )),
        )
        .into_any_element()
}

fn about_link(
    id: &'static str,
    label: &'static str,
    icon: IconName,
    url: &'static str,
    color: u32,
    cx: &mut Context<AppRoot>,
) -> Stateful<Div> {
    div()
        .id(ElementId::Name(SharedString::from(id)))
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .cursor_pointer()
        .hover(move |s| s.opacity(1.0))
        .on_click(cx.listener(move |app, _ev: &ClickEvent, _window, _cx| {
            app.open_external(url);
        }))
        .child(Icon::new(icon).with_size(px(13.0)).text_color(rgb(color)))
        .child(hint(label, color))
}

// ---------------------------------------------------------------------------
// Manual plugin install / uninstall
// ---------------------------------------------------------------------------

fn manual_install_modal(
    app: &mut AppRoot,
    window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);

    let header = dialog_header(
        "install",
        "Install plugin manually",
        "Runs `ns plugin add <package>` inside the active project.",
        theme,
        cx,
        |app, _window, cx| {
            app.manual_install_open = false;
            cx.notify();
        },
    );

    let body = div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .child(field(
            "npm package name",
            app.text_input("manual-package", "@nativescript/…", window, cx),
            theme,
        ))
        .child(hint(
            "Example: @nativescript/camera or @nativescript-community/ui-material-components",
            p.muted,
        ));

    backdrop(theme, "install-backdrop")
        .child(
            dialog_surface(theme, 560.0, 360.0)
                .child(header)
                .child(body)
                .child(footer_row(
                    theme,
                    vec![],
                    vec![
                        button(
                            "install-cancel",
                            "Cancel",
                            None,
                            Btn::Ghost,
                            false,
                            theme,
                            cx,
                            |app, _window, cx| {
                                app.manual_install_open = false;
                                cx.notify();
                            },
                        )
                        .into_any_element(),
                        button(
                            "install-run",
                            "Install",
                            Some(IconName::Download),
                            Btn::Primary,
                            app.actions_running,
                            theme,
                            cx,
                            |app, _window, cx| {
                                let package = app.input_value("manual-package", cx);
                                app.inputs.remove("manual-package");
                                app.install_plugin(package, cx);
                            },
                        )
                        .into_any_element(),
                    ],
                )),
        )
        .into_any_element()
}

fn uninstall_confirm(
    app: &mut AppRoot,
    window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    let _ = window;
    let package = app.uninstall_target.clone().unwrap_or_default();

    let header = dialog_header(
        "uninstall",
        "Uninstall plugin",
        "Runs `ns plugin remove <package>`.",
        theme,
        cx,
        |app, _window, cx| {
            app.uninstall_target = None;
            cx.notify();
        },
    );

    let body = div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap_3()
                .p_3()
                .rounded_md()
                .bg(rgb(p.card))
                .border_1()
                .border_color(rgb(p.error))
                .child(
                    Icon::new(IconName::TriangleAlert)
                        .with_size(px(18.0))
                        .text_color(rgb(p.error)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .flex_1()
                        .child(
                            body("This will remove the package from the project.", p.text)
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(hint(package.clone(), p.muted)),
                ),
        );

    backdrop(theme, "uninstall-backdrop")
        .child(
            dialog_surface(theme, 520.0, 320.0)
                .child(header)
                .child(body)
                .child(footer_row(
                    theme,
                    vec![],
                    vec![
                        button(
                            "uninstall-cancel",
                            "Cancel",
                            None,
                            Btn::Ghost,
                            false,
                            theme,
                            cx,
                            |app, _window, cx| {
                                app.uninstall_target = None;
                                cx.notify();
                            },
                        )
                        .into_any_element(),
                        button(
                            "uninstall-run",
                            "Uninstall",
                            Some(IconName::Trash),
                            Btn::Danger,
                            app.actions_running,
                            theme,
                            cx,
                            move |app, _window, cx| {
                                app.uninstall_plugin(package.clone(), cx);
                            },
                        )
                        .into_any_element(),
                    ],
                )),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Exit
// ---------------------------------------------------------------------------

fn exit_modal(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    let _ = window;

    let header = dialog_header(
        "exit",
        "Exit NativeScript Forge",
        "Any running process will be terminated.",
        theme,
        cx,
        |app, _window, cx| {
            app.exit_modal_open = false;
            cx.notify();
        },
    );

    let body = div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap_3()
                .p_3()
                .rounded_md()
                .bg(rgb(p.card))
                .border_1()
                .border_color(rgb(p.border))
                .child(
                    Icon::new(IconName::TriangleAlert)
                        .with_size(px(18.0))
                        .text_color(rgb(p.warning)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .flex_1()
                        .child(body("Are you sure you want to quit?", p.text))
                        .child(hint(
                            "Running builds or device actions will be stopped.",
                            p.muted,
                        )),
                ),
        );

    backdrop(theme, "exit-backdrop")
        .child(
            dialog_surface(theme, 480.0, 300.0)
                .child(header)
                .child(body)
                .child(footer_row(
                    theme,
                    vec![],
                    vec![
                        button(
                            "exit-cancel",
                            "Stay",
                            None,
                            Btn::Ghost,
                            false,
                            theme,
                            cx,
                            |app, _window, cx| {
                                app.exit_modal_open = false;
                                cx.notify();
                            },
                        )
                        .into_any_element(),
                        button(
                            "exit-confirm",
                            "Exit",
                            Some(IconName::X),
                            Btn::Danger,
                            false,
                            theme,
                            cx,
                            |app, _window, cx| {
                                app.stop_running_action();
                                cx.quit();
                            },
                        )
                        .into_any_element(),
                    ],
                )),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Settings confirmations
// ---------------------------------------------------------------------------

fn bundler_confirm(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    let _ = window;
    let Some(pending) = app.bundler_pending.clone() else {
        return div().into_any_element();
    };

    let (heading_text, subtitle, detail, confirm_label, is_delete): (&str, &str, String, &str, bool) =
        match &pending {
            BundlerPending::Restore { kind, timestamp } => (
                "Restore bundler backup",
                "This overwrites the current project files.",
                format!(
                    "Restore the '{kind}' backup from {timestamp}? The snapshot's files will replace the current ones and `npm install` will run afterwards."
                ),
                "Restore",
                false,
            ),
            BundlerPending::Delete { kind, timestamp } => {
                let what = match (kind, timestamp) {
                    (Some(kind), Some(ts)) => format!("the '{kind}' backup from {ts}"),
                    _ => "ALL bundler backups".to_string(),
                };
                (
                    "Delete bundler backup",
                    "This action cannot be undone.",
                    format!("Permanently delete {what}?"),
                    "Delete",
                    true,
                )
            }
        };

    let header = dialog_header(
        "bundler-confirm",
        heading_text,
        subtitle,
        theme,
        cx,
        |app, _window, cx| {
            app.bundler_pending = None;
            cx.notify();
        },
    );

    let icon = if is_delete { IconName::Trash } else { IconName::RotateCw };
    let accent = if is_delete { p.error } else { p.accent };
    let body = div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap_3()
                .p_3()
                .rounded_md()
                .bg(rgb(p.card))
                .border_1()
                .border_color(rgb(accent))
                .child(Icon::new(icon).with_size(px(18.0)).text_color(rgb(accent)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .flex_1()
                        .child(body(detail, p.text))
                        .child(hint(
                            if is_delete {
                                "Backup history will be permanently removed."
                            } else {
                                "You can back the current state up first if needed."
                            },
                            p.muted,
                        )),
                ),
        );

    let action = pending.clone();
    backdrop(theme, "bundler-confirm-backdrop")
        .child(
            dialog_surface(theme, 540.0, 320.0)
                .child(header)
                .child(body)
                .child(footer_row(
                    theme,
                    vec![],
                    vec![
                        button(
                            "bundler-confirm-cancel",
                            "Cancel",
                            None,
                            Btn::Ghost,
                            false,
                            theme,
                            cx,
                            |app, _window, cx| {
                                app.bundler_pending = None;
                                cx.notify();
                            },
                        )
                        .into_any_element(),
                        button(
                            "bundler-confirm-run",
                            confirm_label,
                            Some(icon),
                            if is_delete { Btn::Danger } else { Btn::Primary },
                            app.bundler_loading,
                            theme,
                            cx,
                            move |app, _window, cx| match action.clone() {
                                BundlerPending::Restore { kind, timestamp } => {
                                    app.bundler_restore(kind, timestamp, cx)
                                }
                                BundlerPending::Delete { kind, timestamp } => {
                                    app.bundler_delete_backup(kind, timestamp, cx)
                                }
                            },
                        )
                        .into_any_element(),
                    ],
                )),
        )
        .into_any_element()
}

fn clear_logs_confirm(
    app: &mut AppRoot,
    window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    let _ = window;

    let header = dialog_header(
        "clear-logs",
        "Confirm clear logs",
        "This action cannot be undone.",
        theme,
        cx,
        |app, _window, cx| {
            app.clear_logs_confirm_open = false;
            cx.notify();
        },
    );

    let body = div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap_3()
                .p_3()
                .rounded_md()
                .bg(rgb(p.card))
                .border_1()
                .border_color(rgb(p.error))
                .child(
                    Icon::new(IconName::Trash)
                        .with_size(px(18.0))
                        .text_color(rgb(p.error)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .flex_1()
                        .child(body(
                            "Are you sure you want to clear all activity logs?",
                            p.text,
                        ))
                        .child(hint(
                            "All build, run and navigation history records will be permanently deleted.",
                            p.muted,
                        )),
                ),
        );

    backdrop(theme, "clear-logs-backdrop")
        .child(
            dialog_surface(theme, 520.0, 320.0)
                .child(header)
                .child(body)
                .child(footer_row(
                    theme,
                    vec![],
                    vec![
                        button(
                            "clear-logs-cancel",
                            "Cancel",
                            None,
                            Btn::Ghost,
                            false,
                            theme,
                            cx,
                            |app, _window, cx| {
                                app.clear_logs_confirm_open = false;
                                cx.notify();
                            },
                        )
                        .into_any_element(),
                        button(
                            "clear-logs-run",
                            "Yes, clear all",
                            Some(IconName::Trash),
                            Btn::Danger,
                            false,
                            theme,
                            cx,
                            |app, _window, cx| {
                                app.clear_logs_confirm_open = false;
                                app.clear_logs();
                                app.activity_logs.clear();
                                cx.notify();
                            },
                        )
                        .into_any_element(),
                    ],
                )),
        )
        .into_any_element()
}

fn reset_confirm(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    let _ = window;

    let header = dialog_header(
        "reset",
        "Critical: factory reset",
        "The application will restart into the setup wizard.",
        theme,
        cx,
        |app, _window, cx| {
            app.reset_modal_open = false;
            cx.notify();
        },
    );

    let bullet = |text: &str| {
        div()
            .flex()
            .flex_row()
            .items_start()
            .gap_2()
            .child(dot(p.error))
            .child(hint(text.to_string(), p.muted))
    };

    let body = div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap_3()
                .p_3()
                .rounded_md()
                .bg(rgb(p.card))
                .border_2()
                .border_color(rgb(p.error))
                .child(
                    Icon::new(IconName::TriangleAlert)
                        .with_size(px(18.0))
                        .text_color(rgb(p.error)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .flex_1()
                        .child(
                            body("Are you absolutely sure you want to reset?", p.text)
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(hint("This action will:", p.muted))
                        .child(bullet("Remove all legal agreement flags"))
                        .child(bullet("Clear all environment setup test results"))
                        .child(bullet("Delete all activity logs and history"))
                        .child(bullet("Reset all application configurations")),
                ),
        );

    backdrop(theme, "reset-backdrop")
        .child(
            dialog_surface(theme, 560.0, 420.0)
                .child(header)
                .child(body)
                .child(footer_row(
                    theme,
                    vec![],
                    vec![
                        button(
                            "reset-cancel",
                            "Cancel",
                            None,
                            Btn::Ghost,
                            false,
                            theme,
                            cx,
                            |app, _window, cx| {
                                app.reset_modal_open = false;
                                cx.notify();
                            },
                        )
                        .into_any_element(),
                        button(
                            "reset-run",
                            "Yes, reset everything",
                            Some(IconName::TriangleAlert),
                            Btn::Danger,
                            false,
                            theme,
                            cx,
                            |app, _window, cx| app.reset_app(cx),
                        )
                        .into_any_element(),
                    ],
                )),
        )
        .into_any_element()
}
