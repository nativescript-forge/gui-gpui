//! Shared data types — direct port of `src/shared/types.ts` plus the structs that
//! used to be declared next to the Tauri commands.

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Routing / theming
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Setup,
    Home,
    Create,
    Projects,
    AppActions,
    AppPlugins,
    AppPermissions,
    AppConfig,
    AppPlatformConfig,
    AppResources,
    AppFonts,
    Activity,
    Settings,
}

impl Route {
    pub fn label(self) -> &'static str {
        match self {
            Route::Setup => "Setup",
            Route::Home => "Home",
            Route::Create => "Create Project",
            Route::Projects => "Projects",
            Route::AppActions => "Actions",
            Route::AppPlugins => "Plugins",
            Route::AppPermissions => "Permissions",
            Route::AppConfig => "Project Config",
            Route::AppPlatformConfig => "Platform Config",
            Route::AppResources => "Resources",
            Route::AppFonts => "Fonts",
            Route::Activity => "Activity",
            Route::Settings => "Settings",
        }
    }

    /// Routes that belong to the "application mode" (a project is selected).
    pub fn is_app_mode(self) -> bool {
        matches!(
            self,
            Route::AppActions
                | Route::AppPlugins
                | Route::AppPermissions
                | Route::AppConfig
                | Route::AppPlatformConfig
                | Route::AppResources
                | Route::AppFonts
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}

impl Theme {
    pub fn as_str(self) -> &'static str {
        match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
        }
    }

    pub fn from_str_opt(value: &str) -> Theme {
        if value.eq_ignore_ascii_case("light") {
            Theme::Light
        } else {
            Theme::Dark
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
    Warning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginTab {
    Awesome,
    Market,
    Npm,
}

// ---------------------------------------------------------------------------
// Project metadata
// ---------------------------------------------------------------------------

/// Result of `analyze_project` — mirrors `ProjectAnalysis` from the Tauri app.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectAnalysis {
    pub name: String,
    pub path: String,
    pub nativescript_version: Option<String>,
    pub framework: Option<String>,
    pub platforms: Vec<String>,
    pub plugins_count: u32,
    pub permissions_count: u32,
    pub version_code: Option<String>,
    pub version_name: Option<String>,
    pub target_sdk: Option<String>,
    pub min_sdk: Option<String>,
    pub created_at: u64,
}

/// A row of the `projects` table.
#[derive(Clone, Debug, Default)]
pub struct ProjectRow {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub nativescript_version: Option<String>,
    pub framework: Option<String>,
    /// Raw JSON array text as stored in SQLite.
    pub platforms: String,
    pub last_opened: Option<i64>,
    pub plugins_count: i64,
    pub permissions_count: i64,
    pub version_code: Option<String>,
    pub version_name: Option<String>,
    pub target_sdk: Option<String>,
    pub min_sdk: Option<String>,
    pub created_at: Option<i64>,
    pub ks_path: Option<String>,
    pub ks_password: Option<String>,
    pub ks_alias: Option<String>,
    pub ks_alias_password: Option<String>,
}

impl ProjectRow {
    pub fn platforms_vec(&self) -> Vec<String> {
        serde_json::from_str::<Vec<String>>(&self.platforms).unwrap_or_default()
    }

    pub fn framework_label(&self) -> String {
        self.framework.clone().unwrap_or_else(|| "Unknown".to_string())
    }
}

/// A row of the `activity_logs` table.
#[derive(Clone, Debug, Default)]
pub struct ActivityLog {
    pub id: i64,
    pub activity_type: String,
    pub description: String,
    pub status: String,
    pub timestamp: String,
    pub metadata: Option<String>,
}

// ---------------------------------------------------------------------------
// Bundler management (Project Config → Bundler)
// ---------------------------------------------------------------------------

/// Detected bundler state of a project.
#[derive(Clone, Debug, Default)]
pub struct BundlerStatus {
    /// "none" | "webpack" | "vite"
    pub current: String,
    pub webpack_config_name: Option<String>,
    pub vite_config_name: Option<String>,
    pub webpack_pkg: bool,
    pub vite_pkg: bool,
}

impl BundlerStatus {
    /// The bundler actually in effect, applying the Tauri heuristic fallbacks.
    pub fn effective(&self) -> &'static str {
        if self.current == "vite" {
            return "vite";
        }
        if self.current == "webpack" {
            return "webpack";
        }
        if self.vite_pkg && self.vite_config_name.is_some() {
            return "vite";
        }
        if self.webpack_pkg && self.webpack_config_name.is_some() {
            return "webpack";
        }
        "webpack"
    }
}

/// A single bundler backup folder under
/// `.nsforge/backups/bundler/{kind}/{timestamp}`.
#[derive(Clone, Debug, Default)]
pub struct BundlerBackup {
    /// "webpack" | "vite"
    pub kind: String,
    pub timestamp: String,
    pub files: Vec<String>,
}

/// Bundler action awaiting confirmation (backup restore / delete).
#[derive(Clone, Debug)]
pub enum BundlerPending {
    Restore { kind: String, timestamp: String },
    /// `kind`/`timestamp` are `None` to delete the whole backup history.
    Delete {
        kind: Option<String>,
        timestamp: Option<String>,
    },
}

/// Result of the sync check between `package.json` and `.nsforge/configs/plugins.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatus {
    pub is_synced: bool,
    pub last_synced: Option<u64>,
    pub package_modified: Option<u64>,
}

// ---------------------------------------------------------------------------
// Command execution
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandResult {
    pub status_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub command: Option<String>,
    pub resolved_path: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdbDevice {
    pub id: String,
    pub model: String,
    pub status: String,
    /// "android" | "ios" | "visionos"
    pub platform: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DoctorCheck {
    pub id: String,
    pub label: String,
    pub status: String,
    pub summary: String,
    pub details: Option<String>,
    pub hint: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NsReport {
    pub info: String,
    pub doctor: String,
    pub package_manager: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledPlugin {
    pub name: String,
    pub version: String,
    /// "plugin" or "common module"
    pub r#type: String,
    /// "Dependencies" or "Dev Dependencies"
    pub source: String,
}

/// Streaming status payload emitted while a NativeScript action runs.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessStatusPayload {
    pub status: String,
    pub action: String,
    pub device_id: Option<String>,
    pub exit_code: Option<i32>,
    pub message: Option<String>,
}

// ---------------------------------------------------------------------------
// Build / run configuration
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildConfig {
    pub platform: String,
    pub mode: String,
    pub format: String,
    pub build_type: String,
    #[serde(default)]
    pub clean: bool,
    pub key_store_path: Option<String>,
    pub key_store_password: Option<String>,
    pub key_store_alias: Option<String>,
    pub key_store_alias_password: Option<String>,
    pub additional_options: Option<String>,
    pub aot: Option<bool>,
    pub snapshot: Option<bool>,
    pub compile_snapshot: Option<bool>,
    pub uglify: Option<bool>,
    pub report: Option<bool>,
    pub source_map: Option<bool>,
    pub hidden_source_map: Option<bool>,
    pub force: Option<bool>,
    pub v8cache: Option<bool>,
    pub compile_sdk: Option<String>,
    pub copy_to: Option<String>,
}

impl Default for BuildConfig {
    fn default() -> Self {
        Self {
            platform: "android".to_string(),
            mode: "debug".to_string(),
            format: "apk".to_string(),
            build_type: "local".to_string(),
            clean: false,
            key_store_path: None,
            key_store_password: None,
            key_store_alias: None,
            key_store_alias_password: None,
            additional_options: None,
            aot: None,
            snapshot: None,
            compile_snapshot: None,
            uglify: None,
            report: None,
            source_map: None,
            hidden_source_map: None,
            force: None,
            v8cache: None,
            compile_sdk: None,
            copy_to: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunConfig {
    pub platform: String,
    /// "run" | "debug"
    pub action: String,
    pub mode: Option<String>,
    pub format: Option<String>,
    pub build_type: Option<String>,
    pub device_id: Option<String>,
    pub emulator: Option<bool>,
    pub debug_brk: Option<bool>,
    pub start: Option<bool>,
    pub timeout: Option<u32>,
    pub no_watch: Option<bool>,
    pub clean: Option<bool>,
    pub no_hmr: Option<bool>,
    pub aab: Option<bool>,
    pub force: Option<bool>,
    pub uglify: Option<bool>,
    pub aot: Option<bool>,
    pub snapshot: Option<bool>,
    pub v8cache: Option<bool>,
    pub compile_snapshot: Option<bool>,
    pub report: Option<bool>,
    pub source_map: Option<bool>,
    pub hidden_source_map: Option<bool>,
    pub additional_options: Option<String>,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            platform: "android".to_string(),
            action: "run".to_string(),
            mode: None,
            format: None,
            build_type: None,
            device_id: None,
            emulator: None,
            debug_brk: None,
            start: None,
            timeout: None,
            no_watch: None,
            clean: None,
            no_hmr: None,
            aab: None,
            force: None,
            uglify: None,
            aot: None,
            snapshot: None,
            v8cache: None,
            compile_snapshot: None,
            report: None,
            source_map: None,
            hidden_source_map: None,
            additional_options: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Platform availability
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct PlatformAvailability {
    pub available: bool,
    pub reason: String,
}

#[derive(Clone, Debug, Default)]
pub struct PlatformStatus {
    pub android: PlatformAvailability,
    pub ios: PlatformAvailability,
}

// ---------------------------------------------------------------------------
// Plugin catalogue (marketplace)
// ---------------------------------------------------------------------------

/// One entry of the plugin catalogue (Awesome list, NativeScript market or npm).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginCatalogEntry {
    pub name: String,
    pub package_name: String,
    pub description: String,
    pub url: String,
    pub top: String,
    pub sub: String,
    pub category: String,
    pub domain: String,
    pub added_at: Option<String>,
    pub author_name: Option<String>,
    pub author_url: Option<String>,
    /// "awesome" | "market" | "npm"
    pub source: String,
}
