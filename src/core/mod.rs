//! Core (non-UI) layer of NativeScript Forge.
//!
//! Everything that used to live behind Tauri `#[tauri::command]` functions now
//! lives here as plain Rust functions that the GPUI view layer calls directly.

pub mod brand;
pub mod bundler;
pub mod bundler_templates;
pub mod db;
pub mod fs;
pub mod marketplace;
pub mod ns;
pub mod permissions;
pub mod process;
pub mod project;
pub mod types;
pub mod util;
