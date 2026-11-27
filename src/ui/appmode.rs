//! Application-mode pages — shown once a project is selected.
//!
//! Ports `src/pages/app-mode/*` from the Tauri app: Dashboard, Plugins,
//! Permissions, Project Config, Platform Config, Resource Config and Font
//! Config.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use gpui_kit::component::input::Textarea;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::AppRoot;
use crate::core::brand;
use crate::core::permissions::{self, PermissionInfo};
use crate::core::types::{BundlerPending, PluginTab, Route, Theme};
use crate::core::util;
use crate::ui::{
    body, button, card, chip, code_block, dot, empty_state, field, hint, icon_button, img, palette,
    rule, section_title, segmented, stat_tile, title, Btn,
};

// ---------------------------------------------------------------------------
// Shared building blocks
// ---------------------------------------------------------------------------

fn page_head(
    title_text: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    theme: Theme,
    right: Option<AnyElement>,
) -> Div {
    let p = palette(theme);
    let mut head = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .w_full()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .flex_1()
                .overflow_hidden()
                .child(title(title_text, p.text))
                .child(body(subtitle, p.muted)),
        );
    if let Some(right) = right {
        head = head.child(right);
    }
    head
}

fn section_card(theme: Theme, label: &str, children: Vec<AnyElement>) -> Div {
    let p = palette(theme);
    let mut col = div().flex().flex_col().gap_3().w_full();
    if !label.is_empty() {
        col = col.child(section_title(label.to_uppercase(), p.muted));
    }
    for child in children {
        col = col.child(child);
    }
    card(theme).child(col)
}

fn page_root(theme: Theme, children: Vec<AnyElement>) -> AnyElement {
    let p = palette(theme);
    let mut col = div()
        .flex()
        .flex_col()
        .gap_5()
        .p_6()
        .w_full()
        .bg(rgb(p.bg));
    for child in children {
        col = col.child(child);
    }
    col.into_any_element()
}

fn keyed(theme: Theme, label: &str, value: impl Into<SharedString>) -> Div {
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

fn info_box(theme: Theme, icon: IconName, heading_text: impl Into<SharedString>, text: impl Into<SharedString>) -> Div {
    let p = palette(theme);
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap_3()
        .p_3()
        .w_full()
        .rounded_md()
        .bg(rgb(p.accent_soft))
        .border_1()
        .border_color(rgb(p.accent))
        .child(Icon::new(icon).with_size(px(16.0)).text_color(rgb(p.accent)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .flex_1()
                .child(body(heading_text, p.text).font_weight(FontWeight::SEMIBOLD))
                .child(hint(text, p.muted)),
        )
}

/// Cached permission catalogue (parsed once from the bundled JSON).
fn master() -> &'static (Vec<PermissionInfo>, Vec<PermissionInfo>) {
    static MASTER: OnceLock<(Vec<PermissionInfo>, Vec<PermissionInfo>)> = OnceLock::new();
    MASTER.get_or_init(permissions::master_permissions)
}

fn editor(state: &gpui_kit::Entity<gpui_kit::component::input::TextareaState>, height: f32) -> AnyElement {
    div()
        .w_full()
        .h(px(height))
        .child(Textarea::new(state).h_full().w_full())
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Router
// ---------------------------------------------------------------------------

pub fn render(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let p = palette(app.theme);
    let scroll = app.content_scroll.clone();
    let page = match app.route {
        Route::AppPlugins => plugins_page(app, window, cx),
        Route::AppPermissions => permissions_page(app, window, cx),
        Route::AppConfig => project_config_page(app, window, cx),
        Route::AppPlatformConfig => platform_config_page(app, window, cx),
        Route::AppResources => resource_config_page(app, window, cx),
        Route::AppFonts => font_config_page(app, window, cx),
        _ => dashboard_page(app, window, cx),
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .overflow_hidden()
        .bg(rgb(p.bg))
        .child(
            div()
                .id("appmode-scroll")
                .flex_1()
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .child(page),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Dashboard
// ---------------------------------------------------------------------------

const NS_ACTIONS: &[(&str, &str, IconName)] = &[
    ("clean", "Clean", IconName::RotateCw),
    ("install", "Install", IconName::Download),
    ("doctor", "Doctor", IconName::Activity),
    ("info", "Info", IconName::Info),
    ("update", "Update", IconName::TrendingUp),
    ("migrate", "Migrate", IconName::RefreshCw),
    ("package-manager", "Package Manager", IconName::Boxes),
    ("platform-add-android", "Add Android", IconName::Smartphone),
    ("platform-add-ios", "Add iOS", IconName::Smartphone),
    ("resources-update", "Update Resources", IconName::Image),
    ("resources-generate-splashes", "Generate Splashes", IconName::Image),
    ("resources-generate-icons", "Generate Icons", IconName::Image),
    ("fonts", "Sync Fonts", IconName::Type),
];

fn dashboard_page(app: &mut AppRoot, _window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);

    let Some(row) = app.actions_project().cloned() else {
        return page_root(
            theme,
            vec![
                page_head(
                    "Dashboard",
                    "Select a project to enable the action dashboard.",
                    theme,
                    None,
                )
                .into_any_element(),
                section_card(
                    theme,
                    "",
                    vec![empty_state(
                        IconName::FolderOpen,
                        "No project selected — pick one from the titlebar or import a folder.",
                        theme,
                    )
                    .into_any_element()],
                )
                .into_any_element(),
            ],
        );
    };

    let framework = row.framework_label();
    let path = row.path.clone();
    let tone = brand::flavor_color(&framework);
    let ns_version = row
        .nativescript_version
        .clone()
        .unwrap_or_else(|| "unknown".to_string());

    // Prefer the real launcher icon generated for the project, falling back to
    // the framework logo when the project has no `App_Resources` icon yet.
    let project_icon: AnyElement = match crate::core::fs::get_project_icon(&path) {
        Some(icon) => img(icon)
            .w(px(40.0))
            .h(px(40.0))
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        None => img(brand::flavor_icon_path(&framework))
            .w(px(28.0))
            .h(px(28.0))
            .into_any_element(),
    };

    let header = section_card(
        theme,
        "",
        vec![div()
            .flex()
            .flex_row()
            .items_center()
            .gap_4()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(52.0))
                    .h(px(52.0))
                    .rounded_lg()
                    .bg(rgba((tone << 8) | 0x22))
                    .child(project_icon),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .flex_1()
                    .overflow_hidden()
                    .child(title(row.name.clone(), p.text))
                    .child(hint(util::shorten_path(&path, 4), p.muted)),
            )
            .child(chip(framework.clone(), tone, tone))
            .child(icon_button(
                "dash-reveal",
                IconName::ExternalLink,
                28.0,
                p.muted,
                p.card_hover,
                cx,
                {
                    let path = path.clone();
                    move |app, _window, _cx| app.reveal(path.clone())
                },
            ))
            .into_any_element()],
    );

    let stats = div()
        .flex()
        .flex_row()
        .gap_3()
        .w_full()
        .child(stat_tile(
            "NativeScript",
            ns_version,
            IconName::Rocket,
            p.accent,
            theme,
        ))
        .child(stat_tile(
            "Plugins",
            row.plugins_count.to_string(),
            IconName::Puzzle,
            p.info,
            theme,
        ))
        .child(stat_tile(
            "Permissions",
            row.permissions_count.to_string(),
            IconName::Shield,
            p.warning,
            theme,
        ))
        .child(stat_tile(
            "Version",
            format!(
                "{} ({})",
                row.version_name.clone().unwrap_or_else(|| "—".into()),
                row.version_code.clone().unwrap_or_else(|| "—".into())
            ),
            IconName::Package,
            p.success,
            theme,
        ));

    let platform_rows = vec![
        platform_line(
            theme,
            "Android",
            app.platform_status.android.available,
            app.platform_status.android.reason.clone(),
        ),
        platform_line(
            theme,
            "iOS",
            app.platform_status.ios.available,
            app.platform_status.ios.reason.clone(),
        ),
    ];

    let quick = div()
        .flex()
        .flex_row()
        .gap_2()
        .flex_wrap()
        .child(button(
            "dash-launch",
            "Launch App",
            Some(IconName::Play),
            Btn::Primary,
            app.actions_running,
            theme,
            cx,
            |app, _window, _cx| {
                app.run_modal_platform = "android";
                app.run_modal_action = "run";
                app.run_modal_open = true;
            },
        ))
        .child(button(
            "dash-build",
            "Build App",
            Some(IconName::WandSparkles),
            Btn::Ghost,
            app.actions_running,
            theme,
            cx,
            |app, _window, _cx| app.build_modal_open = true,
        ))
        .child(button(
            "dash-run-ios",
            "Run iOS",
            Some(IconName::Smartphone),
            Btn::Subtle,
            app.actions_running || !app.platform_status.ios.available,
            theme,
            cx,
            |app, _window, _cx| {
                app.run_modal_platform = "ios";
                app.run_modal_action = "run";
                app.run_modal_open = true;
            },
        ))
        .child(button(
            "dash-debug",
            "Debug",
            Some(IconName::SquarePlay),
            Btn::Subtle,
            app.actions_running,
            theme,
            cx,
            |app, _window, _cx| {
                app.run_modal_platform = "android";
                app.run_modal_action = "debug";
                app.run_modal_open = true;
            },
        ));

    let mut actions_grid = div().flex().flex_row().flex_wrap().gap_2().w_full();
    for (id, label, icon) in NS_ACTIONS {
        actions_grid = actions_grid.child(button(
            format!("dash-act-{}", id),
            *label,
            Some(*icon),
            Btn::Ghost,
            app.actions_running,
            theme,
            cx,
            {
                let id = *id;
                move |app, _window, cx| app.run_action(id, None, None, None, cx)
            },
        ));
    }

    // Installed packages.
    let mut packages: Vec<AnyElement> = Vec::new();
    if app.installed_plugins.is_empty() {
        packages.push(
            empty_state(IconName::Package, "No packages detected in this project.", theme)
                .into_any_element(),
        );
    } else {
        for plugin in app.installed_plugins.clone().into_iter().take(12) {
            packages.push(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .w_full()
                    .py(px(3.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .overflow_hidden()
                            .child(body(plugin.name.clone(), p.text).truncate())
                            .child(hint(
                                format!("{} · {}", plugin.version, plugin.source),
                                p.muted,
                            )),
                    )
                    .child(chip(plugin.r#type.clone(), p.muted, p.muted))
                    .into_any_element(),
            );
        }
    }

    page_root(
        theme,
        vec![
            page_head(
                "Dashboard",
                "Run, build and inspect the selected project.",
                theme,
                Some(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(button(
                            "dash-verify",
                            "Re-analyze",
                            Some(IconName::RefreshCw),
                            Btn::Subtle,
                            false,
                            theme,
                            cx,
                            {
                                let path = path.clone();
                                move |app, _window, cx| app.re_analyze_project(path.clone(), cx)
                            },
                        ))
                        .into_any_element(),
                ),
            )
            .into_any_element(),
            header.into_any_element(),
            stats.into_any_element(),
            section_card(theme, "Quick actions", vec![quick.into_any_element()]).into_any_element(),
            section_card(
                theme,
                "NativeScript actions",
                vec![actions_grid.into_any_element()],
            )
            .into_any_element(),
            section_card(
                theme,
                "Platform status",
                platform_rows,
            )
            .into_any_element(),
            section_card(
                theme,
                &format!("Package Management ({})", app.installed_plugins.len()),
                {
                    let mut v = vec![div()
                        .flex()
                        .flex_row()
                        .justify_end()
                        .w_full()
                        .child(button(
                            "dash-scan-plugins",
                            "Refresh",
                            Some(IconName::RefreshCw),
                            Btn::Subtle,
                            false,
                            theme,
                            cx,
                            |app, _window, cx| app.load_installed_plugins(cx),
                        ))
                        .into_any_element()];
                    v.extend(packages);
                    v
                },
            )
            .into_any_element(),
        ],
    )
}

fn platform_line(theme: Theme, label: &str, available: bool, reason: String) -> AnyElement {
    let p = palette(theme);
    let tone = if available { p.success } else { p.warning };
    div()
        .flex()
        .flex_col()
        .gap_1()
        .w_full()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(dot(tone))
                .child(body(label, p.text))
                .child(chip(
                    if available { "available" } else { "unavailable" },
                    tone,
                    tone,
                )),
        )
        .when(!reason.is_empty(), |d| d.child(hint(reason, p.muted)))
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Plugins
// ---------------------------------------------------------------------------

fn plugins_page(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    let _ = p;

    let view_seg = segmented(
        "plugins-view",
        vec![
            ("Discover".to_string(), app.plugins_view == "discover"),
            (
                format!("Installed ({})", app.installed_plugins.len()),
                app.plugins_view == "installed",
            ),
        ],
        theme,
        cx,
        |app, value, _window, cx| {
            if value.starts_with("Installed") {
                app.plugins_view = "installed";
                app.load_installed_plugins(cx);
            } else {
                app.plugins_view = "discover";
            }
            cx.notify();
        },
    );

    let tabs = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .child(view_seg)
        .child(button(
            "plugins-manual",
            "Manual Install",
            Some(IconName::Plus),
            Btn::Ghost,
            false,
            theme,
            cx,
            |app, _window, _cx| app.manual_install_open = true,
        ));

    if app.plugins_view == "installed" {
        return installed_plugins_page(app, window, cx, tabs);
    }

    let source_seg = segmented(
        "plugin-source",
        vec![
            ("Awesome".to_string(), app.plugin_tab == PluginTab::Awesome),
            ("Market".to_string(), app.plugin_tab == PluginTab::Market),
            ("NPM".to_string(), app.plugin_tab == PluginTab::Npm),
        ],
        theme,
        cx,
        |app, value, _window, cx| {
            let tab = match value {
                "Market" => PluginTab::Market,
                "NPM" => PluginTab::Npm,
                _ => PluginTab::Awesome,
            };
            app.set_plugin_tab(tab, cx);
        },
    );

    let search = app
        .text_input("catalog-query", "Search plugins…", window, cx)
        .into_any_element();

    let controls = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .w_full()
        .child(source_seg)
        .child(div().w(px(240.0)).child(search))
        .child(button(
            "plugins-search",
            "Search",
            Some(IconName::Search),
            Btn::Ghost,
            app.catalog_loading,
            theme,
            cx,
            |app, _window, cx| {
                app.catalog_query = app.input_value("catalog-query", cx);
                app.load_catalog(cx);
            },
        ))
        .child(button(
            "plugins-refresh",
            "Refresh",
            Some(IconName::RefreshCw),
            Btn::Subtle,
            app.catalog_loading,
            theme,
            cx,
            |app, _window, cx| app.load_catalog(cx),
        ));

    let notice = match app.plugin_tab {
        PluginTab::Awesome => info_box(
            theme,
            IconName::Shield,
            "Source: Awesome NativeScript",
            "Plugins in this list are curated and verified for quality by the community.",
        ),
        PluginTab::Market => info_box(
            theme,
            IconName::TriangleAlert,
            "Source: NativeScript Market",
            "These plugins are fetched from the official market and are uncurated. Use with caution.",
        ),
        PluginTab::Npm => info_box(
            theme,
            IconName::Package,
            "Source: NPM Registry",
            "Searching for NativeScript plugins directly on NPM.",
        ),
    };

    let mut cards: Vec<AnyElement> = Vec::new();
    if app.catalog_loading {
        cards.push(empty_state(IconName::Loader, "Loading plugins…", theme).into_any_element());
    } else if let Some(err) = &app.catalog_error {
        cards.push(
            empty_state(
                IconName::TriangleAlert,
                format!("Failed to load plugins: {}", err),
                theme,
            )
            .into_any_element(),
        );
    } else if app.catalog.is_empty() {
        cards.push(
            empty_state(
                IconName::Search,
                if app.plugin_tab == PluginTab::Npm && app.catalog_query.trim().is_empty() {
                    "Enter a keyword to search for NativeScript plugins on NPM."
                } else {
                    "No plugins found. Try another search."
                },
                theme,
            )
            .into_any_element(),
        );
    } else {
        let mut grid = div().flex().flex_row().flex_wrap().gap_3().w_full();
        for entry in app.catalog.iter().take(60).cloned() {
            grid = grid.child(plugin_card(app, entry, theme, cx));
        }
        cards.push(grid.into_any_element());
    }

    page_root(
        theme,
        vec![
            page_head(
                "Plugins",
                "Browse and manage NativeScript plugins.",
                theme,
                Some(tabs.into_any_element()),
            )
            .into_any_element(),
            controls.into_any_element(),
            notice.into_any_element(),
            div()
                .flex()
                .flex_col()
                .gap_3()
                .w_full()
                .children(cards)
                .into_any_element(),
        ],
    )
}

fn plugin_card(
    app: &AppRoot,
    entry: crate::core::types::PluginCatalogEntry,
    theme: Theme,
    cx: &mut Context<AppRoot>,
) -> Div {
    let p = palette(theme);
    let installed = app
        .installed_plugins
        .iter()
        .any(|plugin| plugin.name == entry.package_name);
    let package = entry.package_name.clone();
    let url = entry.url.clone();
    let author = entry
        .author_name
        .clone()
        .unwrap_or_else(|| entry.domain.clone());

    let mut actions = div().flex().flex_row().items_center().gap_1();
    if !url.is_empty() {
        actions = actions.child(icon_button(
            format!("pl-open-{}", entry.name),
            IconName::ExternalLink,
            26.0,
            p.muted,
            p.card_hover,
            cx,
            move |app, _window, _cx| app.open_external(&url),
        ));
    }
    if installed {
        actions = actions.child(button(
            format!("pl-un-{}", entry.name),
            "Uninstall",
            Some(IconName::Trash),
            Btn::Subtle,
            app.actions_running,
            theme,
            cx,
            {
                let package = package.clone();
                move |app, _window, _cx| app.uninstall_target = Some(package.clone())
            },
        ));
    } else {
        actions = actions.child(button(
            format!("pl-in-{}", entry.name),
            "Install",
            Some(IconName::Download),
            Btn::Primary,
            app.actions_running,
            theme,
            cx,
            {
                let package = package.clone();
                move |app, _window, cx| app.install_plugin(package.clone(), cx)
            },
        ));
    }

    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .w(px(340.0))
        .rounded_lg()
        .bg(rgb(p.card))
        .border_1()
        .border_color(rgb(p.border))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(heading_name(entry.name.clone(), p.text))
                .when(installed, |d| {
                    d.child(chip("installed", p.success, p.success))
                }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .min_h(px(46.0))
                .child(hint(
                    if entry.description.trim().is_empty() {
                        "No description provided.".to_string()
                    } else {
                        entry.description.clone()
                    },
                    p.muted,
                ))
                .child(hint(author, p.muted)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .overflow_hidden()
                        .child(hint(entry.package_name.clone(), p.accent).truncate()),
                )
                .child(actions),
        )
}

fn heading_name(text: impl Into<SharedString>, color: u32) -> Div {
    div()
        .flex_1()
        .overflow_hidden()
        .text_size(px(14.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(color))
        .child(text.into())
        .truncate()
}

fn installed_plugins_page(
    app: &mut AppRoot,
    _window: &mut Window,
    cx: &mut Context<AppRoot>,
    tabs: Div,
) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);

    let sub_seg = segmented(
        "installed-sub",
        vec![
            ("Plugins".to_string(), app.plugins_installed_tab == "plugins"),
            ("Modules".to_string(), app.plugins_installed_tab == "common"),
            ("Dev".to_string(), app.plugins_installed_tab == "dev"),
        ],
        theme,
        cx,
        |app, value, _window, cx| {
            app.plugins_installed_tab = match value {
                "Modules" => "common",
                "Dev" => "dev",
                _ => "plugins",
            };
            cx.notify();
        },
    );

    let mut rows: Vec<AnyElement> = Vec::new();
    for plugin in app.installed_plugins.clone() {
        let matches_tab = match app.plugins_installed_tab {
            "common" => plugin.r#type == "common module" && plugin.source == "Dependencies",
            "dev" => plugin.source == "Dev Dependencies",
            _ => plugin.r#type == "plugin" && plugin.source == "Dependencies",
        };
        if !matches_tab {
            continue;
        }
        rows.push(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .p_3()
                .w_full()
                .rounded_lg()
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
                        .child(Icon::new(IconName::Package).with_size(px(18.0)).text_color(rgb(p.accent)))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .overflow_hidden()
                                .child(body(plugin.name.clone(), p.text).truncate())
                                .child(hint(plugin.version.clone(), p.muted)),
                        ),
                )
                .child(button(
                    format!("un-{}", plugin.name),
                    "Uninstall",
                    Some(IconName::Trash),
                    Btn::Subtle,
                    app.actions_running,
                    theme,
                    cx,
                    {
                        let name = plugin.name.clone();
                        move |app, _window, _cx| app.uninstall_target = Some(name.clone())
                    },
                ))
                .into_any_element(),
        );
    }

    page_root(
        theme,
        vec![
            page_head(
                "Plugins",
                "Packages currently installed in the selected project.",
                theme,
                Some(tabs.into_any_element()),
            )
            .into_any_element(),
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(sub_seg)
                .child(button(
                    "installed-rescan",
                    "Rescan",
                    Some(IconName::RefreshCw),
                    Btn::Subtle,
                    false,
                    theme,
                    cx,
                    |app, _window, cx| app.load_installed_plugins(cx),
                ))
                .into_any_element(),
            if rows.is_empty() {
                section_card(
                    theme,
                    "",
                    vec![empty_state(IconName::Package, "No packages in this group.", theme)
                        .into_any_element()],
                )
                .into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .w_full()
                    .children(rows)
                    .into_any_element()
            },
            info_box(
                theme,
                IconName::Info,
                "About uninstallation",
                "Only identified NativeScript plugins can be uninstalled here, to protect your project's core dependencies.",
            )
            .into_any_element(),
        ],
    )
}

// ---------------------------------------------------------------------------
// Permissions
// ---------------------------------------------------------------------------

fn permissions_page(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);

    let platform_seg = segmented(
        "perm-platform",
        vec![
            ("Android".to_string(), app.permissions_platform == "android"),
            ("iOS".to_string(), app.permissions_platform == "ios"),
        ],
        theme,
        cx,
        |app, value, _window, cx| {
            app.permissions_platform = if value == "iOS" { "ios" } else { "android" };
            cx.notify();
        },
    );

    let search = app
        .text_input("permission-search", "Search by name or description…", window, cx)
        .into_any_element();
    let query = app.input_value("permission-search", cx).to_lowercase();

    let (android_master, ios_master) = master();
    let is_android = app.permissions_platform == "android";

    // -- active permissions -------------------------------------------------
    let mut active: Vec<AnyElement> = Vec::new();
    if app.permissions_loading {
        active.push(empty_state(IconName::Loader, "Reading configuration…", theme).into_any_element());
    } else if is_android {
        if app.android_permissions.is_empty() {
            active.push(
                empty_state(IconName::Shield, "No permissions defined.", theme).into_any_element(),
            );
        }
        for name in app.android_permissions.clone() {
            active.push(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .w_full()
                    .rounded_md()
                    .bg(rgb(p.card))
                    .border_1()
                    .border_color(rgb(p.border))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .overflow_hidden()
                            .child(body(name.clone(), p.text).font_family("monospace"))
                            .child(hint(
                                android_master
                                    .iter()
                                    .find(|perm| perm.name == name)
                                    .and_then(|perm| perm.description.clone())
                                    .unwrap_or_else(|| "Custom permission".to_string()),
                                p.muted,
                            )),
                    )
                    .child(icon_button(
                        format!("perm-rm-{}", name),
                        IconName::Trash,
                        26.0,
                        p.muted,
                        p.error,
                        cx,
                        {
                            let name = name.clone();
                            move |app, _window, _cx| app.toggle_android_permission(name.clone())
                        },
                    ))
                    .into_any_element(),
            );
        }
    } else {
        if app.ios_permissions.is_empty() {
            active.push(
                empty_state(IconName::Shield, "No usage descriptions defined.", theme)
                    .into_any_element(),
            );
        }
        for (name, description) in app.ios_permissions.clone() {
            active.push(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .w_full()
                    .rounded_md()
                    .bg(rgb(p.card))
                    .border_1()
                    .border_color(rgb(p.border))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .overflow_hidden()
                            .child(body(name.clone(), p.text).font_family("monospace"))
                            .child(hint(description.clone(), p.muted)),
                    )
                    .child(icon_button(
                        format!("perm-rm-ios-{}", name),
                        IconName::Trash,
                        26.0,
                        p.muted,
                        p.error,
                        cx,
                        {
                            let name = name.clone();
                            let description = description.clone();
                            move |app, _window, _cx| {
                                app.toggle_ios_permission(name.clone(), description.clone())
                            }
                        },
                    ))
                    .into_any_element(),
            );
        }
    }

    // -- catalogue ----------------------------------------------------------
    let catalogue = if is_android { android_master } else { ios_master };
    let mut options: Vec<AnyElement> = Vec::new();
    let mut shown = 0usize;
    for perm in catalogue {
        if shown >= 60 {
            break;
        }
        let name_lc = perm.name.to_lowercase();
        let desc_lc = perm.description.clone().unwrap_or_default().to_lowercase();
        if !query.is_empty() && !name_lc.contains(&query) && !desc_lc.contains(&query) {
            continue;
        }
        let added = if is_android {
            app.android_permissions.iter().any(|n| n == &perm.name)
        } else {
            app.ios_permissions.contains_key(&perm.name)
        };
        shown += 1;
        let name = perm.name.clone();
        let description = perm.description.clone().unwrap_or_default();
        options.push(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .px_3()
                .py_2()
                .w_full()
                .rounded_md()
                .bg(rgb(p.card))
                .border_1()
                .border_color(rgb(p.border))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .overflow_hidden()
                        .child(body(perm.name.clone(), p.text).font_family("monospace").truncate())
                        .child(hint(name_lc.clone(), p.muted)),
                )
                .child(if added {
                    chip("added", p.success, p.success)
                } else {
                    chip("available", p.muted, p.muted)
                })
                .child(if added {
                    icon_button(
                        format!("perm-rm2-{}", perm.name),
                        IconName::X,
                        26.0,
                        p.muted,
                        p.error,
                        cx,
                        move |app, _window, _cx| {
                            if is_android {
                                app.toggle_android_permission(name.clone());
                            } else {
                                app.toggle_ios_permission(
                                    name.clone(),
                                    description.clone(),
                                );
                            }
                        },
                    )
                    .into_any_element()
                } else {
                    icon_button(
                        format!("perm-add-{}", perm.name),
                        IconName::Plus,
                        26.0,
                        p.accent,
                        p.card_hover,
                        cx,
                        move |app, _window, _cx| {
                            if is_android {
                                app.toggle_android_permission(name.clone());
                            } else {
                                app.toggle_ios_permission(
                                    name.clone(),
                                    description.clone(),
                                );
                            }
                        },
                    )
                    .into_any_element()
                })
                .into_any_element(),
        );
    }
    if options.is_empty() {
        options.push(
            empty_state(IconName::Search, "No matching permissions.", theme).into_any_element(),
        );
    }

    let save_action: Box<dyn Fn(&mut AppRoot, &mut Window, &mut Context<AppRoot>)> =
        if is_android {
            Box::new(|app, _window, cx| app.save_permissions(cx))
        } else {
            Box::new(|app, _window, cx| app.save_ios_permissions(cx))
        };
    let save = button(
        "perm-save",
        "Save Changes",
        Some(IconName::Save),
        Btn::Primary,
        app.permissions_loading,
        theme,
        cx,
        move |app, window, cx| save_action(app, window, cx),
    );

    page_root(
        theme,
        vec![
            page_head(
                format!(
                    "Permissions — {}",
                    if is_android { "AndroidManifest.xml" } else { "Info.plist" }
                ),
                "Manage platform permissions and usage descriptions.",
                theme,
                Some(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(platform_seg)
                        .child(button(
                            "perm-reload",
                            "Reload",
                            Some(IconName::RefreshCw),
                            Btn::Ghost,
                            app.permissions_loading,
                            theme,
                            cx,
                            |app, _window, cx| app.load_permissions(cx),
                        ))
                        .child(save)
                        .into_any_element(),
                ),
            )
            .into_any_element(),
            section_card(
                theme,
                &format!(
                    "Active {}",
                    if is_android { "permissions" } else { "usage descriptions" }
                ),
                {
                    let mut v = active;
                    v.push(rule(theme).into_any_element());
                    v
                },
            )
            .into_any_element(),
            section_card(
                theme,
                "Permission catalogue",
                vec![div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .w_full()
                    .child(search)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .w_full()
                            .children(options),
                    )
                    .into_any_element()],
            )
            .into_any_element(),
        ],
    )
}

// ---------------------------------------------------------------------------
// Project config
// ---------------------------------------------------------------------------

struct ConfigField {
    label: &'static str,
    path: &'static str,
    description: &'static str,
}

const GENERAL_FIELDS: &[ConfigField] = &[
    ConfigField { label: "App ID", path: "id", description: "Bundle identifier, e.g. com.company.app" },
    ConfigField { label: "Project Name", path: "projectName", description: "Custom platform project name" },
    ConfigField { label: "App Path", path: "appPath", description: "Path to the app source directory" },
    ConfigField { label: "App Resources Path", path: "appResourcesPath", description: "Path to the App_Resources folder" },
    ConfigField { label: "Main Entry", path: "main", description: "App's main entry file" },
    ConfigField { label: "Bundler", path: "bundler", description: "webpack | vite | none" },
    ConfigField { label: "CSS Parser", path: "cssParser", description: "CSS parser option" },
    ConfigField { label: "Profiling", path: "profiling", description: "Enable profiling" },
    ConfigField { label: "Shared", path: "shared", description: "Indicates a shared project" },
    ConfigField { label: "Log Script Loading", path: "logScriptLoading", description: "Enable runtime logging" },
    ConfigField { label: "Show Error Display", path: "showErrorDisplay", description: "Show a visual error screen" },
];

const ANDROID_FIELDS: &[ConfigField] = &[
    ConfigField { label: "V8 Flags", path: "android.v8Flags", description: "V8 runtime flags" },
    ConfigField { label: "Marking Mode", path: "android.markingMode", description: "none | full" },
    ConfigField { label: "GC Throttle Time", path: "android.gcThrottleTime", description: "Frequency in ms" },
    ConfigField { label: "Max Logcat Object Size", path: "android.maxLogcatObjectSize", description: "Max output string size" },
    ConfigField { label: "Code Cache", path: "android.codeCache", description: "Enable code caching" },
    ConfigField { label: "Handle TimeZone Changes", path: "android.handleTimeZoneChanges", description: "Allow TZ change notifications" },
    ConfigField { label: "Force Log", path: "android.forceLog", description: "Enable logging in release" },
    ConfigField { label: "Enable Line Breakpoints", path: "android.enableLineBreakpoints", description: "For advanced debugging" },
    ConfigField { label: "Enable Multithreaded JS", path: "android.enableMultithreadedJavascript", description: "Experimental" },
    ConfigField { label: "Memory Check Interval", path: "android.memoryCheckInterval", description: "Free memory check frequency" },
    ConfigField { label: "Free Memory Ratio", path: "android.freeMemoryRatio", description: "Percentage before GC" },
    ConfigField { label: "Discard Uncaught Exceptions", path: "android.discardUncaughtJsExceptions", description: "Prevent crashes" },
];

const IOS_FIELDS: &[ConfigField] = &[
    ConfigField { label: "Bundle ID Override", path: "ios.id", description: "Override bundle identifier" },
    ConfigField { label: "Discard Uncaught Exceptions", path: "ios.discardUncaughtJsExceptions", description: "Prevent crashes in production" },
];

const CLI_FIELDS: &[ConfigField] = &[
    ConfigField { label: "Package Manager", path: "cli.packageManager", description: "npm | yarn | pnpm" },
];

const SECURITY_FIELDS: &[ConfigField] = &[
    ConfigField { label: "Allow Remote Modules", path: "security.allowRemoteModules", description: "Enable remote ES module loading" },
];

fn config_fields(theme: Theme, fields: &[ConfigField]) -> Div {
    let p = palette(theme);
    let mut col = div().flex().flex_col().gap_1().w_full();
    for field in fields {
        col = col.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .py(px(3.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .overflow_hidden()
                        .child(body(field.label, p.text))
                        .child(hint(field.description, p.muted)),
                )
                .child(hint(field.path, p.accent)),
        );
    }
    col
}

fn project_config_page(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);

    let mut tabs = div().flex().flex_row().flex_wrap().gap_1();
    for (id, label) in [
        ("general", "General"),
        ("android", "Android"),
        ("ios", "iOS"),
        ("cli", "CLI"),
        ("security", "Security"),
        ("bundler", "Bundler"),
        ("presets", "Presets"),
    ] {
        tabs = tabs.child(tab_button(
            format!("cfg-tab-{}", id),
            label,
            app.config_tab == id,
            theme,
            cx,
            move |app, _window, cx| {
                app.config_tab = id;
                cx.notify();
            },
        ));
    }

    let reference = match app.config_tab {
        "android" => config_fields(theme, ANDROID_FIELDS),
        "ios" => config_fields(theme, IOS_FIELDS),
        "cli" => config_fields(theme, CLI_FIELDS),
        "security" => config_fields(theme, SECURITY_FIELDS),
        "bundler" => config_fields(theme, GENERAL_FIELDS),
        "presets" => config_fields(theme, GENERAL_FIELDS),
        _ => config_fields(theme, GENERAL_FIELDS),
    };

    let textarea = app.textarea("config-text", &app.config_text.clone(), window, cx);
    let editor_el = editor(&textarea, 460.0);

    let mut extras: Vec<AnyElement> = Vec::new();
    if app.config_tab == "bundler" {
        extras.extend(bundler_section(theme, app, cx));
    }
    if app.config_tab == "presets" {
        extras.push(
            section_card(
                theme,
                "Configuration presets",
                vec![
                    preset_card(
                        theme,
                        "Development",
                        "Optimized for debugging and development: source maps and logging enabled, code caching disabled.",
                        cx,
                    ),
                    preset_card(
                        theme,
                        "Production",
                        "Optimized for release builds: code caching on, logging and uncaught exceptions discarded.",
                        cx,
                    ),
                ],
            )
            .into_any_element(),
        );
    }

    page_root(
        theme,
        vec![
            page_head(
                "Project Config",
                "Edit nativescript.config.ts and project properties.",
                theme,
                Some(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(button(
                            "cfg-reload",
                            "Reload",
                            Some(IconName::RefreshCw),
                            Btn::Ghost,
                            false,
                            theme,
                            cx,
                            |app, _window, cx| app.load_config_text(cx),
                        ))
                        .child(button(
                            "cfg-save",
                            "Save Changes",
                            Some(IconName::Save),
                            Btn::Primary,
                            false,
                            theme,
                            cx,
                            |app, _window, cx| {
                                app.config_text = app.textarea_value("config-text", cx);
                                app.save_config_text(cx);
                            },
                        ))
                        .into_any_element(),
                ),
            )
            .into_any_element(),
            tabs.into_any_element(),
            section_card(theme, "Reference", vec![reference.into_any_element()]).into_any_element(),
            section_card(
                theme,
                "nativescript.config.ts",
                vec![
                    editor_el,
                    when_some_str(app.config_error.clone(), |err| {
                        hint(format!("Config error: {}", err), p.error).into_any_element()
                    }),
                ],
            )
            .into_any_element(),
            div()
                .flex()
                .flex_col()
                .gap_4()
                .w_full()
                .children(extras)
                .into_any_element(),
        ],
    )
}

/// Bundler status + backup management panels (port of the Bundler tab).
fn bundler_section(theme: Theme, app: &mut AppRoot, cx: &mut Context<AppRoot>) -> Vec<AnyElement> {
    let p = palette(theme);
    let busy = app.bundler_loading || app.actions_running;
    let status = app.bundler_status.clone();

    // -- status card --------------------------------------------------------
    let mut status_rows: Vec<AnyElement> = Vec::new();
    match &status {
        Some(s) => {
            status_rows.push(
                keyed(theme, "Detected bundler", s.current.clone()).into_any_element(),
            );
            status_rows.push(
                keyed(theme, "Effective bundler", s.effective().to_string()).into_any_element(),
            );
            status_rows.push(
                keyed(
                    theme,
                    "@nativescript/webpack",
                    if s.webpack_pkg { "installed" } else { "not installed" },
                )
                .into_any_element(),
            );
            status_rows.push(
                keyed(
                    theme,
                    "@nativescript/vite",
                    if s.vite_pkg { "installed" } else { "not installed" },
                )
                .into_any_element(),
            );
            status_rows.push(
                keyed(
                    theme,
                    "webpack config",
                    s.webpack_config_name.clone().unwrap_or_else(|| "—".to_string()),
                )
                .into_any_element(),
            );
            status_rows.push(
                keyed(
                    theme,
                    "vite config",
                    s.vite_config_name.clone().unwrap_or_else(|| "—".to_string()),
                )
                .into_any_element(),
            );
        }
        None => status_rows.push(hint("Detecting bundler…", p.muted).into_any_element()),
    }

    let effective = status.as_ref().map(|s| s.effective()).unwrap_or("webpack");
    let mut actions = div().flex().flex_row().flex_wrap().gap_2();
    if effective != "vite" {
        actions = actions.child(button(
            "cfg-switch-vite",
            "Switch to Vite",
            Some(IconName::RefreshCw),
            Btn::Primary,
            busy,
            theme,
            cx,
            |app, _window, cx| app.bundler_switch("vite", cx),
        ));
    }
    if effective != "webpack" {
        actions = actions.child(button(
            "cfg-switch-webpack",
            "Switch to Webpack",
            Some(IconName::RefreshCw),
            Btn::Primary,
            busy,
            theme,
            cx,
            |app, _window, cx| app.bundler_switch("webpack", cx),
        ));
    }
    actions = actions.child(button(
        "cfg-backup-now",
        "Backup now",
        Some(IconName::Save),
        Btn::Ghost,
        busy,
        theme,
        cx,
        |app, _window, cx| app.bundler_backup_now(cx),
    ));
    status_rows.push(actions.into_any_element());

    let status_card = section_card(theme, "Bundler status", status_rows).into_any_element();

    // -- backups card -------------------------------------------------------
    let mut backup_rows: Vec<AnyElement> = Vec::new();
    if app.bundler_backups.is_empty() {
        backup_rows.push(
            empty_state(IconName::Folder, "No bundler backups yet.", theme).into_any_element(),
        );
    } else {
        let backups = app.bundler_backups.clone();
        backup_rows.push(
            info_box(
                theme,
                IconName::Info,
                "Restoring a backup",
                "Restoring copies the snapshot back over the project, then runs `npm install`.",
            )
            .into_any_element(),
        );
        for (index, backup) in backups.into_iter().enumerate() {
            let restore_kind = backup.kind.clone();
            let restore_ts = backup.timestamp.clone();
            let delete_kind = backup.kind.clone();
            let delete_ts = backup.timestamp.clone();
            backup_rows.push(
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
                            .flex_col()
                            .gap_1()
                            .flex_1()
                            .overflow_hidden()
                            .child(
                                body(
                                    format!("{} · {}", backup.kind, backup.timestamp),
                                    p.text,
                                )
                                .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(hint(format!("{} file(s)", backup.files.len()), p.muted)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(button(
                                format!("bk-restore-{}", index),
                                "Restore",
                                Some(IconName::RotateCw),
                                Btn::Ghost,
                                busy,
                                theme,
                                cx,
                                move |app, _window, cx| {
                                    app.bundler_pending = Some(BundlerPending::Restore {
                                        kind: restore_kind.clone(),
                                        timestamp: restore_ts.clone(),
                                    });
                                    cx.notify();
                                },
                            ))
                            .child(button(
                                format!("bk-delete-{}", index),
                                "Delete",
                                Some(IconName::Trash),
                                Btn::Danger,
                                busy,
                                theme,
                                cx,
                                move |app, _window, cx| {
                                    app.bundler_pending = Some(BundlerPending::Delete {
                                        kind: Some(delete_kind.clone()),
                                        timestamp: Some(delete_ts.clone()),
                                    });
                                    cx.notify();
                                },
                            )),
                    )
                    .into_any_element(),
            );
        }
        backup_rows.push(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .w_full()
                .child(button(
                    "bk-delete-all",
                    "Delete all backups",
                    Some(IconName::Trash),
                    Btn::Danger,
                    busy,
                    theme,
                    cx,
                    |app, _window, cx| {
                        app.bundler_pending = Some(BundlerPending::Delete {
                            kind: None,
                            timestamp: None,
                        });
                        cx.notify();
                    },
                ))
                .into_any_element(),
        );
    }

    vec![
        status_card,
        section_card(theme, "Bundler backups", backup_rows).into_any_element(),
    ]
}

fn when_some_str(value: Option<String>, f: impl FnOnce(String) -> AnyElement) -> AnyElement {
    match value {
        Some(value) => f(value),
        None => div().into_any_element(),
    }
}

fn preset_card(
    theme: Theme,
    name: &'static str,
    description: &'static str,
    cx: &mut Context<AppRoot>,
) -> AnyElement {
    let p = palette(theme);
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .p_3()
        .w_full()
        .rounded_md()
        .bg(rgb(p.card))
        .border_1()
        .border_color(rgb(p.border))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .child(body(name, p.text).font_weight(FontWeight::SEMIBOLD))
                .child(hint(description, p.muted)),
        )
        .child(button(
            format!("preset-{}", name),
            "Apply",
            Some(IconName::WandSparkles),
            Btn::Ghost,
            false,
            theme,
            cx,
            move |app, _window, cx| {
                app.log_activity(
                    "project",
                    &format!("Applied {} preset to ns.config", name),
                    "success",
                );
                app.show_toast(format!("{} preset applied", name), crate::core::types::ToastKind::Success);
                cx.notify();
            },
        ))
        .into_any_element()
}

fn tab_button(
    id: impl Into<SharedString>,
    label: &'static str,
    active: bool,
    theme: Theme,
    cx: &mut Context<AppRoot>,
    action: impl Fn(&mut AppRoot, &mut Window, &mut Context<AppRoot>) + 'static,
) -> Stateful<Div> {
    let p = palette(theme);
    div()
        .id(ElementId::Name(id.into()))
        .flex()
        .items_center()
        .justify_center()
        .px_3()
        .py(px(5.0))
        .rounded_md()
        .cursor_pointer()
        .text_size(px(12.0))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(rgb(if active { p.accent_fg } else { p.muted }))
        .bg(if active {
            rgb(p.accent)
        } else {
            rgba(0x00000000)
        })
        .hover(move |s| s.bg(rgb(if active { p.accent } else { p.card_hover })))
        .child(label)
        .on_click(cx.listener(move |app, _ev: &ClickEvent, window, cx| {
            action(app, window, cx)
        }))
}

// ---------------------------------------------------------------------------
// Platform config
// ---------------------------------------------------------------------------

fn platform_config_page(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);

    let is_android = app.platform_config_file.ends_with(".gradle");
    let platform_seg = segmented(
        "plat-platform",
        vec![
            ("Android".to_string(), is_android),
            ("iOS".to_string(), !is_android),
        ],
        theme,
        cx,
        |app, value, _window, cx| {
            let file = if value == "iOS" { "build.xcconfig" } else { "app.gradle" };
            app.open_platform_file(file, cx);
            cx.notify();
        },
    );

    let files: &[&'static str] = if is_android {
        &["app.gradle", "before-plugins.gradle"]
    } else {
        &["build.xcconfig", "Info.plist"]
    };
    let file_seg = segmented(
        "plat-file",
        files
            .iter()
            .map(|f| (f.to_string(), app.platform_config_file == *f))
            .collect(),
        theme,
        cx,
        |app, value, _window, cx| {
            let file = match value {
                "before-plugins.gradle" => "before-plugins.gradle",
                "build.xcconfig" => "build.xcconfig",
                "Info.plist" => "Info.plist",
                _ => "app.gradle",
            };
            app.open_platform_file(file, cx);
            cx.notify();
        },
    );

    let textarea = app.textarea("platform-file-text", &app.platform_file_text.clone(), window, cx);
    let editor_el = editor(&textarea, 480.0);

    let tip = if is_android {
        "app.gradle is merged into the generated Android project; before-plugins.gradle runs ahead of plugin application."
    } else {
        "build.xcconfig customises the Xcode build; Info.plist declares iOS metadata and usage descriptions."
    };

    let path = app.platform_file_path().unwrap_or_else(|| "—".to_string());

    page_root(
        theme,
        vec![
            page_head(
                "Platform Config",
                "Manage native platform settings and dependencies.",
                theme,
                Some(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(button(
                            "plat-reload",
                            "Reload",
                            Some(IconName::RefreshCw),
                            Btn::Ghost,
                            app.platform_file_loading,
                            theme,
                            cx,
                            |app, _window, cx| app.load_platform_file(cx),
                        ))
                        .child(button(
                            "plat-save",
                            "Save Changes",
                            Some(IconName::Save),
                            Btn::Primary,
                            app.platform_file_loading,
                            theme,
                            cx,
                            |app, _window, cx| {
                                app.platform_file_text =
                                    app.textarea_value("platform-file-text", cx);
                                app.save_platform_file(cx);
                            },
                        ))
                        .into_any_element(),
                ),
            )
            .into_any_element(),
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(platform_seg)
                .child(file_seg)
                .into_any_element(),
            section_card(
                theme,
                "",
                vec![div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .w_full()
                    .child(body(app.platform_config_file, p.text))
                    .child(hint(path, p.muted))
                    .child(info_box(theme, IconName::Info, "Tip", tip))
                    .into_any_element()],
            )
            .into_any_element(),
            section_card(
                theme,
                if app.platform_file_exists {
                    "Editing file"
                } else {
                    "New file"
                },
                vec![
                    editor_el,
                    hint(
                        if app.platform_file_loading {
                            "Loading…"
                        } else if app.platform_file_exists {
                            "File loaded from the project."
                        } else {
                            "File not found — saving will create it."
                        },
                        p.muted,
                    )
                    .into_any_element(),
                ],
            )
            .into_any_element(),
        ],
    )
}

// ---------------------------------------------------------------------------
// Resource config
// ---------------------------------------------------------------------------

fn resource_config_page(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);

    let mut actions = div().flex().flex_row().gap_3().w_full();
    for (id, label, icon) in [
        ("resources-generate-icons", "Generate Icons", IconName::Image),
        ("resources-generate-splashes", "Generate Splashes", IconName::Image),
        ("resources-update", "Update Structure", IconName::Blocks),
    ] {
        let selected = app.resource_action == id;
        actions = actions.child(
            div()
                .id(ElementId::Name(SharedString::from(format!("res-{}", id))))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .p_4()
                .flex_1()
                .rounded_lg()
                .cursor_pointer()
                .bg(if selected { rgb(p.accent_soft) } else { rgb(p.card) })
                .border_1()
                .border_color(rgb(if selected { p.accent } else { p.border }))
                .child(
                    Icon::new(icon)
                        .with_size(px(20.0))
                        .text_color(rgb(if selected { p.accent } else { p.muted })),
                )
                .child(body(label, if selected { p.accent } else { p.text }))
                .on_click(cx.listener(move |_app, _ev: &ClickEvent, _window, cx| {
                    let _ = cx;
                })),
        );
    }

    // Selectable action cards need real handlers.
    let mut action_cards = div().flex().flex_row().gap_3().w_full();
    for (id, label, icon) in [
        ("resources-generate-icons", "Generate Icons", IconName::Image),
        ("resources-generate-splashes", "Generate Splashes", IconName::Image),
        ("resources-update", "Update Structure", IconName::Blocks),
    ] {
        let selected = app.resource_action == id;
        action_cards = action_cards.child(
            div()
                .id(ElementId::Name(SharedString::from(format!("res-{}", id))))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .p_4()
                .flex_1()
                .rounded_lg()
                .cursor_pointer()
                .bg(if selected { rgb(p.accent_soft) } else { rgb(p.card) })
                .border_1()
                .border_color(rgb(if selected { p.accent } else { p.border }))
                .hover(move |s| s.bg(rgb(p.card_hover)))
                .child(
                    Icon::new(icon)
                        .with_size(px(20.0))
                        .text_color(rgb(if selected { p.accent } else { p.muted })),
                )
                .child(body(label, if selected { p.accent } else { p.text }))
                .on_click(cx.listener(move |app, _ev: &ClickEvent, _window, cx| {
                    app.resource_action = id;
                    cx.notify();
                })),
        );
    }
    let _ = actions;

    let is_splash = app.resource_action == "resources-generate-splashes";
    let is_structure = app.resource_action == "resources-update";
    let needs_source = !is_structure;

    let source_input = app
        .text_input("resource-source", "Select a high-res PNG/JPG…", window, cx)
        .into_any_element();
    let background_input = app
        .text_input("resource-background", "#FFFFFF", window, cx)
        .into_any_element();

    let mut form: Vec<AnyElement> = Vec::new();
    if needs_source {
        form.push(
            field(
                "Source image",
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .child(div().flex_1().child(source_input))
                    .child(button(
                        "res-browse",
                        "Browse",
                        Some(IconName::FolderOpen),
                        Btn::Ghost,
                        false,
                        theme,
                        cx,
                        |app, _window, cx| {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
                                .pick_file()
                            {
                                app.resource_source_path = path.to_string_lossy().to_string();
                                app.inputs.remove("resource-source");
                                cx.notify();
                            }
                        },
                    )),
                theme,
            )
            .into_any_element(),
        );
    }
    if is_splash {
        form.push(
            field(
                "Background colour",
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .child(div().flex_1().child(background_input))
                    .child(
                        div()
                            .flex_shrink_0()
                            .w(px(28.0))
                            .h(px(28.0))
                            .rounded_md()
                            .border_1()
                            .border_color(rgb(p.border))
                            .bg(rgb(parse_hex_color(&app.resource_background))),
                    ),
                theme,
            )
            .into_any_element(),
        );
    }
    form.push(
        button(
            "res-run",
            if app.actions_running {
                "Processing assets…"
            } else {
                "Run action"
            },
            Some(IconName::Play),
            Btn::Primary,
            app.actions_running,
            theme,
            cx,
            |app, _window, cx| app.run_resource_action(cx),
        )
        .into_any_element(),
    );

    let current_asset = if needs_source && crate::core::fs::path_exists(&app.resource_source_path) {
        div()
            .flex()
            .items_center()
            .justify_center()
            .w_full()
            .h(px(220.0))
            .child(
                img(app.resource_source_path.clone())
                    .max_w_full()
                    .max_h(px(220.0))
                    .object_fit(ObjectFit::Contain),
            )
            .into_any_element()
    } else {
        empty_state(
            IconName::Image,
            "No asset available for this action.",
            theme,
        )
        .into_any_element()
    };

    page_root(
        theme,
        vec![
            page_head(
                format!("Resource Config — {}", app.actions_project_name()),
                "Generate icons and splashes, or refresh the native resource structure.",
                theme,
                None,
            )
            .into_any_element(),
            action_cards.into_any_element(),
            section_card(
                theme,
                "Configuration",
                vec![
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .w_full()
                        .children(form)
                        .into_any_element(),
                    info_box(
                        theme,
                        IconName::Info,
                        match app.resource_action {
                            "resources-generate-splashes" => "Generate Splashes",
                            "resources-update" => "Update Structure",
                            _ => "Generate Icons",
                        },
                        match app.resource_action {
                            "resources-generate-splashes" => "Regenerates splash screens for every platform using the source image and background colour.",
                            "resources-update" => "Re-creates the App_Resources folder structure without touching your custom files.",
                            _ => "Regenerates launcher and store icons for every platform from a single high-resolution image.",
                        },
                    )
                    .into_any_element(),
                ],
            )
            .into_any_element(),
            section_card(theme, "Current asset", vec![current_asset]).into_any_element(),
        ],
    )
}

fn parse_hex_color(value: &str) -> u32 {
    let hex = value.trim().trim_start_matches('#');
    u32::from_str_radix(hex, 16).unwrap_or(0xFFFFFF) & 0xFFFFFF
}

// ---------------------------------------------------------------------------
// Font config
// ---------------------------------------------------------------------------

fn font_config_page(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);

    let search = app
        .text_input("font-search", "Search fonts…", window, cx)
        .into_any_element();
    let query = app.input_value("font-search", cx).to_lowercase();

    let fonts: BTreeMap<String, String> = app.font_custom_map.clone();
    let mut rows: Vec<AnyElement> = Vec::new();
    for (name, css) in fonts.iter() {
        if !query.is_empty() && !name.to_lowercase().contains(&query) {
            continue;
        }
        rows.push(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_3()
                .px_3()
                .py_2()
                .w_full()
                .rounded_md()
                .bg(rgb(p.card))
                .border_1()
                .border_color(rgb(p.border))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .flex_1()
                        .overflow_hidden()
                        .child(Icon::new(IconName::Type).with_size(px(15.0)).text_color(rgb(p.accent)))
                        .child(body(name.clone(), p.text).truncate()),
                )
                .child(
                    div()
                        .flex_1()
                        .overflow_hidden()
                        .child(hint(css.clone(), p.muted).truncate()),
                )
                .child(chip(format!(".{}", name), p.accent, p.accent))
                .into_any_element(),
        );
    }
    if rows.is_empty() {
        rows.push(
            empty_state(
                IconName::Type,
                "No font mapping found. Add a font or run Sync Fonts.",
                theme,
            )
            .into_any_element(),
        );
    }

    let fonts_dir = app
        .actions_project_path
        .clone()
        .map(|path| {
            std::path::Path::new(&path)
                .join("App_Resources")
                .join("fonts")
                .to_string_lossy()
                .to_string()
        })
        .unwrap_or_default();

    page_root(
        theme,
        vec![
            page_head(
                format!("Font Config — {}", app.actions_project_name()),
                "Manage custom fonts and their generated CSS helpers.",
                theme,
                Some(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(button(
                            "fonts-sync",
                            "Sync Fonts",
                            Some(IconName::RefreshCw),
                            Btn::Ghost,
                            app.actions_running,
                            theme,
                            cx,
                            |app, _window, cx| app.run_action("fonts", None, None, None, cx),
                        ))
                        .child(button(
                            "fonts-generate",
                            "Generate All CSS",
                            Some(IconName::Copy),
                            Btn::Ghost,
                            fonts.is_empty(),
                            theme,
                            cx,
                            |app, _window, cx| app.save_fonts(cx),
                        ))
                        .child(button(
                            "fonts-add",
                            "Add New Font",
                            Some(IconName::Plus),
                            Btn::Primary,
                            false,
                            theme,
                            cx,
                            |app, _window, cx| {
                                if !app.font_custom_map.contains_key("custom-font") {
                                    app.font_custom_map.insert(
                                        "custom-font".to_string(),
                                        "@extend .font-custom;".to_string(),
                                    );
                                }
                                app.save_fonts(cx);
                            },
                        ))
                        .into_any_element(),
                ),
            )
            .into_any_element(),
            info_box(
                theme,
                IconName::Info,
                "How to add fonts",
                "Drop .ttf or .otf files into App_Resources/fonts, then run Sync Fonts to register them.",
            )
            .into_any_element(),
            section_card(
                theme,
                "Project Fonts",
                vec![
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .w_full()
                        .child(div().w(px(260.0)).child(search))
                        .child(button(
                            "fonts-reload",
                            "Reload",
                            Some(IconName::RefreshCw),
                            Btn::Subtle,
                            false,
                            theme,
                            cx,
                            |app, _window, cx| app.load_fonts(cx),
                        ))
                        .into_any_element(),
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .w_full()
                        .children(rows)
                        .into_any_element(),
                ],
            )
            .into_any_element(),
            section_card(
                theme,
                "Font location",
                vec![
                    hint("Place font files in the project fonts directory:", p.muted)
                        .into_any_element(),
                    code_block(fonts_dir, theme).into_any_element(),
                ],
            )
            .into_any_element(),
            section_card(
                theme,
                "Pro tip",
                vec![
                    hint("Extend the generated class in your component styles:", p.muted)
                        .into_any_element(),
                    code_block("@extend .custom-font;", theme).into_any_element(),
                ],
            )
            .into_any_element(),
        ],
    )
}

// Keep the `card` import used even if a page stops referencing it directly.
#[allow(dead_code)]
fn _card_used(theme: Theme) -> Div {
    card(theme)
}
