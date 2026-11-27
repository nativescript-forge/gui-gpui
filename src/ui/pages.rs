//! Library-mode pages: Home, Projects, Create Project, Activity and Settings.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::AppRoot;
use crate::core::brand;
use crate::core::types::{Route, Theme};
use crate::core::util;
use crate::ui::{
    body, button, card, chip, dot, empty_state, heading, hint, icon_button, img, palette, rule,
    section_title, segmented, stat_tile, status_color, title, Btn,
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

fn availability_line(
    theme: Theme,
    label: &str,
    available: bool,
    reason: String,
) -> AnyElement {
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
// Router
// ---------------------------------------------------------------------------

pub fn render(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let p = palette(app.theme);
    let scroll = app.content_scroll.clone();
    let page = match app.route {
        Route::Create => create_page(app, window, cx),
        Route::Projects => projects_page(app, window, cx),
        Route::Activity => activity_page(app, window, cx),
        Route::Settings => settings_page(app, window, cx),
        _ => home_page(app, window, cx),
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .overflow_hidden()
        .bg(rgb(p.bg))
        .child(
            div()
                .id("page-scroll")
                .flex_1()
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .child(page),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Home
// ---------------------------------------------------------------------------

fn home_page(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let p = palette(app.theme);
    let theme = app.theme;

    let platform_count = app
        .platform_status
        .android
        .available as usize
        + app.platform_status.ios.available as usize;

    let stats = div()
        .flex()
        .flex_row()
        .gap_3()
        .w_full()
        .child(stat_tile(
            "Projects in library",
            app.projects.len().to_string(),
            IconName::FolderOpen,
            p.accent,
            theme,
        ))
        .child(stat_tile(
            "Platforms ready",
            format!("{} / 2", platform_count),
            IconName::Monitor,
            p.info,
            theme,
        ))
        .child(stat_tile(
            "NativeScript CLI",
            if app.resolved_cli.is_some() {
                "detected"
            } else {
                "missing"
            },
            IconName::Terminal,
            if app.resolved_cli.is_some() {
                p.success
            } else {
                p.error
            },
            theme,
        ))
        .child(stat_tile(
            "Doctor checks",
            app.settings_checks.len().to_string(),
            IconName::Activity,
            p.warning,
            theme,
        ));

    let quick = div()
        .flex()
        .flex_row()
        .gap_2()
        .flex_wrap()
        .child(button(
            "home-create",
            "Create Project",
            Some(IconName::Plus),
            Btn::Primary,
            false,
            theme,
            cx,
            |app, _window, cx| app.navigate(Route::Create, cx),
        ))
        .child(button(
            "home-add",
            "Import Folder",
            Some(IconName::FolderOpen),
            Btn::Ghost,
            false,
            theme,
            cx,
            |app, _window, cx| app.browse_and_add_project(cx),
        ))
        .child(button(
            "home-scan",
            "Scan Folder",
            Some(IconName::Search),
            Btn::Ghost,
            false,
            theme,
            cx,
            |app, _window, cx| app.scan_and_discover_projects(cx),
        ))
        .child(button(
            "home-doctor",
            "Run Doctor",
            Some(IconName::Activity),
            Btn::Subtle,
            false,
            theme,
            cx,
            |app, _window, cx| app.run_doctor(cx),
        ))
        .child(button(
            "home-about",
            "About",
            Some(IconName::Info),
            Btn::Subtle,
            false,
            theme,
            cx,
            |app, _window, _cx| app.about_modal_open = true,
        ));

    // Recent projects.
    let projects: Vec<_> = app.projects.iter().take(5).cloned().collect();
    let mut recent: Vec<AnyElement> = Vec::new();
    if projects.is_empty() {
        recent.push(
            empty_state(
                IconName::FolderOpen,
                "No projects yet — import a folder or create a new project.",
                theme,
            )
            .into_any_element(),
        );
    }
    for row in projects {
        let path = row.path.clone();
        let framework = row.framework_label();
        let row_id = row.id;
        recent.push(
            div()
                .id(ElementId::Name(SharedString::from(format!(
                    "home-proj-{}",
                    row_id
                ))))
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .p_2()
                .rounded_md()
                .cursor_pointer()
                .hover(move |s| s.bg(rgb(p.card_hover)))
                .child(img(brand::flavor_icon_path(&framework)).w(px(22.0)).h(px(22.0)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .overflow_hidden()
                        .child(body(row.name.clone(), p.text))
                        .child(hint(util::shorten_path(&path, 3), p.muted)),
                )
                .child(chip(framework, brand::flavor_color(&row.framework_label()), p.accent))
                .on_click(cx.listener(move |app, _ev: &ClickEvent, _window, cx| {
                    app.open_project_actions(path.clone(), cx);
                }))
                .into_any_element(),
        );
    }

    // Environment report.
    let report_text = app
        .system_report
        .as_ref()
        .map(|r| r.info.trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| "No system report yet — click Refresh to run `ns info`.".to_string());
    let report_short: String = report_text.chars().take(1600).collect();

    let latest_label = match (&app.latest_ns_version, app.ns_version_checking) {
        (Some(version), _) => format!("v{}", version),
        (None, true) => "checking…".to_string(),
        (None, false) => "unavailable".to_string(),
    };

    let report = section_card(
        theme,
        "System environment",
        vec![
            keyed(theme, "Latest NativeScript (npm)", latest_label).into_any_element(),
            div()
                .flex()
                .flex_row()
                .justify_end()
                .w_full()
                .child(button(
                    "home-refresh-report",
                    if app.is_refreshing_system_report {
                        "Refreshing…"
                    } else {
                        "Refresh"
                    },
                    Some(IconName::RefreshCw),
                    Btn::Subtle,
                    app.is_refreshing_system_report,
                    theme,
                    cx,
                    |app, _window, cx| app.refresh_system_report(cx),
                ))
                .into_any_element(),
            div()
                .w_full()
                .max_h(px(240.0))
                .overflow_hidden()
                .child(crate::ui::code_block(report_short, theme))
                .into_any_element(),
        ],
    );

    let platforms = section_card(
        theme,
        "Platform status",
        vec![
            availability_line(
                theme,
                "Android",
                app.platform_status.android.available,
                app.platform_status.android.reason.clone(),
            ),
            availability_line(
                theme,
                "iOS",
                app.platform_status.ios.available,
                app.platform_status.ios.reason.clone(),
            ),
        ],
    );

    let _ = window;
    page_root(
        theme,
        vec![
            page_head(
                format!("Welcome to {}", brand::APP_NAME),
                "Design, build, run and ship NativeScript apps from one place.",
                theme,
                None,
            )
            .into_any_element(),
            stats.into_any_element(),
            section_card(theme, "Quick actions", vec![quick.into_any_element()]).into_any_element(),
            section_card(theme, "Recent projects", recent).into_any_element(),
            platforms.into_any_element(),
            report.into_any_element(),
        ],
    )
}

// ---------------------------------------------------------------------------
// Projects
// ---------------------------------------------------------------------------

fn projects_page(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;

    let search_input = app
        .text_input(
            "project-search",
            "Search by name, path or framework…",
            window,
            cx,
        )
        .into_any_element();
    let query = app.input_value("project-search", cx).to_lowercase();

    let controls = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            div()
                .w(px(260.0))
                .child(search_input),
        )
        .child(button(
            "proj-add",
            "Add Folder",
            Some(IconName::FolderOpen),
            Btn::Primary,
            false,
            theme,
            cx,
            |app, _window, cx| app.browse_and_add_project(cx),
        ))
        .child(button(
            "proj-scan",
            "Scan",
            Some(IconName::Search),
            Btn::Ghost,
            false,
            theme,
            cx,
            |app, _window, cx| app.scan_and_discover_projects(cx),
        ))
        .child(button(
            "proj-refresh",
            "Refresh",
            Some(IconName::RefreshCw),
            Btn::Ghost,
            false,
            theme,
            cx,
            |app, _window, cx| app.refresh_projects(true, cx),
        ))
        .child(button(
            "proj-clear",
            "Remove All",
            Some(IconName::Trash),
            Btn::Danger,
            app.projects.is_empty(),
            theme,
            cx,
            |app, _window, cx| app.remove_all_projects(cx),
        ));

    let projects: Vec<_> = app
        .projects
        .iter()
        .filter(|row| {
            query.is_empty()
                || row.name.to_lowercase().contains(&query)
                || row.path.to_lowercase().contains(&query)
                || row.framework_label().to_lowercase().contains(&query)
        })
        .cloned()
        .collect();

    let mut grid = div().flex().flex_row().flex_wrap().gap_4().w_full();
    if projects.is_empty() {
        grid = grid.child(
            empty_state(
                IconName::FolderOpen,
                if app.projects.is_empty() {
                    "Your library is empty. Add or create a project to get started."
                } else {
                    "No project matches your search."
                },
                theme,
            )
            .w_full(),
        );
    }
    for row in projects {
        grid = grid.child(project_card(row, theme, cx));
    }

    page_root(
        theme,
        vec![
            page_head(
                "Projects",
                format!("{} project(s) in your library.", app.projects.len()),
                theme,
                None,
            )
            .into_any_element(),
            controls.into_any_element(),
            grid.into_any_element(),
        ],
    )
}

fn project_card(row: crate::core::types::ProjectRow, theme: Theme, cx: &mut Context<AppRoot>) -> Div {
    let p = palette(theme);
    let framework = row.framework_label();
    let flavor_color = brand::flavor_color(&framework);
    let path = row.path.clone();
    let platforms = row.platforms_vec();
    let ns_version = row
        .nativescript_version
        .clone()
        .unwrap_or_else(|| "unknown".to_string());
    let version_name = row.version_name.clone().unwrap_or_else(|| "—".to_string());
    let version_code = row.version_code.clone().unwrap_or_else(|| "—".to_string());

    let actions = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .child(button(
            format!("open-{}", row.id),
            "Open",
            Some(IconName::SquareTerminal),
            Btn::Primary,
            false,
            theme,
            cx,
            {
                let path = path.clone();
                move |app, _window, cx| app.open_project_actions(path.clone(), cx)
            },
        ))
        .child(icon_button(
            format!("reveal-{}", row.id),
            IconName::ExternalLink,
            26.0,
            p.muted,
            p.card_hover,
            cx,
            {
                let path = path.clone();
                move |app, _window, _cx| app.reveal(path.clone())
            },
        ))
        .child(icon_button(
            format!("reanalyze-{}", row.id),
            IconName::RefreshCw,
            26.0,
            p.muted,
            p.card_hover,
            cx,
            {
                let path = path.clone();
                move |app, _window, cx| app.re_analyze_project(path.clone(), cx)
            },
        ))
        .child(icon_button(
            format!("details-{}", row.id),
            IconName::Info,
            26.0,
            p.muted,
            p.card_hover,
            cx,
            {
                let path = path.clone();
                move |app, _window, _cx| app.project_details_path = Some(path.clone())
            },
        ))
        .child(icon_button(
            format!("remove-{}", row.id),
            IconName::Trash,
            26.0,
            p.muted,
            p.error,
            cx,
            {
                let path = path.clone();
                move |app, _window, cx| app.remove_project(path.clone(), cx)
            },
        ));

    let mut platform_row = div().flex().flex_row().gap_1().flex_wrap();
    if platforms.is_empty() {
        platform_row = platform_row.child(chip("no platforms", p.muted, p.muted));
    }
    for platform in platforms {
        let tone = if platform.to_lowercase().contains("android") {
            p.success
        } else {
            p.info
        };
        platform_row = platform_row.child(chip(platform, tone, tone));
    }

    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .w(px(330.0))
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
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .w(px(36.0))
                        .h(px(36.0))
                        .rounded_md()
                        .bg(rgba((flavor_color << 8) | 0x22))
                        .child(img(brand::flavor_icon_path(&framework)).w(px(20.0)).h(px(20.0))),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .overflow_hidden()
                        .child(heading(row.name.clone(), p.text).truncate())
                        .child(hint(util::shorten_path(&path, 2), p.muted)),
                ),
        )
        .child(platform_row)
        .child(
            div()
                .flex()
                .flex_col()
                .w_full()
                .child(keyed(theme, "NativeScript", ns_version))
                .child(keyed(theme, "Version", format!("{} ({})", version_name, version_code)))
                .child(keyed(theme, "Plugins", row.plugins_count.to_string()))
                .child(keyed(theme, "Permissions", row.permissions_count.to_string())),
        )
        .child(actions)
}

// ---------------------------------------------------------------------------
// Create project
// ---------------------------------------------------------------------------

fn create_page(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);

    let name_input = app.text_input("create-name", "MyApp", window, cx).into_any_element();
    let parent_input = app
        .text_input("create-parent", "Parent folder", window, cx)
        .into_any_element();

    let flavors = ["angular", "vue", "react", "svelte", "solid", "typescript", "javascript"];
    let flavor_options: Vec<(String, bool)> = flavors
        .iter()
        .map(|f| (f.to_string(), app.create_flavor == *f))
        .collect();
    let flavor_seg = crate::ui::segmented(
        "create-flavor",
        flavor_options,
        theme,
        cx,
        |app, value, _window, _cx| {
            app.create_flavor = value.to_string();
        },
    );

    let templates = ["none", "blank", "drawer", "masterdetail", "tab"];
    let template_options: Vec<(String, bool)> = templates
        .iter()
        .map(|t| (t.to_string(), app.create_template == *t))
        .collect();
    let template_seg = crate::ui::segmented(
        "create-template",
        template_options,
        theme,
        cx,
        |app, value, _window, _cx| {
            app.create_template = value.to_string();
        },
    );

    let platform_options: Vec<(String, bool)> = ["android", "ios"]
        .iter()
        .map(|pl| (pl.to_string(), app.create_platform == *pl))
        .collect();
    let platform_seg = crate::ui::segmented(
        "create-platform",
        platform_options,
        theme,
        cx,
        |app, value, _window, _cx| {
            app.create_platform = value.to_string();
        },
    );

    let form = section_card(
        theme,
        "Project details",
        vec![
            crate::ui::field("Project name", name_input, theme).into_any_element(),
            crate::ui::field(
                "Parent folder",
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .child(div().flex_1().child(parent_input))
                    .child(button(
                        "create-browse",
                        "Browse…",
                        Some(IconName::FolderOpen),
                        Btn::Ghost,
                        false,
                        theme,
                        cx,
                        |app, _window, cx| {
                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                app.create_parent = dir.to_string_lossy().to_string();
                                app.inputs.remove("create-parent");
                                cx.notify();
                            }
                        },
                    )),
                theme,
            )
            .into_any_element(),
            crate::ui::field("Framework flavour", flavor_seg, theme).into_any_element(),
            crate::ui::field("App template", template_seg, theme).into_any_element(),
            crate::ui::field("Target platform", platform_seg, theme).into_any_element(),
            div()
                .flex()
                .flex_row()
                .gap_2()
                .child(button(
                    "create-run",
                    if app.create_loading {
                        "Creating…"
                    } else {
                        "Create Project"
                    },
                    Some(IconName::Rocket),
                    Btn::Primary,
                    app.create_loading,
                    theme,
                    cx,
                    |app, _window, cx| {
                        app.create_name = app.input_value("create-name", cx);
                        app.create_parent = app.input_value("create-parent", cx);
                        app.create_project(cx);
                    },
                ))
                .into_any_element(),
        ],
    );

    let mockup = brand::phone_mockup_path(&app.create_template, &app.create_platform);
    let preview = section_card(
        theme,
        "Preview",
        vec![div()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .w_full()
            .child(
                img(mockup)
                    .w(px(220.0))
                    .h(px(420.0))
                    .object_fit(ObjectFit::Contain),
            )
            .child(hint(
                format!("{} · {} template", app.create_flavor, app.create_template),
                p.muted,
            ))
            .into_any_element()],
    );

    let hints = section_card(
        theme,
        "What happens next",
        vec![
            hint(
                "NativeScript Forge runs the official `ns create` command and streams its output to the terminal.",
                p.muted,
            )
            .into_any_element(),
            hint(
                "When the process finishes the project is analysed and added to your library automatically.",
                p.muted,
            )
            .into_any_element(),
        ],
    );

    page_root(
        theme,
        vec![
            page_head(
                "Create a NativeScript project",
                "Pick a flavour, template and platform; Forge handles the CLI for you.",
                theme,
                None,
            )
            .into_any_element(),
            div()
                .flex()
                .flex_row()
                .gap_4()
                .items_start()
                .w_full()
                .child(div().flex_1().flex_col().gap_4().child(form).child(hints))
                .child(preview)
                .into_any_element(),
        ],
    )
}

// ---------------------------------------------------------------------------
// Activity
// ---------------------------------------------------------------------------

/// Parses a stored `activity_logs.timestamp` (`YYYY-MM-DD HH:MM:SS`, written
/// with SQLite's `datetime('now', 'localtime')`) into unix seconds so it can be
/// fed to [`util::relative_time`].
fn parse_activity_timestamp(value: &str) -> Option<i64> {
    use chrono::{Local, NaiveDateTime, TimeZone};
    NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S")
        .ok()
        .or_else(|| NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S%.f").ok())
        .and_then(|dt| Local.from_local_datetime(&dt).single())
        .map(|dt| dt.timestamp())
}

fn activity_page(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);

    let filter = app.activity_filter;
    let filter_seg = segmented(
        "activity-filter",
        vec![
            ("all".to_string(), filter == "all"),
            ("system".to_string(), filter == "system"),
            ("build".to_string(), filter == "build"),
            ("run".to_string(), filter == "run"),
            ("create-project".to_string(), filter == "create-project"),
            ("project".to_string(), filter == "project"),
        ],
        theme,
        cx,
        |app, value, _window, _cx| {
            app.activity_filter = match value {
                "system" => "system",
                "build" => "build",
                "run" => "run",
                "create-project" => "create-project",
                "project" => "project",
                _ => "all",
            };
        },
    );

    let search = app
        .text_input("activity-search", "Search logs…", window, cx)
        .into_any_element();
    let query = app.input_value("activity-search", cx).to_lowercase();

    let logs: Vec<crate::core::types::ActivityLog> = app.activity_logs.clone();
    let total = logs.len();
    let success = logs.iter().filter(|l| l.status == "success").count();
    let errors = logs.iter().filter(|l| l.status == "error").count();
    let last_updated = logs
        .first()
        .and_then(|l| parse_activity_timestamp(&l.timestamp))
        .map(util::relative_time)
        .unwrap_or_else(|| "N/A".to_string());

    let filtered: Vec<crate::core::types::ActivityLog> = logs
        .into_iter()
        .filter(|l| {
            (filter == "all" || l.activity_type == filter)
                && (query.is_empty()
                    || l.description.to_lowercase().contains(&query)
                    || l.activity_type.to_lowercase().contains(&query))
        })
        .collect();
    let filtered_len = filtered.len();

    let stats = div()
        .flex()
        .flex_row()
        .gap_3()
        .w_full()
        .child(stat_tile("Total logs", total.to_string(), IconName::Activity, p.accent, theme))
        .child(stat_tile("Success", success.to_string(), IconName::Check, p.success, theme))
        .child(stat_tile("Errors", errors.to_string(), IconName::CircleAlert, p.error, theme))
        .child(stat_tile("Last updated", last_updated, IconName::Clock, p.info, theme));

    let mut rows: Vec<AnyElement> = Vec::new();
    if filtered.is_empty() {
        rows.push(
            empty_state(
                IconName::Activity,
                "No activities found. Try adjusting your filters or search terms.",
                theme,
            )
            .into_any_element(),
        );
    }
    for entry in filtered {
        let tone = status_color(&entry.status, &p);
        let mut details = div()
            .flex()
            .flex_col()
            .flex_1()
            .overflow_hidden()
            .child(body(entry.description.clone(), p.text).truncate())
            .child(hint(
                format!("{} · {}", entry.activity_type, entry.status),
                p.muted,
            ));
        if let Some(metadata) = entry.metadata.as_ref().filter(|m| !m.is_empty()) {
            details = details.child(
                div()
                    .text_size(px(10.0))
                    .font_family("monospace")
                    .text_color(rgb(p.muted))
                    .truncate()
                    .child(metadata.clone()),
            );
        }
        rows.push(
            div()
                .id(ElementId::Name(SharedString::from(format!(
                    "activity-{}",
                    entry.id
                ))))
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .px_3()
                .py_2()
                .w_full()
                .rounded_md()
                .bg(rgb(p.card))
                .border_1()
                .border_color(rgb(p.border))
                .child(dot(tone))
                .child(details)
                .child(chip(entry.timestamp.clone(), p.muted, p.muted))
                .into_any_element(),
        );
    }

    page_root(
        theme,
        vec![
            page_head(
                "Activity",
                format!("{} of {} entries.", filtered_len, total),
                theme,
                Some(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(button(
                            "act-refresh",
                            "Refresh",
                            Some(IconName::RefreshCw),
                            Btn::Ghost,
                            false,
                            theme,
                            cx,
                            |app, _window, cx| app.load_activity(cx),
                        ))
                        .child(button(
                            "act-clear",
                            "Clear",
                            Some(IconName::Trash),
                            Btn::Danger,
                            app.activity_logs.is_empty(),
                            theme,
                            cx,
                            |app, _window, cx| {
                                app.clear_logs();
                                app.activity_logs.clear();
                                cx.notify();
                            },
                        ))
                        .into_any_element(),
                ),
            )
            .into_any_element(),
            stats.into_any_element(),
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .w_full()
                .child(filter_seg.into_any_element())
                .child(div().flex_1().child(search))
                .into_any_element(),
            div().flex().flex_col().gap_2().w_full().children(rows).into_any_element(),
        ],
    )
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

fn settings_page(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    let _ = window;

    let theme_seg = crate::ui::segmented(
        "settings-theme",
        vec![
            ("Dark".to_string(), app.theme == Theme::Dark),
            ("Light".to_string(), app.theme == Theme::Light),
        ],
        theme,
        cx,
        |app, value, _window, cx| {
            let next = if value.eq_ignore_ascii_case("light") {
                Theme::Light
            } else {
                Theme::Dark
            };
            if app.theme != next {
                app.set_theme(next, cx);
            }
        },
    );

    let appearance = section_card(
        theme,
        "Appearance",
        vec![
            crate::ui::field("Theme", theme_seg, theme).into_any_element(),
            hint(
                "The interface palette and the embedded component theme are switched together.",
                p.muted,
            )
            .into_any_element(),
        ],
    );

    // -- Project creation ---------------------------------------------------
    let dir_label = if app.default_parent_dir.is_empty() {
        "No default directory selected".to_string()
    } else {
        app.default_parent_dir.clone()
    };
    let dir_row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .w_full()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .flex_1()
                .overflow_hidden()
                .px_3()
                .py(px(6.0))
                .rounded_md()
                .bg(rgb(p.panel))
                .border_1()
                .border_color(rgb(p.border))
                .child(
                    Icon::new(IconName::Folder)
                        .with_size(px(13.0))
                        .text_color(rgb(p.accent)),
                )
                .child(div().flex_1().overflow_hidden().child(body(dir_label, p.text))),
        )
        .when(!app.default_parent_dir.is_empty(), |d| {
            d.child(button(
                "settings-dir-clear",
                "Clear",
                None,
                Btn::Subtle,
                false,
                theme,
                cx,
                |app, _window, cx| app.clear_default_parent_dir(cx),
            ))
        })
        .child(button(
            "settings-dir-browse",
            "Browse",
            Some(IconName::Search),
            Btn::Primary,
            false,
            theme,
            cx,
            |app, _window, cx| app.browse_default_parent_dir(cx),
        ));

    let project_creation = section_card(
        theme,
        "Project Creation",
        vec![div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(body("Default Parent Directory", p.text))
            .child(hint(
                "The directory where new NativeScript projects will be created by default.",
                p.muted,
            ))
            .child(dir_row)
            .into_any_element()],
    );

    // -- NativeScript configuration ----------------------------------------
    let pm_options: Vec<(String, bool)> = app
        .available_pms
        .iter()
        .map(|pm| (pm.clone(), app.selected_pm == *pm))
        .collect();
    let pm_control: AnyElement = if pm_options.is_empty() {
        hint(
            if app.pm_detecting {
                "Detecting…"
            } else {
                "No package manager detected"
            },
            p.muted,
        )
        .into_any_element()
    } else {
        segmented(
            "settings-pm",
            pm_options,
            theme,
            cx,
            |app, value, _window, _cx| app.selected_pm = value.to_string(),
        )
        .into_any_element()
    };
    let current_pm = app
        .system_report
        .as_ref()
        .map(|r| guess_pm(&r.package_manager))
        .unwrap_or_else(|| "…".to_string());

    let nativescript = section_card(
        theme,
        "NativeScript Configuration",
        vec![div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(body("Default Package Manager", p.text))
            .child(hint(
                "Choose which package manager NativeScript should use for installing dependencies and running commands.",
                p.muted,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(hint("Currently:", p.muted))
                    .child(chip(current_pm, p.accent, p.accent_soft)),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .child(div().flex_1().child(pm_control))
                    .child(button(
                        "settings-pm-detect",
                        if app.pm_detecting {
                            "Detecting…"
                        } else {
                            "Detect"
                        },
                        Some(IconName::Search),
                        Btn::Subtle,
                        app.pm_detecting,
                        theme,
                        cx,
                        |app, _window, cx| app.load_package_managers(cx),
                    ))
                    .child(button(
                        "settings-pm-save",
                        "Save Changes",
                        Some(IconName::Save),
                        Btn::Primary,
                        app.selected_pm.is_empty(),
                        theme,
                        cx,
                        |app, _window, cx| app.set_package_manager(cx),
                    )),
            )
            .into_any_element()],
    );

    // -- Activity management -----------------------------------------------
    let activity_mgmt = section_card(
        theme,
        "Activity Management",
        vec![div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_5()
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .flex_1()
                    .child(body("Clear Activity Logs", p.text))
                    .child(hint(
                        "Permanently delete all records of your activities, including build history, run history and navigation logs.",
                        p.muted,
                    )),
            )
            .child(button(
                "settings-clear-logs",
                "Clear All Logs",
                Some(IconName::Trash),
                Btn::Danger,
                false,
                theme,
                cx,
                |app, _window, cx| {
                    app.clear_logs_confirm_open = true;
                    cx.notify();
                },
            ))
            .into_any_element()],
    );

    // -- System environment -------------------------------------------------
    let system_env = section_card(
        theme,
        "System Environment",
        vec![div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_5()
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .flex_1()
                    .child(body("Environment Setup Wizard", p.text))
                    .child(hint(
                        "Re-check or re-configure your NativeScript development environment (Node.js, JDK, Android SDK).",
                        p.muted,
                    )),
            )
            .child(button(
                "settings-re-setup",
                "Re-run Setup",
                Some(IconName::RefreshCw),
                Btn::Primary,
                false,
                theme,
                cx,
                |app, _window, cx| app.restart_setup(cx),
            ))
            .into_any_element()],
    );

    // -- Legal & privacy ----------------------------------------------------
    let mut legal_children = vec![div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_5()
        .w_full()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .flex_1()
                .child(body("Legal Agreements", p.text))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(chip("Agreed on Setup", 0xFFFFFF, p.success))
                        .child(hint(
                            "You have accepted our Privacy Policy and Terms & Conditions.",
                            p.muted,
                        )),
                ),
        )
        .child(button(
            "settings-legal-toggle",
            if app.legal_viewer_open {
                "Hide Documents"
            } else {
                "View Documents"
            },
            Some(IconName::Info),
            Btn::Subtle,
            false,
            theme,
            cx,
            |app, _window, cx| {
                app.legal_viewer_open = !app.legal_viewer_open;
                cx.notify();
            },
        ))
        .into_any_element()];
    if app.legal_viewer_open {
        legal_children.push(rule(theme).into_any_element());
        legal_children.push(crate::ui::setup::legal_viewer(app, cx));
    }
    let legal = section_card(theme, "Legal & Privacy", legal_children);

    // Doctor checks.
    let mut checks: Vec<AnyElement> = Vec::new();
    if app.settings_checks.is_empty() {
        checks.push(hint("No checks recorded yet — run the doctor.", p.muted).into_any_element());
    }
    for check in app.settings_checks.clone() {
        let tone = status_color(&check.status, &p);
        checks.push(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap_3()
                .w_full()
                .child(dot(tone))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .child(body(check.label.clone(), p.text))
                        .when(!check.summary.is_empty(), |d| {
                            d.child(hint(check.summary.clone(), p.muted))
                        })
                        .when_some(check.hint.clone(), |d, hint_text| {
                            d.child(hint(hint_text, p.accent))
                        }),
                )
                .child(chip(check.status.clone(), tone, tone))
                .into_any_element(),
        );
    }

    let tools = ["node", "javac", "adb", "ns", "brew", "xcode-select", "pod"];
    let mut tool_rows: Vec<AnyElement> = Vec::new();
    for tool in tools {
        let result = app.setup_checks.get(tool).cloned();
        let (ok, detail) = match result {
            Some((ok, detail)) => (Some(ok), detail),
            None => (None, String::new()),
        };
        let tone = match ok {
            Some(true) => p.success,
            Some(false) => p.error,
            None => p.muted,
        };
        let short: String = detail.chars().take(90).collect();
        tool_rows.push(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .w_full()
                .child(dot(tone))
                .child(div().w(px(110.0)).child(body(tool, p.text)))
                .child(div().flex_1().overflow_hidden().child(hint(short, p.muted)))
                .child(button(
                    format!("verify-{}", tool),
                    "Verify",
                    None,
                    Btn::Subtle,
                    false,
                    theme,
                    cx,
                    move |app, _window, cx| app.verify_tool(tool, cx),
                ))
                .into_any_element(),
        );
    }

    let environment = section_card(
        theme,
        "Toolchain verification",
        {
            let mut v = tool_rows;
            v.push(rule(theme).into_any_element());
            v
        },
    );

    let mut doctor_children = vec![div()
        .flex()
        .flex_row()
        .justify_end()
        .w_full()
        .child(button(
            "settings-doctor",
            if app.is_refreshing_system_report {
                "Running…"
            } else {
                "Run doctor"
            },
            Some(IconName::Activity),
            Btn::Ghost,
            app.is_refreshing_system_report,
            theme,
            cx,
            |app, _window, cx| {
                app.settings_checks = crate::core::ns::doctor_checks();
                app.refresh_system_report(cx);
            },
        ))
        .into_any_element()];
    doctor_children.extend(checks);
    let doctor = section_card(theme, "Doctor checks", doctor_children);

    let links = section_card(
        theme,
        "Resources",
        vec![
            link_row(theme, "Documentation", brand::NS_HOMEPAGE, cx),
            link_row(theme, "Awesome NativeScript", brand::AWESOME_REPO, cx),
            link_row(theme, "NativeScript Market", brand::MARKET_HOME, cx),
            link_row(theme, "Community (Discord)", brand::NS_DISCORD, cx),
            link_row(theme, "Release notes", brand::APP_RELEASES, cx),
            link_row(theme, "GitHub Repository", brand::APP_REPO, cx),
            link_row(theme, "Report an issue", brand::APP_ISSUES, cx),
            link_row(theme, "Author website", brand::AUTHOR_SITE, cx),
        ],
    );

    let about = section_card(
        theme,
        "About",
        vec![
            keyed(theme, "Application", brand::APP_NAME).into_any_element(),
            keyed(theme, "Version", brand::APP_VERSION).into_any_element(),
            keyed(
                theme,
                "NativeScript CLI",
                app.resolved_cli
                    .as_ref()
                    .map(|c| c.display.clone())
                    .unwrap_or_else(|| "not found".to_string()),
            )
            .into_any_element(),
            div()
                .flex()
                .flex_row()
                .gap_2()
                .child(button(
                    "settings-about-modal",
                    "About NativeScript Forge",
                    Some(IconName::Info),
                    Btn::Subtle,
                    false,
                    theme,
                    cx,
                    |app, _window, _cx| app.about_modal_open = true,
                ))
                .child(button(
                    "settings-exit",
                    "Exit application",
                    Some(IconName::X),
                    Btn::Danger,
                    false,
                    theme,
                    cx,
                    |app, _window, _cx| app.exit_modal_open = true,
                ))
                .into_any_element(),
            rule(theme).into_any_element(),
            div()
                .flex()
                .flex_col()
                .gap_2()
                .w_full()
                .child(button(
                    "settings-reset",
                    "Reset Application to Factory Settings",
                    Some(IconName::TriangleAlert),
                    Btn::Danger,
                    false,
                    theme,
                    cx,
                    |app, _window, cx| {
                        app.reset_modal_open = true;
                        cx.notify();
                    },
                ))
                .child(hint(
                    "Warning: this will clear all settings, agreements and logs.",
                    p.error,
                ))
                .into_any_element(),
        ],
    );

    page_root(
        theme,
        vec![
            page_head("Settings", "Preferences, environment and diagnostics.", theme, None)
                .into_any_element(),
            project_creation.into_any_element(),
            appearance.into_any_element(),
            nativescript.into_any_element(),
            activity_mgmt.into_any_element(),
            system_env.into_any_element(),
            doctor.into_any_element(),
            environment.into_any_element(),
            legal.into_any_element(),
            links.into_any_element(),
            about.into_any_element(),
        ],
    )
}

fn link_row(theme: Theme, label: &'static str, url: &'static str, cx: &mut Context<AppRoot>) -> AnyElement {
    let p = palette(theme);
    div()
        .id(ElementId::Name(SharedString::from(url)))
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .w_full()
        .py(px(3.0))
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(p.card_hover)))
        .child(body(label, p.text))
        .child(Icon::new(IconName::ExternalLink).with_size(px(13.0)).text_color(rgb(p.muted)))
        .on_click(cx.listener(move |app, _ev: &ClickEvent, _window, _cx| {
            app.open_external(url);
        }))
        .into_any_element()
}

/// Picks a package manager name out of the free-form system report text.
fn guess_pm(text: &str) -> String {
    let lower = text.to_lowercase();
    for pm in ["pnpm", "yarn", "npm", "bun"] {
        if lower.contains(pm) {
            return pm.to_string();
        }
    }
    "…".to_string()
}
