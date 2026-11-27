//! The application frame: splash, titlebar, sidebar, status bar, terminal and
//! toast overlays.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::AppRoot;
use crate::core::brand;
use crate::core::types::{Route, Theme};
use crate::ui::{
    appmode, body, button, dot, hint, icon_button, modals, pages, palette, rule, scrim,
    section_title, setup, toast_color, Btn, STATUS_H, TITLEBAR_H,
};

// ---------------------------------------------------------------------------
// Splash
// ---------------------------------------------------------------------------

pub fn splash(_app: &mut AppRoot, _window: &mut Window, _cx: &mut Context<AppRoot>) -> AnyElement {
    let p = palette(_app.theme);
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .size_full()
        .gap_5()
        .bg(rgb(p.bg))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .child(img(brand::icon_path()).w(px(84.0)).h(px(84.0)))
                .child(
                    div()
                        .text_size(px(24.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(p.text))
                        .child(brand::APP_NAME),
                )
                .child(hint(format!("Version {}", brand::APP_VERSION), p.muted)),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .text_color(rgb(p.muted))
                .child(Icon::new(IconName::Loader).with_size(px(14.0)).text_color(rgb(p.accent)))
                .child(hint(_app.boot_status.clone(), p.muted)),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// Shell
// ---------------------------------------------------------------------------

pub fn app_shell(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let p = palette(app.theme);
    let is_setup = app.route == Route::Setup;

    let content = if is_setup {
        setup::render(app, window, cx)
    } else if app.is_app_mode() {
        appmode::render(app, window, cx)
    } else {
        pages::render(app, window, cx)
    };

    let mut root = div()
        .relative()
        .flex()
        .flex_col()
        .size_full()
        .overflow_hidden()
        .bg(rgb(p.bg))
        .text_color(rgb(p.text))
        .child(titlebar(app, window, cx));

    root = if is_setup {
        root.child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .overflow_hidden()
                .child(content),
        )
    } else {
        root.child(
            div()
                .flex()
                .flex_row()
                .flex_1()
                .overflow_hidden()
                .child(sidebar(app, window, cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .overflow_hidden()
                        .child(content),
                ),
        )
        .child(status_bar(app, window, cx))
    };

    if app.is_terminal_visible {
        root = root.child(terminal_overlay(app, window, cx));
    }
    root = root.child(modals::overlays(app, window, cx));
    if let Some((message, kind)) = app.toast.clone() {
        let (icon, tone) = toast_color(kind, &p);
        root = root.child(
            div()
                .absolute()
                .top(px(TITLEBAR_H + 10.0))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .px_4()
                        .py(px(8.0))
                        .rounded_lg()
                        .bg(rgb(p.card))
                        .border_1()
                        .border_color(rgb(tone))
                        .shadow_lg()
                        .child(Icon::new(icon).with_size(px(15.0)).text_color(rgb(tone)))
                        .child(body(message, p.text)),
                ),
        );
    }
    root.into_any_element()
}

// ---------------------------------------------------------------------------
// Titlebar
// ---------------------------------------------------------------------------

fn titlebar(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> Div {
    let p = palette(app.theme);

    let left = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .child(img(crate::core::brand::icon_path()).w(px(22.0)).h(px(22.0)))
        .child(div().w(px(1.0)).h(px(18.0)).bg(rgb(p.border)))
        .child(menu_bar(app, window, cx));

    let right = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .child(icon_button(
            "tb-theme",
            if app.theme == Theme::Dark {
                IconName::Sun
            } else {
                IconName::Moon
            },
            28.0,
            p.muted,
            p.card_hover,
            cx,
            |app, _window, cx| {
                app.toggle_theme(cx);
            },
        ))
        .child(icon_button(
            "tb-min",
            IconName::WindowMinimize,
            28.0,
            p.muted,
            p.card_hover,
            cx,
            |_app, window, _cx| window.minimize_window(),
        ))
        .child(icon_button(
            "tb-max",
            IconName::WindowMaximize,
            28.0,
            p.muted,
            p.card_hover,
            cx,
            |_app, window, _cx| window.zoom_window(),
        ))
        .child(icon_button(
            "tb-close",
            IconName::WindowClose,
            28.0,
            p.muted,
            p.error,
            cx,
            |_app, window, _cx| window.remove_window(),
        ));

    let mut bar = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .flex_shrink_0()
        .h(px(TITLEBAR_H))
        .w_full()
        .px_3()
        .bg(rgb(p.sidebar))
        .border_b_1()
        .border_color(rgb(p.border))
        .on_mouse_down(MouseButton::Left, |_ev, window, _cx| {
            window.start_window_move();
        })
        .child(left);

    if app.is_app_mode() {
        bar = bar.child(project_selector(app, window, cx));
    } else {
        bar = bar.child(div());
    }
    bar.child(right)
}

pub fn apply_component_theme(theme: Theme, cx: &mut Context<AppRoot>) {
    use gpui_kit::component::theme::{Theme as ComponentTheme, ThemeMode};
    let mode = match theme {
        Theme::Dark => ThemeMode::Dark,
        Theme::Light => ThemeMode::Light,
    };
    ComponentTheme::change(mode, None, cx);
}

// ---------------------------------------------------------------------------
// Menus
// ---------------------------------------------------------------------------

fn menu_bar(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> Div {
    let p = palette(app.theme);

    let mut bar = div().relative().flex().flex_row().items_center().gap_1();
    for (key, label) in [("file", "File"), ("run", "Run"), ("help", "Help")] {
        let open = app.menu_open == Some(key);
        bar = bar.child(
            div()
                .id(ElementId::Name(SharedString::from(format!("menu-{}", key))))
                .px_3()
                .py(px(5.0))
                .rounded_md()
                .cursor_pointer()
                .text_size(px(12.5))
                .text_color(rgb(if open { p.text } else { p.muted }))
                .bg(if open { rgb(p.card_hover) } else { rgba(0x00000000) })
                .hover(move |s| s.bg(rgb(p.card_hover)))
                .child(label)
                .on_click(cx.listener(move |app, _ev: &ClickEvent, _window, _cx| {
                    app.menu_open = if app.menu_open == Some(key) { None } else { Some(key) };
                })),
        );
    }

    if let Some(open) = app.menu_open {
        bar = bar.child(menu_panel(open, app, window, cx));
    }
    bar
}

fn menu_panel(
    open: &'static str,
    app: &mut AppRoot,
    window: &mut Window,
    cx: &mut Context<AppRoot>,
) -> Div {
    let _ = window;
    let p = palette(app.theme);
    let mut panel = div()
        .absolute()
        .top(px(30.0))
        .left_0()
        .w(px(248.0))
        .flex()
        .flex_col()
        .gap(px(1.0))
        .p_1()
        .rounded_lg()
        .bg(rgb(p.panel))
        .border_1()
        .border_color(rgb(p.border))
        .shadow_lg();

    let mut items: Vec<MenuItem> = Vec::new();
    match open {
        "file" => {
            items.push(MenuItem::action("Add Project Folder…", IconName::FolderOpen, |a, cx| {
                a.browse_and_add_project(cx)
            }));
            items.push(MenuItem::action("Scan Folder for Projects…", IconName::Search, |a, cx| {
                a.scan_and_discover_projects(cx)
            }));
            items.push(MenuItem::action("Create Project", IconName::Plus, |a, _cx| {
                a.route = Route::Create;
            }));
            items.push(MenuItem::action("Projects Library", IconName::Folder, |a, _cx| {
                a.route = Route::Projects;
            }));
            items.push(MenuItem::divider());
            items.push(MenuItem::action("Reveal Active Project", IconName::ExternalLink, |a, _cx| {
                if let Some(path) = a.active_project_path.clone() {
                    a.reveal(path);
                }
            }));
            items.push(MenuItem::action("Remove Active Project", IconName::Trash, |a, cx| {
                if let Some(path) = a.active_project_path.clone() {
                    a.remove_project(path, cx);
                }
            }));
            items.push(MenuItem::action("Remove All Projects", IconName::Trash, |a, cx| {
                a.remove_all_projects(cx)
            }));
            items.push(MenuItem::divider());
            items.push(MenuItem::action("Exit", IconName::X, |a, _cx| {
                a.exit_modal_open = true
            }));
        }
        "run" => {
            let has_project = app.actions_project_path.is_some();
            items.push(MenuItem::action("Add Android Platform", IconName::Smartphone, move |a, cx| {
                a.run_action("platform-add-android", None, None, None, cx)
            }));
            items.push(MenuItem::action("Add iOS Platform", IconName::Smartphone, move |a, cx| {
                a.run_action("platform-add-ios", None, None, None, cx)
            }));
            items.push(MenuItem::divider());
            items.push(MenuItem::action("Build (wizard)…", IconName::WandSparkles, |a, _cx| {
                a.build_modal_open = true
            }));
            items.push(MenuItem::action("Run (wizard)…", IconName::Play, |a, _cx| {
                a.run_modal_open = true
            }));
            items.push(MenuItem::divider());
            items.push(MenuItem::action("Clean Project", IconName::RotateCw, move |a, cx| {
                a.run_action("clean", None, None, None, cx)
            }));
            items.push(MenuItem::action("Stop Current Process", IconName::X, move |a, _cx| {
                a.stop_running_action()
            }));
            let _ = has_project;
        }
        _ => {
            items.push(MenuItem::link("Documentation", IconName::BookOpen, brand::NS_HOMEPAGE));
            items.push(MenuItem::link(
                "Awesome NativeScript",
                IconName::Github,
                brand::AWESOME_REPO,
            ));
            items.push(MenuItem::link("NativeScript Market", IconName::Package, brand::MARKET_HOME));
            items.push(MenuItem::divider());
            items.push(MenuItem::link("Report an Issue", IconName::TriangleAlert, brand::APP_ISSUES));
            items.push(MenuItem::link("GitHub Repository", IconName::Github, brand::APP_REPO));
            items.push(MenuItem::link("Release Notes", IconName::Download, brand::APP_RELEASES));
            items.push(MenuItem::divider());
            items.push(MenuItem::action("About NativeScript Forge", IconName::Info, |a, _cx| {
                a.about_modal_open = true
            }));
        }
    }

    for item in items {
        panel = panel.child(item.render(palette(app.theme), cx));
    }
    panel
}

struct MenuItem {
    label: &'static str,
    icon: Option<IconName>,
    action: Option<Box<dyn Fn(&mut AppRoot, &mut Context<AppRoot>)>>,
    link: Option<&'static str>,
    divider: bool,
}

impl MenuItem {
    fn action(
        label: &'static str,
        icon: IconName,
        action: impl Fn(&mut AppRoot, &mut Context<AppRoot>) + 'static,
    ) -> Self {
        Self {
            label,
            icon: Some(icon),
            action: Some(Box::new(action)),
            link: None,
            divider: false,
        }
    }

    fn link(label: &'static str, icon: IconName, url: &'static str) -> Self {
        Self {
            label,
            icon: Some(icon),
            action: None,
            link: Some(url),
            divider: false,
        }
    }

    fn divider() -> Self {
        Self {
            label: "",
            icon: None,
            action: None,
            link: None,
            divider: true,
        }
    }

    fn render(self, p: crate::ui::Palette, cx: &mut Context<AppRoot>) -> AnyElement {
        if self.divider {
            return rule_el(p).into_any_element();
        }
        let fg = p.text;
        let hover = p.card_hover;
        let row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .px_3()
            .py(px(6.0))
            .rounded_md()
            .cursor_pointer()
            .text_size(px(12.5))
            .text_color(rgb(fg))
            .hover(move |s| s.bg(rgb(hover)))
            .when_some(self.icon, |d, icon| {
                d.child(Icon::new(icon).with_size(px(14.0)).text_color(rgb(p.muted)))
            })
            .child(self.label);

        match (self.action, self.link) {
            (Some(action), _) => row
                .id(ElementId::Name(SharedString::from(self.label)))
                .on_click(cx.listener(move |app, _ev: &ClickEvent, _window, cx| {
                    app.menu_open = None;
                    action(app, cx);
                }))
                .into_any_element(),
            (_, Some(url)) => row
                .id(ElementId::Name(SharedString::from(self.label)))
                .on_click(cx.listener(move |app, _ev: &ClickEvent, _window, cx| {
                    app.menu_open = None;
                    app.open_external(url);
                    let _ = cx;
                }))
                .into_any_element(),
            _ => row.into_any_element(),
        }
    }
}

fn rule_el(p: crate::ui::Palette) -> Div {
    div().my_1().h(px(1.0)).w_full().bg(rgb(p.border))
}

// ---------------------------------------------------------------------------
// Project selector
// ---------------------------------------------------------------------------

fn project_selector(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> Stateful<Div> {
    let p = palette(app.theme);
    let open = app.menu_open == Some("project");
    let label = app.actions_project_name();

    let mut wrap = div()
        .id("project-selector")
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_3()
        .py(px(4.0))
        .rounded_md()
        .border_1()
        .border_color(rgb(p.border))
        .bg(rgb(p.panel))
        .cursor_pointer()
        .on_click(cx.listener(move |app, _ev: &ClickEvent, _window, _cx| {
            app.menu_open = if app.menu_open == Some("project") { None } else { Some("project") };
        }))
        .child(Icon::new(IconName::Folder).with_size(px(14.0)).text_color(rgb(p.accent)))
        .child(body(label, p.text))
        .child(Icon::new(IconName::ChevronDown).with_size(px(13.0)).text_color(rgb(p.muted)));

    if open {
        let mut list = div()
            .id("project-selector-list")
            .absolute()
            .top(px(30.0))
            .left_0()
            .w(px(300.0))
            .max_h(px(320.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .p_1()
            .rounded_lg()
            .bg(rgb(p.panel))
            .border_1()
            .border_color(rgb(p.border))
            .shadow_lg();

        if app.projects.is_empty() {
            list = list.child(div().p_3().child(hint("No projects yet", p.muted)));
        }
        for row in app.projects.clone() {
            let path = row.path.clone();
            let selected = app.actions_project_path.as_deref() == Some(path.as_str());
            let framework = row.framework_label();
            list = list.child(
                div()
                    .id(ElementId::Name(SharedString::from(format!("sel-{}", row.id))))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py(px(6.0))
                    .rounded_md()
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(p.card_hover)))
                    .bg(if selected { rgb(p.accent_soft) } else { rgba(0x00000000) })
                    .child(
                        img(brand::flavor_icon_path(&framework))
                            .w(px(16.0))
                            .h(px(16.0)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .overflow_hidden()
                            .child(body(row.name.clone(), p.text).truncate())
                            .child(hint(framework, p.muted)),
                    )
                    .on_click(cx.listener(move |app, _ev: &ClickEvent, _window, cx| {
                        app.menu_open = None;
                        app.select_project(Some(path.clone()), cx);
                    })),
            );
        }
        wrap = wrap.child(list);
    }
    let _ = window;
    wrap
}

// ---------------------------------------------------------------------------
// Sidebar
// ---------------------------------------------------------------------------

fn sidebar(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> Div {
    let p = palette(app.theme);
    let collapsed = app.sidebar_collapsed;
    let width = if collapsed {
        crate::ui::SIDEBAR_W_COLLAPSED
    } else {
        crate::ui::SIDEBAR_W
    };

    let mut col = div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w(px(width))
        .h_full()
        .bg(rgb(p.sidebar))
        .border_r_1()
        .border_color(rgb(p.border))
        .overflow_hidden();

    if collapsed {
        col = col.child(
            div()
                .flex()
                .justify_center()
                .p_2()
                .child(icon_button(
                    "sb-expand",
                    IconName::ChevronRight,
                    30.0,
                    p.muted,
                    p.card_hover,
                    cx,
                    |app, _window, _cx| app.sidebar_collapsed = false,
                )),
        );
    } else {
        col = col.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .px_3()
                .py_2()
                .child(section_title("WORKSPACE", p.muted))
                .child(icon_button(
                    "sb-collapse",
                    IconName::PanelLeft,
                    24.0,
                    p.muted,
                    p.card_hover,
                    cx,
                    |app, _window, _cx| app.sidebar_collapsed = true,
                )),
        );
    }

    // Primary navigation.
    let mut nav = div().flex().flex_col().gap(px(2.0)).px_2();
    let home_routes = [
        (Route::Home, "Home", IconName::LayoutDashboard),
        (Route::Create, "Create Project", IconName::Plus),
        (Route::Projects, "Projects", IconName::FolderOpen),
        (Route::Activity, "Activity", IconName::Activity),
        (Route::Settings, "Settings", IconName::Settings),
    ];
    for (route, label, icon) in home_routes {
        nav = nav.child(side_item(
            app.route == route,
            route,
            label,
            icon,
            collapsed,
            app.theme,
            cx,
        ));
    }
    col = col.child(nav);

    if app.is_app_mode() {
        col = col.child(div().px_3().py_2().child(rule(app.theme)));
        if !collapsed {
            col = col.child(
                div()
                    .px_3()
                    .pb_1()
                    .child(section_title(
                        app.actions_project_name().to_uppercase(),
                        p.accent,
                    )),
            );
        }
        let app_routes = [
            (Route::AppActions, "Dashboard", IconName::SquareTerminal),
            (Route::AppPlugins, "Install Plugin", IconName::Puzzle),
            (Route::AppPermissions, "Manage Permission", IconName::Shield),
            (Route::AppConfig, "Project Config", IconName::SlidersHorizontal),
            (Route::AppPlatformConfig, "Platform Config", IconName::Monitor),
            (Route::AppResources, "Resource Config", IconName::Image),
            (Route::AppFonts, "Font Config", IconName::Type),
        ];
        let mut nav = div().flex().flex_col().gap(px(2.0)).px_2();
        for (route, label, icon) in app_routes {
            nav = nav.child(side_item(
                app.route == route,
                route,
                label,
                icon,
                collapsed,
                app.theme,
                cx,
            ));
        }
        col = col.child(nav);

        col = col.child(div().flex_1());

        if !collapsed {
            col = col.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .child(rule(app.theme))
                    .child(button(
                        "sb-back",
                        "Back to Library",
                        Some(IconName::ChevronRight),
                        Btn::Ghost,
                        false,
                        app.theme,
                        cx,
                        |app, _window, cx| {
                            app.route = Route::Home;
                            cx.notify();
                        },
                    )),
            );
        }
    } else {
        col = col.child(div().flex_1());
        if !collapsed {
            col = col.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_3()
                    .child(section_title("ENVIRONMENT", p.muted))
                    .child(env_line(
                        "Android",
                        app.platform_status.android.available,
                        palette(app.theme),
                    ))
                    .child(env_line(
                        "iOS",
                        app.platform_status.ios.available,
                        palette(app.theme),
                    ))
                    .child(env_line("NativeScript CLI", app.resolved_cli.is_some(), palette(app.theme))),
            );
        }
    }

    let _ = window;
    col
}

fn env_line(label: &'static str, ok: bool, p: crate::ui::Palette) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .py(px(2.0))
        .child(dot(if ok { p.success } else { p.error }))
        .child(hint(label, p.muted))
}

fn side_item(
    active: bool,
    route: Route,
    label: &'static str,
    icon: IconName,
    collapsed: bool,
    theme: Theme,
    cx: &mut Context<AppRoot>,
) -> Stateful<Div> {
    let p = palette(theme);
    let fg = if active { p.accent } else { p.muted };
    let mut item = div()
        .id(ElementId::Name(SharedString::from(format!(
            "nav-{}",
            route.label()
        ))))
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .px_3()
        .py(px(7.0))
        .rounded_md()
        .cursor_pointer()
        .text_size(px(12.5))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(rgb(fg))
        .bg(if active { rgb(p.accent_soft) } else { rgba(0x00000000) })
        .hover(move |s| s.bg(rgb(p.card_hover)))
        .on_click(cx.listener(move |app, _ev: &ClickEvent, _window, cx| {
            app.navigate(route, cx);
        }))
        .child(Icon::new(icon).with_size(px(15.0)).text_color(rgb(fg)));

    if !collapsed {
        item = item.child(label);
    }
    item
}

// ---------------------------------------------------------------------------
// Status bar
// ---------------------------------------------------------------------------

fn status_bar(app: &mut AppRoot, _window: &mut Window, cx: &mut Context<AppRoot>) -> Div {
    let p = palette(app.theme);
    let running = app.actions_running;

    let left = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .child(hint(app.route.label(), p.muted))
        .child(div().w(px(1.0)).h(px(12.0)).bg(rgb(p.border)))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(dot(if running { p.warning } else { p.success }))
                .child(hint(
                    if running {
                        format!("Running: {}", app.current_action.clone().unwrap_or_default())
                    } else {
                        "Idle".to_string()
                    },
                    p.muted,
                )),
        );

    let right = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .when(!app.actions_project_path.is_none(), |d| {
            d.child(hint(
                app.actions_project_name(),
                p.muted,
            ))
        })
        .child(
            div()
                .id("status-terminal-toggle")
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .cursor_pointer()
                .on_click(cx.listener(move |app, _ev: &ClickEvent, _window, _cx| {
                    app.is_terminal_visible = !app.is_terminal_visible;
                }))
                .child(
                    Icon::new(IconName::SquareTerminal)
                        .with_size(px(13.0))
                        .text_color(rgb(p.muted)),
                )
                .child(hint("Terminal", p.muted)),
        );

    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .flex_shrink_0()
        .h(px(STATUS_H))
        .w_full()
        .px_3()
        .bg(rgb(p.sidebar))
        .border_t_1()
        .border_color(rgb(p.border))
        .child(left)
        .child(right)
}

// ---------------------------------------------------------------------------
// Terminal overlay
// ---------------------------------------------------------------------------

fn terminal_overlay(app: &mut AppRoot, _window: &mut Window, cx: &mut Context<AppRoot>) -> Div {
    let p = palette(app.theme);
    let (w, h) = match app.terminal_mode {
        1 => (380.0, 44.0),
        2 => (680.0, 280.0),
        _ => (960.0, 460.0),
    };
    let expanded = app.terminal_mode > 1;
    let running = app.actions_running;

    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .px_3()
        .h(px(36.0))
        .flex_shrink_0()
        .border_b(if expanded { px(1.0) } else { px(0.0) })
        .border_color(rgb(p.border))
        .child(
            div()
                .id("terminal-header-toggle")
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .flex_1()
                .overflow_hidden()
                .cursor_pointer()
                .on_click(cx.listener(move |app, _ev: &ClickEvent, _window, _cx| {
                    app.terminal_mode = if app.terminal_mode >= 3 { 1 } else { app.terminal_mode + 1 };
                }))
                .child(
                    Icon::new(IconName::SquareTerminal)
                        .with_size(px(14.0))
                        .text_color(rgb(p.accent)),
                )
                .child(body(
                    app.current_action
                        .clone()
                        .unwrap_or_else(|| "Terminal".to_string())
                        .to_uppercase(),
                    p.text,
                ))
                .child(dot(if running { p.warning } else { p.success })),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .when(running, |d| {
                    d.child(button(
                        "term-stop",
                        "Stop",
                        Some(IconName::X),
                        Btn::Danger,
                        false,
                        app.theme,
                        cx,
                        |app, _window, _cx| app.stop_running_action(),
                    ))
                })
                .when(app.build_output_path.is_some(), |d| {
                    d.child(button(
                        "term-reveal",
                        "Reveal",
                        Some(IconName::ExternalLink),
                        Btn::Ghost,
                        false,
                        app.theme,
                        cx,
                        |app, _window, _cx| {
                            if let Some(path) = app.build_output_path.clone() {
                                app.reveal(path);
                            }
                        },
                    ))
                })
                .child(icon_button(
                    "term-clear",
                    IconName::Trash,
                    26.0,
                    p.muted,
                    p.card_hover,
                    cx,
                    |app, _window, _cx| app.clear_logs(),
                ))
                .child(icon_button(
                    "term-close",
                    IconName::WindowClose,
                    26.0,
                    p.muted,
                    p.card_hover,
                    cx,
                    |app, _window, _cx| app.is_terminal_visible = false,
                )),
        );

    let mut frame = div()
        .absolute()
        .bottom(px(STATUS_H + 10.0))
        .right(px(12.0))
        .flex()
        .flex_col()
        .w(px(w))
        .when(expanded, |d| d.h(px(h)))
        .overflow_hidden()
        .rounded_lg()
        .bg(rgb(p.terminal))
        .border_1()
        .border_color(rgb(p.border))
        .shadow_lg()
        .child(header);

    if expanded {
        let scroll = app.terminal_scroll.clone();
        let lines: Vec<SharedString> = app
            .log_text
            .lines()
            .map(|l| SharedString::from(l.to_string()))
            .collect();
        let text: SharedString = if app.log_text.is_empty() {
            "Waiting for output…".into()
        } else {
            SharedString::from(app.log_text.clone())
        };
        let _ = lines;
        frame = frame.child(
            div()
                .id("terminal-scroll")
                .flex_1()
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .p_3()
                .font_family("monospace")
                .text_size(px(11.5))
                .line_height(px(17.0))
                .text_color(rgb(0xC8D2E0))
                .child(text),
        );
    } else {
        let summary = app
            .log_text
            .lines()
            .last()
            .unwrap_or("Waiting for output…")
            .to_string();
        frame = frame.child(
            div()
                .flex()
                .items_center()
                .px_3()
                .flex_1()
                .font_family("monospace")
                .text_size(px(11.5))
                .text_color(rgb(0xC8D2E0))
                .overflow_hidden()
                .child(summary),
        );
    }

    frame
}

// ---------------------------------------------------------------------------
// Overlays that must paint on top of everything
// ---------------------------------------------------------------------------

/// Dimmed backdrop used by the modal dialogs.
pub fn backdrop(theme: Theme, id: &'static str) -> Stateful<Div> {
    let p = palette(theme);
    div()
        .id(ElementId::Name(SharedString::from(id)))
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(scrim(&p))
}

/// Centered dialog container.
pub fn dialog_surface(theme: Theme, width: f32, max_height: f32) -> Div {
    let p = palette(theme);
    div()
        .flex()
        .flex_col()
        .w(px(width))
        .max_h(px(max_height))
        .overflow_hidden()
        .rounded_xl()
        .bg(rgb(p.panel))
        .border_1()
        .border_color(rgb(p.border))
        .shadow_lg()
}

/// Asset image helper (resolves against [`crate::assets::AppAssets`]).
pub fn img(path: impl Into<SharedString>) -> Img {
    gpui_kit::img(path.into())
}
