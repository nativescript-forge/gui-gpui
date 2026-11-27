//! First-run onboarding: legal intro → OS selection → per-OS wizard → done.
//!
//! Mirrors the Tauri `SetupPage` tree (`intro/IntroPage`, `environment/*`,
//! `components/SetupWizard`, `components/CodeBlock`).

use std::sync::OnceLock;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::app::AppRoot;
use crate::assets::AppAssets;
use crate::core::brand;
use crate::core::types::Theme;
use crate::ui::{body, button, checkbox, code_block, heading, hint, img, palette, title, Btn};

// ---------------------------------------------------------------------------
// Step model
// ---------------------------------------------------------------------------

struct SetupStep {
    id: &'static str,
    title: &'static str,
    description: &'static str,
    icon: IconName,
    /// Tool names checked by the "Test Setup" button.
    tools: &'static [&'static str],
    codes: &'static [&'static str],
    links: &'static [(&'static str, &'static str)],
    note: Option<&'static str>,
}

fn steps_for(os: &str) -> Vec<SetupStep> {
    match os {
        "windows" => vec![
            SetupStep {
                id: "win-node",
                title: "Node.js",
                description: "NativeScript is built on Node.js. We recommend using the Long Term Support (LTS) version.",
                icon: IconName::Package,
                tools: &["node"],
                codes: &["choco install nodejs-lts -y"],
                links: &[
                    ("Need Chocolatey? Install it first", "https://chocolatey.org/install"),
                    ("Node.js Website", "https://nodejs.org/"),
                ],
                note: Some("Install via Administrative PowerShell, or download manually from the official site."),
            },
            SetupStep {
                id: "win-jdk",
                title: "Java Development Kit",
                description: "NativeScript requires JDK 17 to build Android applications.",
                icon: IconName::Cpu,
                tools: &["javac"],
                codes: &["choco install microsoft-openjdk17 -y"],
                links: &[
                    ("Setup Guide", "https://chocolatey.org/install"),
                    ("Download JDK 17", "https://learn.microsoft.com/en-us/java/openjdk/download"),
                ],
                note: Some("We recommend Microsoft Build of OpenJDK 17 or Adoptium Temurin 17."),
            },
            SetupStep {
                id: "win-android-sdk",
                title: "Android SDK",
                description: "Install the Android SDK and required components for mobile development.",
                icon: IconName::Cpu,
                tools: &["adb"],
                codes: &[],
                links: &[("Download Android Studio", "https://developer.android.com/studio")],
                note: Some("Android Studio is recommended. Required components: SDK Platform 34, Platform-Tools, SDK Build-Tools, Android Emulator."),
            },
            SetupStep {
                id: "win-env-vars",
                title: "Environment Variables",
                description: "Configure your system environment variables for NativeScript.",
                icon: IconName::Settings,
                tools: &["ns"],
                codes: &[
                    "JAVA_HOME = C:\\Program Files\\Java\\jdk-17",
                    "ANDROID_HOME = %USERPROFILE%\\AppData\\Local\\Android\\Sdk",
                    "%JAVA_HOME%\\bin\n%ANDROID_HOME%\\platform-tools\n%ANDROID_HOME%\\cmdline-tools\\latest\\bin",
                    "npm install -g nativescript",
                ],
                links: &[],
                note: None,
            },
        ],
        "linux" => vec![
            SetupStep {
                id: "linux-node",
                title: "Node.js",
                description: "NativeScript requires Node.js LTS.",
                icon: IconName::Package,
                tools: &["node"],
                codes: &["curl -fsSL https://deb.nodesource.com/setup_lts.x | sudo -E bash - &&\nsudo apt-get install -y nodejs"],
                links: &[],
                note: Some("Install Node.js via NodeSource (Ubuntu/Debian)."),
            },
            SetupStep {
                id: "linux-jdk",
                title: "Java JDK",
                description: "Install OpenJDK 17.",
                icon: IconName::Cpu,
                tools: &["javac"],
                codes: &["sudo apt-get install -y openjdk-17-jdk"],
                links: &[],
                note: None,
            },
            SetupStep {
                id: "linux-android-sdk",
                title: "Android SDK",
                description: "Setup Android SDK for Linux.",
                icon: IconName::Cpu,
                tools: &["adb"],
                codes: &["mkdir -p ~/Android/Sdk/cmdline-tools"],
                links: &[],
                note: Some("Download Android Command Line Tools and place them in your home directory under ~/Android/Sdk."),
            },
            SetupStep {
                id: "linux-env-vars",
                title: "Environment Variables",
                description: "Add environment variables to your shell profile (e.g., .bashrc or .zshrc).",
                icon: IconName::Settings,
                tools: &["ns"],
                codes: &[
                    "export JAVA_HOME=/usr/lib/jvm/java-17-openjdk-amd64",
                    "export ANDROID_HOME=$HOME/Android/Sdk",
                    "export PATH=$PATH:$JAVA_HOME/bin\nexport PATH=$PATH:$ANDROID_HOME/platform-tools\nexport PATH=$PATH:$ANDROID_HOME/cmdline-tools/latest/bin",
                    "npm install -g nativescript",
                ],
                links: &[],
                note: None,
            },
        ],
        _ => vec![
            SetupStep {
                id: "mac-homebrew",
                title: "Homebrew",
                description: "Homebrew is the essential package manager for macOS. It simplifies tool installation.",
                icon: IconName::Package,
                tools: &["brew"],
                codes: &[
                    "/bin/bash -c \"$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)\"",
                    "brew update",
                ],
                links: &[],
                note: Some("If already installed, keep it updated with `brew update`."),
            },
            SetupStep {
                id: "mac-node-jdk",
                title: "Node.js & JDK 17",
                description: "Install the core runtimes for NativeScript and Android development.",
                icon: IconName::Package,
                tools: &["node", "javac"],
                codes: &["brew install node@20", "brew install --cask temurin@17"],
                links: &[],
                note: Some("Using Homebrew is the recommended way to keep these tools updated on macOS."),
            },
            SetupStep {
                id: "mac-ios",
                title: "iOS Setup",
                description: "Configure your machine for iOS development using Xcode.",
                icon: IconName::Monitor,
                tools: &["xcode-select", "pod"],
                codes: &[
                    "sudo xcode-select -s /Applications/Xcode.app/Contents/Developer",
                    "sudo xcodebuild -license accept",
                    "sudo gem install cocoapods",
                ],
                links: &[],
                note: Some("Install Xcode from the Mac App Store. CocoaPods is required for iOS dependencies."),
            },
            SetupStep {
                id: "mac-android",
                title: "Android SDK",
                description: "Setup the Android environment on macOS.",
                icon: IconName::Cpu,
                tools: &["adb"],
                codes: &["brew install --cask android-studio"],
                links: &[("Download Android Studio", "https://developer.android.com/studio")],
                note: Some("Required SDK components: SDK Platform 34, Build-Tools, Platform-Tools, Emulator."),
            },
            SetupStep {
                id: "mac-env",
                title: "Environment Variables",
                description: "Finalize your environment by adding variables to your shell profile.",
                icon: IconName::Settings,
                tools: &["ns"],
                codes: &[
                    "export JAVA_HOME=$(/usr/libexec/java_home -v 17)",
                    "export ANDROID_HOME=$HOME/Library/Android/sdk",
                    "export PATH=$PATH:$ANDROID_HOME/platform-tools\nexport PATH=$PATH:$ANDROID_HOME/cmdline-tools/latest/bin",
                    "source ~/.zshrc",
                    "npm install -g nativescript",
                ],
                links: &[],
                note: None,
            },
        ],
    }
}

fn current_os() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

fn legal_docs() -> &'static (String, String) {
    static DOCS: OnceLock<(String, String)> = OnceLock::new();
    DOCS.get_or_init(|| {
        let read = |name: &str| {
            std::fs::read_to_string(AppAssets::asset_path(name))
                .unwrap_or_else(|_| format!("Unable to load {}", name))
        };
        (
            read("legal/privacy-policy.md"),
            read("legal/terms-conditions.md"),
        )
    })
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

pub fn render(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    match app.setup_step {
        "select-os" => select_os(app, window, cx),
        "wizard" => wizard(app, window, cx),
        "complete" => complete(app, window, cx),
        _ => intro(app, window, cx),
    }
}

fn page(theme: Theme) -> Stateful<Div> {
    let p = palette(theme);
    div()
        .id("setup-page")
        .flex()
        .flex_col()
        .flex_1()
        .overflow_y_scroll()
        .bg(rgb(p.bg))
        .text_color(rgb(p.text))
}

fn centered(_theme: Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap_6()
        .w_full()
        .px_6()
        .py_8()
}

// ---------------------------------------------------------------------------
// Intro — legal documents
// ---------------------------------------------------------------------------

fn intro(app: &mut AppRoot, window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    let (privacy, terms) = legal_docs();
    let active = app.setup_doc_tab;
    let doc: String = if active == "terms" {
        terms.clone()
    } else {
        privacy.clone()
    };
    let agreed = app.setup_agreed;

    let tabs = div()
        .flex()
        .flex_row()
        .gap_1()
        .child(doc_tab(
            "setup-tab-privacy",
            "privacy",
            "Privacy Policy",
            IconName::Shield,
            active != "terms",
            theme,
            cx,
        ))
        .child(doc_tab(
            "setup-tab-terms",
            "terms",
            "Terms & Conditions",
            IconName::FileText,
            active == "terms",
            theme,
            cx,
        ));

    let doc_blocks = crate::ui::markdown::render_markdown(&doc, theme, window);
    let doc_box = div()
        .id("setup-legal-scroll")
        .w_full()
        .max_w(px(760.0))
        .h(px(320.0))
        .overflow_y_scroll()
        .p_4()
        .rounded_lg()
        .bg(rgb(p.panel))
        .border_1()
        .border_color(rgb(p.border))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .w_full()
                .children(doc_blocks),
        );

    let footer = div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .max_w(px(760.0))
        .child(checkbox(
            "setup-agree",
            "I have read and agree to the Privacy Policy and Terms & Conditions",
            agreed,
            theme,
            cx,
            |a, _w, _cx| a.setup_agreed = !a.setup_agreed,
        ))
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .w_full()
                .child(button(
                    "setup-accept",
                    "Accept & Continue",
                    Some(IconName::Check),
                    Btn::Primary,
                    !agreed,
                    theme,
                    cx,
                    |a, _w, cx| {
                        a.setup_agreed = true;
                        if a.setup_os.is_empty() {
                            a.setup_os = current_os();
                        }
                        a.setup_step = "select-os";
                        cx.notify();
                    },
                )),
        );

    page(theme)
        .child(
            centered(theme)
                .child(img(brand::logo_path(theme)).w(px(220.0)).h(px(56.0)))
                .child(title("Welcome", p.accent))
                .child(hint(
                    "Please review our legal documents before we get started.",
                    p.muted,
                ))
                .child(tabs)
                .child(doc_box)
                .child(footer),
        )
        .into_any_element()
}

/// Read-only legal document viewer, reused by the Settings screen.
pub fn legal_viewer(app: &mut AppRoot, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    let (privacy, terms) = legal_docs();
    let active = app.setup_doc_tab;
    let doc: String = if active == "terms" {
        terms.clone()
    } else {
        privacy.clone()
    };

    let tabs = div()
        .flex()
        .flex_row()
        .gap_1()
        .child(doc_tab(
            "settings-legal-privacy",
            "privacy",
            "Privacy Policy",
            IconName::Shield,
            active != "terms",
            theme,
            cx,
        ))
        .child(doc_tab(
            "settings-legal-terms",
            "terms",
            "Terms & Conditions",
            IconName::FileText,
            active == "terms",
            theme,
            cx,
        ));

    div()
        .flex()
        .flex_col()
        .gap_3()
        .w_full()
        .child(tabs)
        .child(
            div()
                .id("settings-legal-scroll")
                .w_full()
                .h(px(300.0))
                .overflow_y_scroll()
                .p_4()
                .rounded_lg()
                .bg(rgb(p.panel))
                .border_1()
                .border_color(rgb(p.border))
                .child(
                    div()
                        .font_family("monospace")
                        .text_size(px(11.5))
                        .line_height(px(17.0))
                        .text_color(rgb(p.muted))
                        .child(doc),
                ),
        )
        .into_any_element()
}

fn doc_tab(
    id: &'static str,
    doc: &'static str,
    label: &'static str,
    icon: IconName,
    active: bool,
    theme: Theme,
    cx: &mut Context<AppRoot>,
) -> Stateful<Div> {
    let p = palette(theme);
    div()
        .id(ElementId::Name(SharedString::from(format!("{}-{}", id, active))))
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px_4()
        .py_2()
        .rounded_lg()
        .cursor_pointer()
        .bg(rgb(if active { p.card } else { p.bg }))
        .border_1()
        .border_color(rgb(if active { p.accent } else { p.border }))
        .text_size(px(12.5))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(rgb(if active { p.accent } else { p.muted }))
        .hover(move |s| s.bg(rgb(p.card_hover)))
        .on_click(cx.listener(move |a, _ev: &ClickEvent, _w, cx| {
            a.setup_doc_tab = doc;
            cx.notify();
        }))
        .child(Icon::new(icon).with_size(px(13.0)).text_color(rgb(if active {
            p.accent
        } else {
            p.muted
        })))
        .child(label)
}

// ---------------------------------------------------------------------------
// Select OS
// ---------------------------------------------------------------------------

fn select_os(app: &mut AppRoot, _window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    let selected = app.setup_os;

    let cards = div()
        .flex()
        .flex_row()
        .gap_4()
        .w_full()
        .max_w(px(760.0))
        .child(os_card(
            "os-windows",
            IconName::Monitor,
            "Windows",
            selected == "windows",
            theme,
            cx,
        ))
        .child(os_card(
            "os-linux",
            IconName::SquareTerminal,
            "Linux",
            selected == "linux",
            theme,
            cx,
        ))
        .child(os_card(
            "os-macos",
            IconName::Cpu,
            "macOS",
            selected == "macos",
            theme,
            cx,
        ));

    page(theme)
        .child(
            centered(theme)
                .child(img(brand::logo_path(theme)).w(px(220.0)).h(px(56.0)))
                .child(hint(
                    "Let's get your environment ready for NativeScript development.",
                    p.muted,
                ))
                .child(cards)
                .child(button(
                    "setup-start",
                    "Start Setup",
                    Some(IconName::ChevronRight),
                    Btn::Primary,
                    selected.is_empty(),
                    theme,
                    cx,
                    |a, _w, _cx| {
                        a.setup_step = "wizard";
                        a.setup_index = 0;
                    },
                )),
        )
        .into_any_element()
}

fn os_card(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    selected: bool,
    theme: Theme,
    cx: &mut Context<AppRoot>,
) -> Stateful<Div> {
    let p = palette(theme);
    div()
        .id(ElementId::Name(SharedString::from(format!("{}-{}", id, selected))))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .flex_1()
        .py_8()
        .rounded_lg()
        .bg(rgb(p.card))
        .border_2()
        .border_color(rgb(if selected { p.accent } else { p.border }))
        .cursor_pointer()
        .hover(move |s| s.border_color(rgb(p.accent)))
        .on_click(cx.listener(move |a, _ev: &ClickEvent, _w, cx| {
            a.setup_os = match label {
                "Windows" => "windows",
                "Linux" => "linux",
                _ => "macos",
            };
            cx.notify();
        }))
        .child(Icon::new(icon).with_size(px(34.0)).text_color(rgb(if selected {
            p.accent
        } else {
            p.muted
        })))
        .child(heading(label, if selected { p.accent } else { p.text }))
}

// ---------------------------------------------------------------------------
// Wizard
// ---------------------------------------------------------------------------

fn wizard(app: &mut AppRoot, _window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    let steps = steps_for(app.setup_os);
    let total = steps.len();
    let idx = app.setup_index.min(total.saturating_sub(1));
    let step = &steps[idx];

    // Progress stepper.
    let mut stepper = div().flex().flex_row().items_center().gap_2().w_full().max_w(px(860.0));
    for (i, s) in steps.iter().enumerate() {
        let done = app
            .setup_checks
            .get(s.tools.first().copied().unwrap_or(""))
            .map(|(ok, _)| *ok)
            .unwrap_or(false);
        let tone = if i < idx || done {
            p.success
        } else if i == idx {
            p.accent
        } else {
            p.border
        };
        let clickable = i < idx;
        let mut dot_el = div()
            .id(ElementId::Name(SharedString::from(format!("setup-dot-{}", i))))
            .flex()
            .items_center()
            .justify_center()
            .w(px(22.0))
            .h(px(22.0))
            .rounded_full()
            .border_1()
            .border_color(rgb(tone))
            .bg(rgb(if i <= idx { tone } else { p.bg }))
            .child(
                Icon::new(if i < idx || done { IconName::Check } else { IconName::CircleCheck })
                    .with_size(px(11.0))
                    .text_color(rgb(if i <= idx { p.accent_fg } else { p.muted })),
            );
        if clickable {
            let target = i;
            dot_el = dot_el
                .cursor_pointer()
                .on_click(cx.listener(move |a, _ev: &ClickEvent, _w, cx| {
                    a.setup_index = target;
                    cx.notify();
                }));
        }
        stepper = stepper
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(dot_el)
                    .child(hint(s.title, if i == idx { p.text } else { p.muted })),
            )
            .child(div().flex_1().h(px(1.0)).bg(rgb(p.border)));
    }

    // Content column.
    let mut content = div().flex().flex_col().gap_3().w_full();

    if let Some(note) = step.note {
        if step.tools.first().copied() == Some("ns") || !step.codes.is_empty() {
            content = content.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded_lg()
                    .bg(rgba((p.info << 8) | 0x22))
                    .border_1()
                    .border_color(rgb(p.info))
                    .child(
                        Icon::new(IconName::Info)
                            .with_size(px(15.0))
                            .text_color(rgb(p.info)),
                    )
                    .child(hint(note, p.text)),
            );
        }
    }

    for (n, code) in step.codes.iter().enumerate() {
        content = content.child(code_row(
            format!("{}-code-{}", step.id, n),
            code.to_string(),
            theme,
            cx,
        ));
    }

    let mut links = div().flex().flex_row().flex_wrap().gap_2().w_full();
    for (n, (label, url)) in step.links.iter().enumerate() {
        let u = *url;
        links = links.child(button(
            format!("{}-link-{}", step.id, n),
            *label,
            Some(IconName::ExternalLink),
            Btn::Ghost,
            false,
            theme,
            cx,
            move |a, _w, _cx| a.open_external(u),
        ));
    }
    if !step.links.is_empty() {
        content = content.child(links);
    }

    // Test result + action.
    let mut test_block = div().flex().flex_col().gap_2().w_full();
    for tool in step.tools {
        let result = app.setup_checks.get(*tool).cloned();
        let (icon, tone, text) = match result {
            Some((ok, msg)) => {
                if ok {
                    (IconName::CircleCheck, p.success, msg)
                } else {
                    (IconName::TriangleAlert, p.error, msg)
                }
            }
            None => (
                IconName::Info,
                p.muted,
                String::from("Not tested yet — click \"Test Setup\"."),
            ),
        };
        let short: String = text.chars().take(160).collect();
        test_block = test_block.child(
            div()
                .flex()
                .flex_row()
                .items_start()
                .gap_3()
                .p_3()
                .rounded_lg()
                .bg(rgba((tone << 8) | 0x18))
                .border_1()
                .border_color(rgb(tone))
                .child(Icon::new(icon).with_size(px(15.0)).text_color(rgb(tone)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .flex_1()
                        .child(heading(format!("{} check", tool), p.text))
                        .child(hint(short, p.muted)),
                ),
        );
    }

    let tools: &'static [&'static str] = step.tools;
    let test_row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .w_full()
        .child(button(
            format!("{}-test", step.id),
            "Test Setup",
            Some(IconName::Play),
            Btn::Primary,
            false,
            theme,
            cx,
            move |a, _w, cx| {
                for tool in tools {
                    a.verify_tool(tool, cx);
                }
            },
        ))
        .child(hint(
            "Runs a quick environment check for this step.",
            p.muted,
        ));

    let card = div()
        .flex()
        .flex_col()
        .gap_4()
        .w_full()
        .max_w(px(860.0))
        .p_6()
        .rounded_lg()
        .bg(rgb(p.card))
        .border_1()
        .border_color(rgb(p.border))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(hint(format!("Step {} of {}", idx + 1, total), p.accent))
                        .child(Icon::new(step.icon).with_size(px(15.0)).text_color(rgb(p.accent))),
                )
                .child(title(step.title, p.text))
                .child(body(step.description, p.muted)),
        )
        .child(content)
        .child(div().h(px(1.0)).w_full().bg(rgb(p.border)))
        .child(test_row)
        .child(test_block);

    let nav = div()
        .flex()
        .flex_row()
        .justify_between()
        .items_center()
        .gap_4()
        .w_full()
        .max_w(px(860.0))
        .child(button(
            "setup-prev",
            "Previous",
            None,
            Btn::Ghost,
            idx == 0,
            theme,
            cx,
            |a, _w, cx| {
                a.setup_index = a.setup_index.saturating_sub(1);
                cx.notify();
            },
        ))
        .child(if idx + 1 >= total {
            button(
                "setup-finish",
                "Finish Setup",
                Some(IconName::Rocket),
                Btn::Primary,
                false,
                theme,
                cx,
                |a, _w, cx| a.complete_setup(cx),
            )
        } else {
            button(
                "setup-next",
                "Continue",
                Some(IconName::ChevronRight),
                Btn::Primary,
                false,
                theme,
                cx,
                |a, _w, cx| {
                    a.setup_index += 1;
                    cx.notify();
                },
            )
        });

    page(theme)
        .child(
            centered(theme)
                .child(hint(
                    format!("{} Setup", display_os(app.setup_os)),
                    p.muted,
                ))
                .child(stepper)
                .child(card)
                .child(nav),
        )
        .into_any_element()
}

fn code_row(
    id: String,
    text: String,
    theme: Theme,
    cx: &mut Context<AppRoot>,
) -> Div {
    let p = palette(theme);
    let copy_text = text.clone();
    div()
        .flex()
        .flex_col()
        .gap_1()
        .w_full()
        .child(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .w_full()
                .child(
                    div()
                        .id(ElementId::Name(SharedString::from(format!("{}-copy", id))))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .px_2()
                        .py(px(2.0))
                        .rounded_md()
                        .cursor_pointer()
                        .text_size(px(11.0))
                        .text_color(rgb(p.muted))
                        .hover(move |s| s.bg(rgb(p.card_hover)))
                        .on_click(cx.listener(move |_a, _ev: &ClickEvent, _w, cx| {
                            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                copy_text.clone(),
                            ));
                        }))
                        .child(Icon::new(IconName::Copy).with_size(px(12.0)).text_color(rgb(p.muted)))
                        .child("Copy"),
                ),
        )
        .child(code_block(text, theme))
}

// ---------------------------------------------------------------------------
// Complete
// ---------------------------------------------------------------------------

fn complete(app: &mut AppRoot, _window: &mut Window, cx: &mut Context<AppRoot>) -> AnyElement {
    let theme = app.theme;
    let p = palette(theme);
    page(theme)
        .child(
            centered(theme)
                .child(
                    Icon::new(IconName::CircleCheck)
                        .with_size(px(76.0))
                        .text_color(rgb(p.success)),
                )
                .child(title("You're All Set!", p.text))
                .child(
                    div()
                        .max_w(px(420.0))
                        .child(hint(
                            "Your environment is configured and ready for NativeScript.",
                            p.muted,
                        )),
                )
                .child(button(
                    "setup-dashboard",
                    "Go to Dashboard",
                    Some(IconName::Rocket),
                    Btn::Primary,
                    false,
                    theme,
                    cx,
                    |a, _w, cx| a.finish_setup(cx),
                )),
        )
        .into_any_element()
}

fn display_os(os: &str) -> &'static str {
    match os {
        "windows" => "Windows",
        "linux" => "Linux",
        "macos" => "macOS",
        _ => "Environment",
    }
}
