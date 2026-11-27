//! Branding constants and asset path helpers.

use super::types::Theme;

pub const APP_NAME: &str = "NativeScript Forge";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_HOMEPAGE: &str = "https://www.kang-cahya.com/";
pub const APP_REPO: &str = "https://github.com/nativescript-forge/gui-app";
pub const APP_ISSUES: &str = "https://github.com/nativescript-forge/gui-app/issues";
pub const APP_RELEASES: &str = "https://github.com/nativescript-forge/gui-app/releases";
pub const NS_HOMEPAGE: &str = "https://nativescript.org/";
pub const NS_DISCORD: &str = "https://nativescript.org/discord";
pub const AWESOME_REPO: &str = "https://github.com/dyazincahya/awesome-nativescript";
pub const MARKET_HOME: &str = "https://market.nativescript.org/";
pub const AUTHOR_SITE: &str = "https://www.kang-cahya.com/";
pub const AUTHOR_GITHUB: &str = "https://github.com/dyazincahya";

pub const LOGO_DARK_SVG: &str = "branding/nsf-dark.svg";
pub const LOGO_LIGHT_SVG: &str = "branding/nsf-light.svg";
pub const ICON_SVG: &str = "branding/nsf-dark-io.svg";

/// App logo for the titlebar — a light mark on dark background and vice versa.
pub fn logo_path(theme: Theme) -> &'static str {
    match theme {
        Theme::Dark => LOGO_LIGHT_SVG,
        Theme::Light => LOGO_DARK_SVG,
    }
}

pub fn icon_path() -> &'static str {
    ICON_SVG
}

/// Flavour/framework icon for a project.
pub fn flavor_icon_path(framework: &str) -> &'static str {
    match framework {
        "Angular" => "images/flavors/angular.svg",
        "Vue" => "images/flavors/vue.svg",
        "React" => "images/flavors/reactjs.svg",
        "Svelte" => "images/flavors/svelte.svg",
        "Solid" => "images/flavors/solid.svg",
        "Core (TS)" => "images/flavors/typescript.svg",
        "Core (JS)" => "images/flavors/javascript.svg",
        _ => "images/flavors/javascript.svg",
    }
}

/// Brand colour used for a framework chip.
pub fn flavor_color(framework: &str) -> u32 {
    match framework {
        "Angular" => 0xDD0031,
        "Vue" => 0x41B883,
        "React" => 0x61DAFB,
        "Svelte" => 0xFF3E00,
        "Solid" => 0x2C4F7C,
        "Core (TS)" => 0x3178C6,
        "Core (JS)" => 0xF7DF1E,
        _ => 0x8B8B8B,
    }
}

/// Folder icon PNG (used for the Windows shell folder icons).
pub fn folder_icon_name(framework: &str) -> &'static str {
    match framework {
        "Angular" => "nsf-angular.png",
        "React" => "nsf-reactjs.png",
        "Solid" => "nsf-solid.png",
        "Svelte" => "nsf-svelte.png",
        "Vue" => "nsf-vue.png",
        "Core (TS)" => "nsf-typescript.png",
        "Core (JS)" => "nsf-javascript.png",
        _ => "nsf-javascript.png",
    }
}

/// Phone mockup used by the "Create Project" preview.
pub fn phone_mockup_path(template: &str, platform: &str) -> String {
    let suffix = if platform.eq_ignore_ascii_case("ios") { "ios" } else { "android" };
    format!("images/phone-mockup/appTemplate-{}-{}.png", template, suffix)
}
