//! Asset source.
//!
//! Serves the icon catalogue embedded by `gpui-kit-assets` plus the project's own
//! `assets/` folder (branding, flavour logos, phone mockups, legal docs).

use std::borrow::Cow;
use std::path::PathBuf;

use gpui_kit::assets::AllAssets;
use gpui_kit::*;

pub struct AppAssets {
    base: PathBuf,
}

impl AppAssets {
    pub fn new() -> Self {
        Self { base: Self::base_dir() }
    }

    /// Where the `assets/` folder lives: next to the executable in a packaged
    /// build, or `CARGO_MANIFEST_DIR/assets` while developing.
    pub fn base_dir() -> PathBuf {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let candidate = dir.join("assets");
                if candidate.exists() {
                    return candidate;
                }
            }
        }
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets")
    }

    /// Absolute path of an asset, e.g. `asset_path("branding/nsf-dark.svg")`.
    pub fn asset_path(relative: &str) -> PathBuf {
        Self::base_dir().join(relative)
    }
}

impl Default for AppAssets {
    fn default() -> Self {
        Self::new()
    }
}

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path.is_empty() {
            return Ok(None);
        }

        // Icons ship inside gpui-kit-assets.
        if path.starts_with("icons/") {
            return AllAssets::new("").load(path);
        }

        let full = self.base.join(path);
        match std::fs::read(&full) {
            Ok(data) => Ok(Some(Cow::Owned(data))),
            Err(_) => Ok(None),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(AllAssets::new("").list(path).unwrap_or_default())
    }
}
