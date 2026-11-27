//! Application state — the GPUI equivalent of the `App.tsx` component.
//!
//! All work that used to go through Tauri `invoke(...)` now calls the ported
//! functions in [`crate::core`] directly.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui_kit::component::input::{Input, InputState, TextareaState};
use gpui_kit::*;

use crate::core::db::Db;
use crate::core::ns::{self, NsAction, ResolvedCli};
use crate::core::process::ProcessHandle;
use crate::core::types::*;
use crate::core::{bundler, fs as corefs, marketplace, permissions, project, util};

/// Which screen the application is on while it boots.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BootStage {
    Splash,
    Ready,
}

/// Shared sink the streaming callbacks write into. Drained by [`AppRoot::pump`].
#[derive(Default)]
pub struct StreamSink {
    pub logs: Mutex<Vec<String>>,
    pub statuses: Mutex<Vec<(String, Option<i32>)>>,
}

impl StreamSink {
    pub fn push_log(&self, line: String) {
        if let Ok(mut logs) = self.logs.lock() {
            logs.push(line);
        }
    }

    pub fn push_status(&self, status: String, code: Option<i32>) {
        if let Ok(mut statuses) = self.statuses.lock() {
            statuses.push((status, code));
        }
    }
}

pub struct AppRoot {
    // -- boot ---------------------------------------------------------------
    pub boot_stage: BootStage,
    pub boot_status: String,
    pub boot_started: Instant,

    // -- navigation / theme -------------------------------------------------
    pub route: Route,
    pub theme: Theme,
    pub menu_open: Option<&'static str>,
    pub sidebar_collapsed: bool,

    // -- projects -----------------------------------------------------------
    pub db: Option<Db>,
    pub projects: Vec<ProjectRow>,
    pub active_project_path: Option<String>,
    pub actions_project_path: Option<String>,

    // -- environment --------------------------------------------------------
    pub is_mac: bool,
    pub platform_status: PlatformStatus,
    pub system_report: Option<NsReport>,
    pub is_refreshing_system_report: bool,
    pub resolved_cli: Option<ResolvedCli>,

    // -- modals -------------------------------------------------------------
    pub build_modal_open: bool,
    pub run_modal_open: bool,
    pub run_modal_platform: &'static str,
    pub run_modal_action: &'static str,
    pub about_modal_open: bool,
    pub sync_modal_open: bool,
    pub exit_modal_open: bool,
    pub project_details_path: Option<String>,

    // -- discovery ----------------------------------------------------------
    pub discover_open: bool,
    pub discover_loading: bool,
    pub discover_results: Vec<ProjectAnalysis>,

    // -- running processes --------------------------------------------------
    pub actions_running: bool,
    pub current_action: Option<String>,
    pub build_output_path: Option<String>,
    pub create_loading: bool,
    pub log_text: String,
    pub is_terminal_visible: bool,
    pub terminal_mode: u8,
    pub last_activity_time: i64,
    pub process_status: Option<ProcessStatusPayload>,
    pub process_handle: Option<Arc<ProcessHandle>>,
    sink: Arc<StreamSink>,

    // -- toasts -------------------------------------------------------------
    pub toast: Option<(String, ToastKind)>,
    pub toast_at: Option<Instant>,

    // -- app-mode data ------------------------------------------------------
    pub plugin_tab: PluginTab,
    pub installed_plugins: Vec<InstalledPlugin>,
    pub catalog: Vec<PluginCatalogEntry>,
    pub catalog_loading: bool,
    pub catalog_error: Option<String>,
    pub catalog_query: String,
    pub devices: Vec<AdbDevice>,
    pub adb_loading: bool,
    pub android_permissions: Vec<String>,
    pub ios_permissions: BTreeMap<String, String>,
    pub permissions_loading: bool,
    pub config_text: String,
    pub config_error: Option<String>,
    /// Detected Webpack/Vite state for the current project's Bundler tab.
    pub bundler_status: Option<BundlerStatus>,
    /// Bundler backup folders (newest first).
    pub bundler_backups: Vec<BundlerBackup>,
    /// A bundler action (backup/switch) is running.
    pub bundler_loading: bool,
    /// Backup restore/delete waiting for confirmation.
    pub bundler_pending: Option<BundlerPending>,
    /// Latest published `nativescript` version on npm, shown on the Home screen.
    pub latest_ns_version: Option<String>,
    /// A `nativescript@latest` lookup is in flight.
    pub ns_version_checking: bool,
    pub resource_source_path: String,
    pub resource_background: String,
    pub font_custom_map: BTreeMap<String, String>,
    pub setup_checks: HashMap<String, (bool, String)>,
    pub settings_checks: Vec<DoctorCheck>,
    pub activity_logs: Vec<ActivityLog>,
    /// Category filter on the Activity screen: "all" | "system" | "build" |
    /// "run" | "create-project" | "project".
    pub activity_filter: &'static str,

    // -- settings preferences ----------------------------------------------
    /// Default parent directory used when creating new projects.
    pub default_parent_dir: String,
    /// Package managers detected on the system (npm, yarn, pnpm, bun).
    pub available_pms: Vec<String>,
    /// Package manager the user picked in Settings.
    pub selected_pm: String,
    pub pm_detecting: bool,
    pub clear_logs_confirm_open: bool,
    pub reset_modal_open: bool,
    pub legal_viewer_open: bool,

    // -- app-mode view state ------------------------------------------------
    /// "android" | "ios" — active tab on the Permissions screen.
    pub permissions_platform: &'static str,
    /// "discover" | "installed" — active tab on the Plugins screen.
    pub plugins_view: &'static str,
    /// "plugins" | "common" | "dev" — sub-tab for installed packages.
    pub plugins_installed_tab: &'static str,
    /// "general" | "android" | "ios" | "cli" | "bundler" | "security" | "presets"
    pub config_tab: &'static str,
    /// Selected native file on the Platform Config screen.
    pub platform_config_file: &'static str,
    /// NativeScript resource action currently selected on the Resources screen.
    pub resource_action: &'static str,
    /// Manual npm install dialog visibility.
    pub manual_install_open: bool,
    /// Package awaiting uninstall confirmation.
    pub uninstall_target: Option<String>,
    /// Contents of the native file open on the Platform Config screen.
    pub platform_file_text: String,
    pub platform_file_exists: bool,
    pub platform_file_loading: bool,

    // -- setup wizard -------------------------------------------------------
    /// "intro" | "select-os" | "wizard" | "complete"
    pub setup_step: &'static str,
    /// "windows" | "linux" | "macos" | ""
    pub setup_os: &'static str,
    pub setup_agreed: bool,
    pub setup_index: usize,
    /// "privacy" | "terms" — active legal document tab on the intro screen.
    pub setup_doc_tab: &'static str,

    // -- config forms -------------------------------------------------------
    pub build_config: BuildConfig,
    pub run_config: RunConfig,
    /// Current step (1-5) of the Build wizard.
    pub build_step: usize,
    /// Current step (1-4) of the Run wizard.
    pub run_step: usize,
    pub create_name: String,
    pub create_parent: String,
    pub create_flavor: String,
    pub create_template: String,
    pub create_platform: String,

    // -- inputs -------------------------------------------------------------
    pub inputs: HashMap<String, Entity<InputState>>,
    pub textareas: HashMap<String, Entity<TextareaState>>,

    // -- scroll -------------------------------------------------------------
    pub content_scroll: ScrollHandle,
    pub terminal_scroll: ScrollHandle,
}

impl AppRoot {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            boot_stage: BootStage::Splash,
            boot_status: "Initializing…".to_string(),
            boot_started: Instant::now(),
            route: Route::Home,
            theme: Theme::Dark,
            menu_open: None,
            sidebar_collapsed: false,
            db: None,
            projects: Vec::new(),
            active_project_path: None,
            actions_project_path: None,
            is_mac: cfg!(target_os = "macos"),
            platform_status: PlatformStatus::default(),
            system_report: None,
            is_refreshing_system_report: false,
            resolved_cli: None,
            build_modal_open: false,
            run_modal_open: false,
            run_modal_platform: "android",
            run_modal_action: "run",
            about_modal_open: false,
            sync_modal_open: false,
            exit_modal_open: false,
            project_details_path: None,
            discover_open: false,
            discover_loading: false,
            discover_results: Vec::new(),
            actions_running: false,
            current_action: None,
            build_output_path: None,
            create_loading: false,
            log_text: String::new(),
            is_terminal_visible: false,
            terminal_mode: 1,
            last_activity_time: util::now_ms(),
            process_status: None,
            process_handle: None,
            sink: Arc::new(StreamSink::default()),
            toast: None,
            toast_at: None,
            plugin_tab: PluginTab::Awesome,
            installed_plugins: Vec::new(),
            catalog: Vec::new(),
            catalog_loading: false,
            catalog_error: None,
            catalog_query: String::new(),
            devices: Vec::new(),
            adb_loading: false,
            android_permissions: Vec::new(),
            ios_permissions: BTreeMap::new(),
            permissions_loading: false,
            config_text: String::new(),
            config_error: None,
            bundler_status: None,
            bundler_backups: Vec::new(),
            bundler_loading: false,
            bundler_pending: None,
            latest_ns_version: None,
            ns_version_checking: false,
            resource_source_path: String::new(),
            resource_background: "#FFFFFF".to_string(),
            font_custom_map: BTreeMap::new(),
            setup_checks: HashMap::new(),
            settings_checks: Vec::new(),
            activity_logs: Vec::new(),
            activity_filter: "all",
            default_parent_dir: String::new(),
            available_pms: Vec::new(),
            selected_pm: String::new(),
            pm_detecting: false,
            clear_logs_confirm_open: false,
            reset_modal_open: false,
            legal_viewer_open: false,
            permissions_platform: "android",
            plugins_view: "discover",
            plugins_installed_tab: "plugins",
            config_tab: "general",
            platform_config_file: "app.gradle",
            resource_action: "resources-generate-icons",
            manual_install_open: false,
            uninstall_target: None,
            platform_file_text: String::new(),
            platform_file_exists: false,
            platform_file_loading: false,
            setup_step: "intro",
            setup_os: "",
            setup_agreed: false,
            setup_index: 0,
            setup_doc_tab: "privacy",
            build_config: BuildConfig::default(),
            run_config: RunConfig::default(),
            build_step: 1,
            run_step: 1,
            create_name: "MyApp".to_string(),
            create_parent: util::home_dir()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default(),
            create_flavor: "angular".to_string(),
            create_template: "none".to_string(),
            create_platform: "android".to_string(),
            inputs: HashMap::new(),
            textareas: HashMap::new(),
            content_scroll: ScrollHandle::default(),
            terminal_scroll: ScrollHandle::default(),
        };
        this.boot(cx);
        this.start_pump(cx);
        this
    }

    // -----------------------------------------------------------------------
    // Inputs
    // -----------------------------------------------------------------------

    /// Returns the lazily-created input state for `key`.
    pub fn input(
        &mut self,
        key: &str,
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some(state) = self.inputs.get(key) {
            return state.clone();
        }
        let placeholder = placeholder.to_string();
        let default = match key {
            "create-name" => self.create_name.clone(),
            "create-parent" => self.create_parent.clone(),
            "resource-source" => self.resource_source_path.clone(),
            "resource-background" => self.resource_background.clone(),
            "config-search" => String::new(),
            _ => String::new(),
        };
        let state = cx.new(|cx| {
            let state = InputState::new(window, cx).placeholder(placeholder.clone());
            if default.is_empty() {
                state
            } else {
                state.default_value(default.clone())
            }
        });
        self.inputs.insert(key.to_string(), state.clone());
        state
    }

    pub fn input_value(&self, key: &str, cx: &App) -> String {
        self.inputs
            .get(key)
            .map(|state| state.read(cx).value().to_string())
            .unwrap_or_default()
    }

    pub fn text_input(
        &mut self,
        key: &str,
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let state = self.input(key, placeholder, window, cx);
        Input::new(&state)
    }

    /// Returns the lazily-created multi-line editor for `key`.
    pub fn textarea(
        &mut self,
        key: &str,
        default: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TextareaState> {
        if let Some(state) = self.textareas.get(key) {
            return state.clone();
        }
        let default = default.to_string();
        let state = cx.new(|cx| {
            TextareaState::new(window, cx).default_value(default.clone())
        });
        self.textareas.insert(key.to_string(), state.clone());
        state
    }

    pub fn textarea_value(&self, key: &str, cx: &App) -> String {
        self.textareas
            .get(key)
            .map(|state| state.read(cx).value().to_string())
            .unwrap_or_default()
    }

    // -----------------------------------------------------------------------
    // Derived helpers
    // -----------------------------------------------------------------------

    pub fn actions_project(&self) -> Option<&ProjectRow> {
        let path = self.actions_project_path.as_ref()?;
        self.projects.iter().find(|p| &p.path == path)
    }

    pub fn actions_project_name(&self) -> String {
        self.actions_project()
            .map(|p| p.name.clone())
            .or_else(|| self.actions_project_path.as_deref().map(util::folder_name))
            .unwrap_or_else(|| "No project selected".to_string())
    }

    pub fn is_app_mode(&self) -> bool {
        self.route.is_app_mode()
    }

    /// Switches route and lazily loads whatever that screen needs.
    pub fn navigate(&mut self, route: Route, cx: &mut Context<Self>) {
        self.menu_open = None;
        self.route = route;
        match route {
            Route::AppActions => self.load_devices(cx),
            Route::AppPlugins => {
                self.load_installed_plugins(cx);
                self.load_catalog(cx);
            }
            Route::AppPermissions => self.load_permissions(cx),
            Route::AppConfig => {
                self.load_config_text(cx);
                self.load_bundler_status(cx);
                self.load_bundler_backups(cx);
            }
            Route::AppPlatformConfig => self.load_platform_file(cx),
            Route::AppFonts => self.load_fonts(cx),
            Route::Activity => self.load_activity(cx),
            Route::Settings => self.load_package_managers(cx),
            _ => {}
        }
        cx.notify();
    }

    /// Reloads the activity feed from SQLite.
    pub fn load_activity(&mut self, cx: &mut Context<Self>) {
        let Some(db) = &self.db else { return };
        match db.list_activity(300) {
            Ok(rows) => self.activity_logs = rows,
            Err(err) => self.show_toast(format!("Failed to read activity: {}", err), ToastKind::Error),
        }
        let _ = cx;
    }

    pub fn show_toast(&mut self, message: impl Into<String>, kind: ToastKind) {
        self.toast = Some((message.into(), kind));
        self.toast_at = Some(Instant::now());
    }

    pub fn push_log(&mut self, text: impl AsRef<str>) {
        self.log_text.push_str(text.as_ref());
        if self.log_text.len() > 60_000 {
            let cut = self.log_text.len() - 48_000;
            self.log_text = self.log_text.split_off(cut);
        }
        self.is_terminal_visible = true;
    }

    pub fn log_activity(&self, activity_type: &str, description: &str, status: &str) {
        // Only the activity kinds the desktop app keeps.
        if !matches!(
            activity_type,
            "system" | "build" | "run" | "create-project" | "project"
        ) {
            return;
        }
        if let Some(db) = &self.db {
            let _ = db.log_activity(activity_type, description, status, None);
        }
    }

    // -----------------------------------------------------------------------
    // Background helpers
    // -----------------------------------------------------------------------

    /// Runs `work` on the background executor and applies its result on the
    /// main thread, then notifies the view.
    pub fn run_bg<T, W, A>(cx: &mut Context<Self>, work: W, apply: A)
    where
        T: Send + 'static,
        W: FnOnce() -> T + Send + 'static,
        A: FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    {
        let task = cx.background_executor().spawn(async move { work() });
        cx.spawn(async move |this, cx| {
            let value = task.await;
            let _ = this.update(cx, |this, cx| {
                apply(this, value, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Polls the streaming sink and hides stale toasts.
    fn start_pump(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(120))
                .await;
            let alive = this
                .update(cx, |this, cx| {
                    this.pump();
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !alive {
                break;
            }
        })
        .detach();
    }

    pub fn pump(&mut self) {
        let logs = {
            let mut guard = match self.sink.logs.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            std::mem::take(&mut *guard)
        };
        let had_logs = !logs.is_empty();
        for line in logs {
            let clean = util::strip_ansi(&line);
            self.log_text.push_str(&clean);
            if let Some(path) = util::extract_output_path(&clean) {
                self.build_output_path = Some(path);
            }
        }
        if self.log_text.len() > 60_000 {
            let cut = self.log_text.len() - 48_000;
            self.log_text = self.log_text.split_off(cut);
        }
        if had_logs {
            self.terminal_scroll.scroll_to_bottom();
        }

        let statuses = {
            let mut guard = match self.sink.statuses.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            std::mem::take(&mut *guard)
        };
        for (status, code) in statuses {
            self.apply_process_status(status, code);
        }

        if let Some(at) = self.toast_at {
            if at.elapsed() > Duration::from_secs(3) {
                self.toast = None;
                self.toast_at = None;
            }
        }

        if self.boot_stage == BootStage::Splash
            && self.boot_started.elapsed() > Duration::from_millis(1200)
        {
            self.boot_stage = BootStage::Ready;
        }
    }

    fn apply_process_status(&mut self, status: String, code: Option<i32>) {
        let action = self
            .current_action
            .clone()
            .unwrap_or_default();
        self.process_status = Some(ProcessStatusPayload {
            status: status.clone(),
            action,
            device_id: None,
            exit_code: code,
            message: None,
        });
        match status.as_str() {
            "finished" | "error" | "terminated" => {
                self.actions_running = false;
                self.create_loading = false;
                self.process_handle = None;
            }
            _ => {
                self.actions_running = true;
            }
        }
    }

    // -----------------------------------------------------------------------
    // Boot
    // -----------------------------------------------------------------------

    pub fn boot(&mut self, cx: &mut Context<Self>) {
        ns::setup_environment();
        self.resolved_cli = ns::resolve_cli();

        match Db::open(&util::data_dir().join("nsforge.db")) {
            Ok(db) => self.db = Some(db),
            Err(err) => {
                self.show_toast(format!("Database error: {}", err), ToastKind::Error);
            }
        }

        // Load cached system report.
        if let Some(db) = &self.db {
            let info = db.get_system_info("info").ok().flatten().unwrap_or_default();
            let doctor = db
                .get_system_info("doctor")
                .ok()
                .flatten()
                .unwrap_or_default();
            let pm = db
                .get_system_info("packageManager")
                .ok()
                .flatten()
                .unwrap_or_default();
            if !info.is_empty() || !doctor.is_empty() {
                self.system_report = Some(NsReport {
                    info,
                    doctor,
                    package_manager: pm,
                });
            }
        }

        // First-run detection: send the user to the setup wizard once.
        let setup_done = self
            .db
            .as_ref()
            .and_then(|db| db.get_system_info("setupCompleted").ok().flatten())
            .map(|value| value == "true")
            .unwrap_or(false);
        if !setup_done {
            self.route = Route::Setup;
        }

        self.refresh_projects(true, cx);
        self.refresh_system_report(cx);
        self.check_latest_ns_version(cx);
        self.settings_checks = ns::doctor_checks();
        self.restore_settings();
        self.log_activity("system", "Application Started", "success");
    }

    /// Fetches the latest published `nativescript` version from the npm registry.
    pub fn check_latest_ns_version(&mut self, cx: &mut Context<Self>) {
        if self.ns_version_checking {
            return;
        }
        self.ns_version_checking = true;
        Self::run_bg(
            cx,
            marketplace::latest_ns_version,
            |this, result, _cx| {
                this.ns_version_checking = false;
                if let Ok(version) = result {
                    this.latest_ns_version = Some(version);
                }
            },
        );
    }

    /// Restores persisted preferences (theme, default parent dir, package manager).
    fn restore_settings(&mut self) {
        if let Some(db) = &self.db {
            if let Ok(Some(theme)) = db.get_system_info("theme") {
                let theme = theme.trim().to_string();
                if !theme.is_empty() {
                    self.theme = Theme::from_str_opt(&theme);
                }
            }
            if let Ok(Some(dir)) = db.get_system_info("defaultParentDir") {
                let dir = dir.trim().to_string();
                if !dir.is_empty() {
                    self.default_parent_dir = dir.clone();
                    self.create_parent = dir;
                }
            }
        }
        if let Some(report) = &self.system_report {
            if let Some(pm) = extract_pm(&report.package_manager) {
                self.selected_pm = pm;
            }
        }
    }

    // -----------------------------------------------------------------------
    // Projects
    // -----------------------------------------------------------------------

    pub fn refresh_projects(&mut self, reanalyze: bool, cx: &mut Context<Self>) {
        let Some(db) = &self.db else { return };
        let rows = match db.list_projects() {
            Ok(rows) => rows,
            Err(err) => {
                self.show_toast(format!("Failed to read projects: {}", err), ToastKind::Error);
                return;
            }
        };

        let mut valid: Vec<ProjectRow> = Vec::new();
        let mut missing: Vec<ProjectRow> = Vec::new();

        for mut row in rows {
            if !corefs::path_exists(&row.path) {
                missing.push(row);
                continue;
            }
            if reanalyze || row.created_at.unwrap_or(0) == 0 {
                let analysis = project::analyze_project_path(&row.path);
                if let Some(db) = &self.db {
                    let _ = db.upsert_project(&analysis);
                }
                row.name = analysis.name.clone();
                row.created_at = Some(analysis.created_at as i64);
                row.nativescript_version = analysis.nativescript_version.clone();
                row.framework = analysis.framework.clone();
                row.platforms = serde_json::to_string(&analysis.platforms).unwrap_or_default();
                row.plugins_count = analysis.plugins_count as i64;
                row.permissions_count = analysis.permissions_count as i64;
                row.version_code = analysis.version_code.clone();
                row.version_name = analysis.version_name.clone();
                row.target_sdk = analysis.target_sdk.clone();
                row.min_sdk = analysis.min_sdk.clone();
            }
            valid.push(row);
        }

        if !missing.is_empty() {
            if let Some(db) = &self.db {
                for row in &missing {
                    let _ = db.remove_project(row.id);
                }
            }
            for row in &missing {
                if self.active_project_path.as_deref() == Some(row.path.as_str()) {
                    self.active_project_path = None;
                }
                if self.actions_project_path.as_deref() == Some(row.path.as_str()) {
                    self.actions_project_path = None;
                }
            }
        }

        valid.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        let paths: Vec<String> = valid.iter().map(|p| p.path.clone()).collect();
        self.projects = valid;

        if !paths.is_empty() {
            let paths = paths.clone();
            cx.background_executor()
                .spawn(async move {
                    let _ = corefs::bulk_set_project_icons(&paths);
                })
                .detach();
        }

        if self.active_project_path.is_none() {
            self.active_project_path = self.projects.first().map(|p| p.path.clone());
        }
        if self.actions_project_path.is_none() {
            self.actions_project_path = self.projects.first().map(|p| p.path.clone());
        }
        self.sync_platform_status(cx);
    }

    pub fn sync_platform_status(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.actions_project_path.clone() else {
            self.platform_status = PlatformStatus {
                android: PlatformAvailability {
                    available: false,
                    reason: "No project selected".to_string(),
                },
                ios: PlatformAvailability {
                    available: false,
                    reason: "No project selected".to_string(),
                },
            };
            return;
        };
        let known = self
            .actions_project()
            .map(|p| p.platforms_vec())
            .unwrap_or_default();
        let is_mac = self.is_mac;

        Self::run_bg(
            cx,
            move || {
                let packages = project::get_project_packages(&path).unwrap_or_default();
                detect_platform_status(&path, &packages, is_mac, &known)
            },
            |this, status, _cx| this.platform_status = status,
        );
    }

    pub fn browse_and_add_project(&mut self, cx: &mut Context<Self>) {
        let selected = rfd::FileDialog::new()
            .set_title("Select a NativeScript project folder")
            .pick_folder();
        let Some(path) = selected else { return };
        let path = path.to_string_lossy().to_string();

        let analysis = project::analyze_project_path(&path);
        if let Some(db) = &self.db {
            let _ = db.upsert_project(&analysis);
        }
        self.refresh_projects(false, cx);
        self.active_project_path = Some(path.clone());
        self.actions_project_path = Some(path.clone());
        self.route = Route::AppActions;
        self.log_activity("project", &format!("Added project: {}", analysis.name), "success");
        self.show_toast(format!("Added {}", analysis.name), ToastKind::Success);
    }

    pub fn scan_and_discover_projects(&mut self, cx: &mut Context<Self>) {
        let selected = rfd::FileDialog::new()
            .set_title("Select a folder to scan for NativeScript projects")
            .pick_folder();
        let Some(root) = selected else { return };
        let root = root.to_string_lossy().to_string();

        self.discover_open = true;
        self.discover_loading = true;
        self.discover_results.clear();

        Self::run_bg(
            cx,
            move || project::discover_projects(&root, 4),
            |this, result, _cx| {
                this.discover_loading = false;
                match result {
                    Ok(results) => {
                        this.log_activity(
                            "system",
                            &format!("Scanned for projects ({} found)", results.len()),
                            "success",
                        );
                        this.discover_results = results;
                    }
                    Err(err) => {
                        this.show_toast(format!("Scan failed: {}", err), ToastKind::Error);
                    }
                }
            },
        );
    }

    pub fn import_discovered(&mut self, analysis: ProjectAnalysis, cx: &mut Context<Self>) {
        if let Some(db) = &self.db {
            let _ = db.upsert_project(&analysis);
        }
        self.refresh_projects(false, cx);
        self.show_toast(
            format!("Project {} imported successfully!", analysis.name),
            ToastKind::Success,
        );
        self.log_activity("project", &format!("Imported project: {}", analysis.name), "success");
    }

    pub fn remove_project(&mut self, path: String, cx: &mut Context<Self>) {
        let name = util::folder_name(&path);
        if let Some(db) = &self.db {
            if let Ok(rows) = db.list_projects() {
                if let Some(row) = rows.iter().find(|r| r.path == path) {
                    let _ = db.remove_project(row.id);
                }
            }
        }
        if self.active_project_path.as_deref() == Some(path.as_str()) {
            self.active_project_path = None;
        }
        if self.actions_project_path.as_deref() == Some(path.as_str()) {
            self.actions_project_path = None;
        }
        let _ = corefs::remove_dir(
            std::path::Path::new(&path)
                .join(".nsforge")
                .to_string_lossy()
                .as_ref(),
        );
        self.log_activity("project", &format!("Removed project: {}", name), "success");
        self.refresh_projects(false, cx);
    }

    pub fn remove_all_projects(&mut self, cx: &mut Context<Self>) {
        if let Some(db) = &self.db {
            let _ = db.remove_all_projects();
        }
        self.active_project_path = None;
        self.actions_project_path = None;
        self.refresh_projects(false, cx);
        self.log_activity("project", "Cleared all projects from library", "success");
        self.show_toast("Project library cleared", ToastKind::Success);
    }

    pub fn re_analyze_project(&mut self, path: String, cx: &mut Context<Self>) {
        let analysis = project::analyze_project_path(&path);
        if let Some(db) = &self.db {
            let _ = db.upsert_project(&analysis);
        }
        self.refresh_projects(false, cx);
        self.log_activity("project", &format!("Re-analyzed project: {}", analysis.name), "success");
    }

    pub fn sync_project_metadata(&mut self, path: String, cx: &mut Context<Self>) {
        self.re_analyze_project(path.clone(), cx);
        let _ = ns::scan_ns_plugins(&path);
        self.show_toast("Project metadata synced", ToastKind::Info);
    }

    pub fn select_project(&mut self, path: Option<String>, cx: &mut Context<Self>) {
        self.active_project_path = path.clone();
        if let Some(path) = &path {
            self.actions_project_path = Some(path.clone());
            let _ = corefs::create_dir(
                std::path::Path::new(path)
                    .join(".nsforge")
                    .to_string_lossy()
                    .as_ref(),
            );
        }
        self.sync_platform_status(cx);
    }

    pub fn open_project_actions(&mut self, path: String, cx: &mut Context<Self>) {
        self.route = Route::AppActions;
        self.active_project_path = Some(path.clone());
        self.actions_project_path = Some(path.clone());
        self.re_analyze_project(path, cx);
    }

    pub fn reveal(&mut self, path: String) {
        if let Err(err) = corefs::reveal_in_explorer(&path) {
            self.show_toast(format!("Failed to open folder: {}", err), ToastKind::Error);
        }
    }

    pub fn open_external(&mut self, url: &str) {
        if let Err(err) = corefs::open_external(url) {
            self.show_toast(format!("Failed to open link: {}", err), ToastKind::Error);
        }
    }

    // -----------------------------------------------------------------------
    // System report
    // -----------------------------------------------------------------------

    pub fn refresh_system_report(&mut self, cx: &mut Context<Self>) {
        self.is_refreshing_system_report = true;
        Self::run_bg(
            cx,
            ns::get_ns_report,
            |this, result, _cx| {
                this.is_refreshing_system_report = false;
                match result {
                    Ok(report) => {
                        if let Some(db) = &this.db {
                            let _ = db.set_system_info("info", &report.info);
                            let _ = db.set_system_info("doctor", &report.doctor);
                            let _ = db.set_system_info("packageManager", &report.package_manager);
                        }
                        this.system_report = Some(report);
                        this.log_activity("system", "System health checks completed", "success");
                    }
                    Err(err) => {
                        this.log_activity("system", "System health checks failed", "error");
                        this.show_toast(format!("Health check failed: {}", err), ToastKind::Error);
                    }
                }
            },
        );
    }

    pub fn run_doctor(&mut self, cx: &mut Context<Self>) {
        self.settings_checks = ns::doctor_checks();
        if self.active_project_path.is_none() {
            if let Some(first) = self.projects.first() {
                self.active_project_path = Some(first.path.clone());
                self.actions_project_path = Some(first.path.clone());
            }
        }
        self.route = Route::AppPlatformConfig;
        self.refresh_system_report(cx);
        self.show_toast("Doctor checks refreshed", ToastKind::Info);
    }

    pub fn clear_logs(&mut self) {
        if let Some(db) = &self.db {
            let _ = db.clear_activity();
        }
        self.last_activity_time = util::now_ms();
        self.show_toast("Activity logs cleared", ToastKind::Success);
    }

    // -----------------------------------------------------------------------
    // Settings preferences
    // -----------------------------------------------------------------------

    /// Detects the package managers installed on the system.
    pub fn load_package_managers(&mut self, cx: &mut Context<Self>) {
        if self.pm_detecting {
            return;
        }
        self.pm_detecting = true;
        Self::run_bg(
            cx,
            ns::detect_available_package_managers,
            |this, pms, _cx| {
                this.pm_detecting = false;
                this.available_pms = pms;
            },
        );
    }

    /// Runs `ns package-manager set <pm>` with live output in the terminal.
    pub fn set_package_manager(&mut self, cx: &mut Context<Self>) {
        let pm = self.selected_pm.trim().to_string();
        if pm.is_empty() {
            self.show_toast("Select a package manager first", ToastKind::Warning);
            return;
        }
        let cwd = util::home_dir()
            .map(|p| p.to_string_lossy().to_string())
            .or_else(|| self.actions_project_path.clone())
            .unwrap_or_default();
        let args = vec!["package-manager".to_string(), "set".to_string(), pm.clone()];
        self.log_activity(
            "system",
            &format!("Set default package manager to {}", pm.to_uppercase()),
            "info",
        );
        self.start_stream(args, "package-manager".to_string(), None, cwd, cx);
    }

    /// Opens a folder picker and stores the default project parent directory.
    pub fn browse_default_parent_dir(&mut self, cx: &mut Context<Self>) {
        let picked = rfd::FileDialog::new()
            .set_title("Select Default Project Parent Directory")
            .pick_folder();
        let Some(dir) = picked else { return };
        let dir = dir.to_string_lossy().to_string();
        self.default_parent_dir = dir.clone();
        if let Some(db) = &self.db {
            let _ = db.set_system_info("defaultParentDir", &dir);
        }
        self.show_toast("Default parent directory updated.", ToastKind::Success);
        cx.notify();
    }

    /// Clears the stored default project parent directory.
    pub fn clear_default_parent_dir(&mut self, cx: &mut Context<Self>) {
        self.default_parent_dir.clear();
        if let Some(db) = &self.db {
            let _ = db.set_system_info("defaultParentDir", "");
        }
        self.show_toast("Default parent directory cleared.", ToastKind::Info);
        cx.notify();
    }

    /// Factory reset: wipes logs, agreements and cached report, then reopens setup.
    pub fn reset_app(&mut self, cx: &mut Context<Self>) {
        self.reset_modal_open = false;
        if let Some(db) = &self.db {
            let _ = db.clear_activity();
            let _ = db.set_system_info("setupCompleted", "false");
            let _ = db.set_system_info("defaultParentDir", "");
            let _ = db.set_system_info("info", "");
            let _ = db.set_system_info("doctor", "");
            let _ = db.set_system_info("packageManager", "");
        }
        self.activity_logs.clear();
        self.system_report = None;
        self.default_parent_dir.clear();
        self.selected_pm.clear();
        self.theme = Theme::Dark;
        self.setup_agreed = false;
        self.setup_step = "intro";
        self.setup_os = "";
        self.setup_index = 0;
        self.settings_checks = ns::doctor_checks();
        self.route = Route::Setup;
        self.show_toast("Application has been reset.", ToastKind::Success);
        cx.notify();
    }

    // -----------------------------------------------------------------------
    // Actions (ns / npm / npx / create)
    // -----------------------------------------------------------------------

    pub fn run_action(
        &mut self,
        action_id: &str,
        device_id: Option<String>,
        source_path: Option<String>,
        background: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(project_path) = self.actions_project_path.clone() else {
            self.show_toast("No project selected", ToastKind::Warning);
            return;
        };
        let Some(action) = NsAction::from_id(action_id) else {
            self.show_toast(format!("Unknown action: {}", action_id), ToastKind::Error);
            return;
        };

        let build_config = if action == NsAction::Build {
            Some(self.build_config.clone())
        } else {
            None
        };

        let args = match ns::build_ns_args(
            action,
            device_id.as_deref(),
            build_config.as_ref(),
            source_path.as_deref(),
            background.as_deref(),
        ) {
            Ok(args) => args,
            Err(err) => {
                self.show_toast(err, ToastKind::Error);
                return;
            }
        };

        self.start_stream(
            args,
            action_id.to_string(),
            device_id,
            project_path,
            cx,
        );
    }

    pub fn run_with_run_config(&mut self, cx: &mut Context<Self>) {
        let Some(project_path) = self.actions_project_path.clone() else {
            self.show_toast("No project selected", ToastKind::Warning);
            return;
        };
        let config = self.run_config.clone();
        let args = ns::build_run_args(&config, config.device_id.as_deref());
        let action_id = format!("{}-{}", config.action, config.platform);
        let device = config.device_id.clone();
        self.run_modal_open = false;
        self.start_stream(args, action_id, device, project_path, cx);
    }

    fn start_stream(
        &mut self,
        args: Vec<String>,
        action_id: String,
        device_id: Option<String>,
        project_path: String,
        cx: &mut Context<Self>,
    ) {
        let Some(cli) = self.resolved_cli.clone().or_else(ns::resolve_cli) else {
            self.show_toast(
                "NativeScript CLI ('ns') was not found on this system.",
                ToastKind::Error,
            );
            return;
        };
        self.resolved_cli = Some(cli.clone());

        let package_name = ns::read_package_name(&project_path);
        let sink = self.sink.clone();
        let log_sink = sink.clone();
        let status_sink = sink.clone();

        let started = Instant::now();
        match crate::core::process::spawn_streaming(
            &cli,
            &args,
            Some(project_path.as_str()),
            action_id.clone(),
            device_id.clone(),
            package_name,
            move |line| log_sink.push_log(line),
            move |status, code| status_sink.push_status(status, code),
        ) {
            Ok((handle, waiter)) => {
                let handle = Arc::new(handle);
                self.process_handle = Some(handle);
                self.actions_running = true;
                self.current_action = Some(action_id.clone());
                self.log_text.clear();
                self.build_output_path = None;
                self.is_terminal_visible = true;
                self.process_status = Some(ProcessStatusPayload {
                    status: "starting".to_string(),
                    action: action_id.clone(),
                    device_id,
                    exit_code: None,
                    message: None,
                });

                // Record the result in the activity log once the process ends.
                let project_name = util::folder_name(&project_path);
                let activity = activity_kind_for(&action_id);
                let sink_join = sink.clone();
                let waiter_task = cx
                    .background_executor()
                    .spawn(async move { waiter.join().ok().flatten() });
                cx.spawn(async move |this, cx| {
                    let code = waiter_task.await;
                    let duration = started.elapsed().as_millis() as u64;
                    let status = if code == Some(0) { "success" } else { "error" };
                    sink_join.push_status(
                        if code == Some(0) {
                            "finished".to_string()
                        } else {
                            "error".to_string()
                        },
                        code,
                    );
                    let _ = this.update(cx, |this, cx| {
                        let description = format!(
                            "{} on {} ({})",
                            action_id.replace('-', " ").to_uppercase(),
                            project_name,
                            util::format_duration(duration)
                        );
                        this.log_activity(activity, &description, status);
                        cx.notify();
                    });
                })
                .detach();
            }
            Err(err) => {
                self.show_toast(format!("Failed to start: {}", err), ToastKind::Error);
            }
        }
    }

    pub fn stop_running_action(&mut self) {
        if let Some(handle) = &self.process_handle {
            handle.terminate();
        }
        self.push_log("\n\n[PROCESS TERMINATED BY USER]\n");
        self.actions_running = false;
        self.create_loading = false;
        self.process_handle = None;
        self.log_activity("system", "Stopped running process", "info");
    }

    pub fn create_project(&mut self, cx: &mut Context<Self>) {
        let name = self.create_name.clone();
        let parent = self.create_parent.clone();
        if name.trim().is_empty() || parent.trim().is_empty() {
            self.show_toast("Project name and location are required", ToastKind::Warning);
            return;
        }
        let flavor = self.create_flavor.clone();
        let template = self.create_template.clone();
        let platform = self.create_platform.clone();

        let args = ns::build_create_args(&name, &flavor, &template, &platform);
        let Some(cli) = self.resolved_cli.clone().or_else(ns::resolve_cli) else {
            self.show_toast("NativeScript CLI ('ns') was not found.", ToastKind::Error);
            return;
        };

        self.create_loading = true;
        self.is_terminal_visible = true;
        self.log_text = "Starting project creation process...\n".to_string();
        self.current_action = Some("create".to_string());

        let sink = self.sink.clone();
        let status_sink = sink.clone();
        let log_sink = sink.clone();

        match crate::core::process::spawn_streaming(
            &cli,
            &args,
            Some(parent.as_str()),
            "create".to_string(),
            None,
            None,
            move |line| log_sink.push_log(line),
            move |status, code| status_sink.push_status(status, code),
        ) {
            Ok((handle, waiter)) => {
                let handle = Arc::new(handle);
                self.process_handle = Some(handle);
                let project_path = std::path::Path::new(&parent)
                    .join(&name)
                    .to_string_lossy()
                    .to_string();
                let project_path_bg = project_path.clone();
                let project_name = name.clone();
                let waiter_task = cx.background_executor().spawn(async move {
                    let code = waiter.join().ok().flatten();
                    let analysis = if code == Some(0) {
                        Some(project::analyze_project_path(&project_path_bg))
                    } else {
                        None
                    };
                    (code, analysis)
                });
                cx.spawn(async move |this, cx| {
                    let (code, analysis) = waiter_task.await;
                    let _ = this.update(cx, |this, cx| {
                        this.create_loading = false;
                        if let Some(analysis) = analysis {
                            if let Some(db) = &this.db {
                                let _ = db.upsert_project(&analysis);
                            }
                            let _ = corefs::set_project_folder_icon(&project_path);
                            this.log_text.push_str("\nProject created successfully!\n");
                            this.show_toast("Project created successfully!", ToastKind::Success);
                            this.log_activity(
                                "create-project",
                                &format!("Created project: {}", analysis.name),
                                "success",
                            );
                            this.active_project_path = Some(project_path.clone());
                            this.actions_project_path = Some(project_path.clone());
                            this.route = Route::AppActions;
                            this.refresh_projects(false, cx);
                        } else {
                            let _ = code;
                            this.show_toast(
                                "Failed to create project. Check terminal.",
                                ToastKind::Error,
                            );
                            this.log_activity(
                                "create-project",
                                &format!("Failed to create project: {}", project_name),
                                "error",
                            );
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            Err(err) => {
                self.create_loading = false;
                self.show_toast(format!("Failed to create project: {}", err), ToastKind::Error);
            }
        }
    }

    // -----------------------------------------------------------------------
    // App-mode data
    // -----------------------------------------------------------------------

    pub fn load_installed_plugins(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.actions_project_path.clone() else {
            return;
        };
        Self::run_bg(
            cx,
            move || ns::scan_ns_plugins(&path),
            |this, result, _cx| match result {
                Ok(plugins) => this.installed_plugins = plugins,
                Err(err) => {
                    this.installed_plugins.clear();
                    this.catalog_error = Some(err);
                }
            },
        );
    }

    pub fn load_catalog(&mut self, cx: &mut Context<Self>) {
        self.catalog_loading = true;
        self.catalog_error = None;
        let tab = self.plugin_tab;
        let query = self.catalog_query.clone();
        Self::run_bg(
            cx,
            move || match tab {
                PluginTab::Awesome => marketplace::fetch_awesome(),
                PluginTab::Market => marketplace::fetch_market(),
                PluginTab::Npm => {
                    if query.trim().is_empty() {
                        Ok(Vec::new())
                    } else {
                        marketplace::search_npm(&query)
                    }
                }
            },
            |this, result, _cx| {
                this.catalog_loading = false;
                match result {
                    Ok(list) => this.catalog = list,
                    Err(err) => {
                        this.catalog.clear();
                        this.catalog_error = Some(err);
                    }
                }
            },
        );
    }

    pub fn set_plugin_tab(&mut self, tab: PluginTab, cx: &mut Context<Self>) {
        if self.plugin_tab == tab {
            return;
        }
        self.plugin_tab = tab;
        self.catalog.clear();
        if tab != PluginTab::Npm || !self.catalog_query.trim().is_empty() {
            self.load_catalog(cx);
        }
    }

    pub fn load_devices(&mut self, cx: &mut Context<Self>) {
        self.adb_loading = true;
        Self::run_bg(
            cx,
            ns::get_adb_devices,
            |this, result, _cx| {
                this.adb_loading = false;
                match result {
                    Ok(devices) => this.devices = devices,
                    Err(_) => this.devices.clear(),
                }
            },
        );
    }

    pub fn load_permissions(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.actions_project_path.clone() else {
            return;
        };
        self.permissions_loading = true;
        let path2 = path.clone();
        Self::run_bg(
            cx,
            move || (permissions::get_android_permissions(&path), permissions::get_ios_permissions(&path2)),
            |this, (android, ios), _cx| {
                this.permissions_loading = false;
                this.android_permissions = android.unwrap_or_default();
                this.ios_permissions = ios.unwrap_or_default();
            },
        );
    }

    pub fn toggle_android_permission(&mut self, name: String) {
        if let Some(index) = self.android_permissions.iter().position(|p| p == &name) {
            self.android_permissions.remove(index);
        } else {
            self.android_permissions.push(name);
        }
    }

    pub fn toggle_ios_permission(&mut self, name: String, description: String) {
        if self.ios_permissions.contains_key(&name) {
            self.ios_permissions.remove(&name);
        } else {
            self.ios_permissions.insert(name, description);
        }
    }

    pub fn save_ios_permissions(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.actions_project_path.clone() else {
            return;
        };
        let map = self.ios_permissions.clone();
        Self::run_bg(
            cx,
            move || permissions::save_ios_permissions(&path, &map),
            |this, result, _cx| match result {
                Ok(_) => {
                    this.log_activity("project", "Saved iOS permissions", "success");
                    this.show_toast("iOS permissions saved", ToastKind::Success);
                }
                Err(err) => this.show_toast(err, ToastKind::Error),
            },
        );
    }

    pub fn save_permissions(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.actions_project_path.clone() else {
            return;
        };
        let android = self.android_permissions.clone();
        let project_path = path.clone();
        Self::run_bg(
            cx,
            move || {
                let auth = std::env::var("ANDROID_HOME").is_ok();
                let _ = auth;
                let manifest = std::path::Path::new(&project_path)
                    .join("App_Resources")
                    .join("Android")
                    .join("src")
                    .join("main")
                    .join("AndroidManifest.xml");
                permissions::save_android_permissions(
                    &project_path,
                    &android,
                )
                .map_err(|e| e.to_string())
                .map(|_| manifest.to_string_lossy().to_string())
            },
            move |this, result, _cx| {
                let _ = path;
                match result {
                    Ok(_) => {
                        this.log_activity("project", "Saved Android permissions", "success");
                        this.show_toast("Android permissions saved", ToastKind::Success);
                    }
                    Err(err) => this.show_toast(err, ToastKind::Error),
                }
            },
        );
    }

    pub fn load_config_text(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.actions_project_path.clone() else {
            return;
        };
        Self::run_bg(
            cx,
            move || {
                let ns_config = project::read_ns_config(&path);
                let project_config = corefs::read_text_file(
                    &std::path::Path::new(&path)
                        .join(".nsforge")
                        .join("config.json")
                        .to_string_lossy(),
                )
                .unwrap_or_default();
                (ns_config, project_config)
            },
            |this, (ns_config, project_config), _cx| {
                this.config_error = None;
                let mut text = String::new();
                match ns_config {
                    Ok(raw) => {
                        text.push_str("// ns.config.json\n");
                        text.push_str(&raw);
                    }
                    Err(err) => {
                        this.config_error = Some(err);
                    }
                }
                if !project_config.trim().is_empty() {
                    text.push_str("\n\n// .nsforge/config.json\n");
                    text.push_str(&project_config);
                }
                this.config_text = text;
                this.textareas.remove("config-text");
            },
        );
    }

    pub fn save_config_text(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.actions_project_path.clone() else {
            return;
        };
        let content = self.config_text.clone();
        Self::run_bg(
            cx,
            move || project::write_ns_config(&path, &content),
            |this, result, _cx| match result {
                Ok(_) => {
                    this.log_activity("project", "Saved ns.config.json", "success");
                    this.show_toast("Configuration saved", ToastKind::Success);
                }
                Err(err) => this.show_toast(err, ToastKind::Error),
            },
        );
    }

    // -----------------------------------------------------------------------
    // Bundler (Project Config → Bundler tab)
    // -----------------------------------------------------------------------

    /// Detects which bundler the selected project currently uses.
    pub fn load_bundler_status(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.actions_project_path.clone() else {
            self.bundler_status = None;
            return;
        };
        Self::run_bg(
            cx,
            move || bundler::detect_bundler_status(&path),
            |this, status, _cx| this.bundler_status = Some(status),
        );
    }

    /// Reloads the list of bundler backups.
    pub fn load_bundler_backups(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.actions_project_path.clone() else {
            self.bundler_backups.clear();
            return;
        };
        Self::run_bg(
            cx,
            move || bundler::list_backups(&path),
            |this, backups, _cx| this.bundler_backups = backups,
        );
    }

    /// Takes a manual snapshot of the current bundler state.
    pub fn bundler_backup_now(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.actions_project_path.clone() else {
            return;
        };
        let kind = self
            .bundler_status
            .as_ref()
            .map(|s| s.effective().to_string())
            .unwrap_or_else(|| "webpack".to_string());
        self.bundler_loading = true;
        Self::run_bg(
            cx,
            move || bundler::perform_backup(&path, &kind),
            |this, result, cx| {
                this.bundler_loading = false;
                match result {
                    Ok(_) => {
                        this.show_toast("Bundler backup created", ToastKind::Success);
                        this.log_activity("project", "Created bundler backup", "success");
                        this.load_bundler_backups(cx);
                    }
                    Err(err) => this.show_toast(format!("Backup failed: {}", err), ToastKind::Error),
                }
            },
        );
    }

    /// Switches the project to the given bundler (`"vite"` or `"webpack"`).
    pub fn bundler_switch(&mut self, target: &'static str, cx: &mut Context<Self>) {
        let Some(path) = self.actions_project_path.clone() else {
            return;
        };
        self.bundler_loading = true;
        self.is_terminal_visible = true;
        Self::run_bg(
            cx,
            move || bundler::switch_bundler(&path, target),
            move |this, (logs, result), cx| {
                this.bundler_loading = false;
                for line in logs {
                    this.push_log(line);
                }
                match result {
                    Ok(_) => {
                        this.show_toast(format!("Switched to {}", target), ToastKind::Success);
                        this.log_activity(
                            "project",
                            &format!("Switched bundler to {}", target),
                            "success",
                        );
                    }
                    Err(err) => this.show_toast(
                        format!("Failed to switch bundler: {}", err),
                        ToastKind::Error,
                    ),
                }
                this.load_bundler_status(cx);
                this.load_bundler_backups(cx);
                this.load_config_text(cx);
            },
        );
    }

    /// Confirms and restores a bundler backup, then re-syncs packages.
    pub fn bundler_restore(&mut self, kind: String, timestamp: String, cx: &mut Context<Self>) {
        let Some(path) = self.actions_project_path.clone() else {
            return;
        };
        self.bundler_pending = None;
        self.bundler_loading = true;
        Self::run_bg(
            cx,
            move || {
                let restored = bundler::restore_backup(&path, &kind, &timestamp)?;
                let install = crate::core::process::run_command_vec(
                    "npm",
                    vec!["install".to_string()],
                    Some(&path),
                );
                Ok::<_, String>((restored, install))
            },
            |this, result, cx| {
                this.bundler_loading = false;
                match result {
                    Ok(_) => {
                        this.show_toast("Restored from backup", ToastKind::Success);
                        this.log_activity("project", "Restored bundler backup", "success");
                    }
                    Err(err) => this.show_toast(format!("Restore failed: {}", err), ToastKind::Error),
                }
                this.load_bundler_status(cx);
                this.load_bundler_backups(cx);
                this.load_config_text(cx);
            },
        );
    }

    /// Deletes one backup (or the whole history when both args are `None`).
    pub fn bundler_delete_backup(
        &mut self,
        kind: Option<String>,
        timestamp: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = self.actions_project_path.clone() else {
            return;
        };
        self.bundler_pending = None;
        Self::run_bg(
            cx,
            move || bundler::delete_backup(&path, kind.as_deref(), timestamp.as_deref()),
            |this, result, cx| match result {
                Ok(_) => {
                    this.show_toast("Backup deleted", ToastKind::Success);
                    this.load_bundler_backups(cx);
                }
                Err(err) => this.show_toast(format!("Delete failed: {}", err), ToastKind::Error),
            },
        );
    }

    /// Absolute path of the native file selected on the Platform Config screen.
    pub fn platform_file_path(&self) -> Option<String> {
        let root = self.actions_project_path.clone()?;
        let relative = match self.platform_config_file {
            "app.gradle" => "App_Resources/Android/app.gradle",
            "before-plugins.gradle" => "App_Resources/Android/before-plugins.gradle",
            "build.xcconfig" => "App_Resources/iOS/build.xcconfig",
            "Info.plist" => "App_Resources/iOS/Info.plist",
            _ => return None,
        };
        Some(
            std::path::Path::new(&root)
                .join(relative)
                .to_string_lossy()
                .to_string(),
        )
    }

    /// Selects a native file and loads its contents into the editor.
    pub fn open_platform_file(&mut self, file: &'static str, cx: &mut Context<Self>) {
        self.platform_config_file = file;
        self.load_platform_file(cx);
    }

    pub fn load_platform_file(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.platform_file_path() else {
            return;
        };
        self.platform_file_loading = true;
        self.textareas.remove("platform-file-text");
        Self::run_bg(
            cx,
            move || {
                let exists = corefs::path_exists(&path);
                let text = if exists {
                    corefs::read_text_file(&path).unwrap_or_default()
                } else {
                    String::new()
                };
                (exists, text)
            },
            |this, (exists, text), _cx| {
                this.platform_file_loading = false;
                this.platform_file_exists = exists;
                this.platform_file_text = text;
                this.textareas.remove("platform-file-text");
            },
        );
    }

    pub fn save_platform_file(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.platform_file_path() else {
            return;
        };
        let content = self.platform_file_text.clone();
        let dir = std::path::Path::new(&path)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        Self::run_bg(
            cx,
            move || {
                let _ = corefs::create_dir(&dir);
                corefs::write_text_file(&path, &content)
            },
            |this, result, _cx| match result {
                Ok(_) => {
                    this.log_activity("project", "Saved native platform file", "success");
                    this.show_toast("File saved", ToastKind::Success);
                }
                Err(err) => this.show_toast(err, ToastKind::Error),
            },
        );
    }

    pub fn load_fonts(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.actions_project_path.clone() else {
            return;
        };
        Self::run_bg(
            cx,
            move || {
                corefs::read_text_file(
                    &std::path::Path::new(&path)
                        .join(".nsforge")
                        .join("configs")
                        .join("fonts.json")
                        .to_string_lossy(),
                )
            },
            |this, result, _cx| {
                if let Ok(raw) = result {
                    if let Ok(map) = serde_json::from_str::<BTreeMap<String, String>>(&raw) {
                        this.font_custom_map = map;
                    }
                }
            },
        );
    }

    pub fn save_fonts(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.actions_project_path.clone() else {
            return;
        };
        let map = self.font_custom_map.clone();
        Self::run_bg(
            cx,
            move || {
                let dir = std::path::Path::new(&path).join(".nsforge").join("configs");
                let _ = std::fs::create_dir_all(&dir);
                std::fs::write(
                    dir.join("fonts.json"),
                    serde_json::to_string_pretty(&map).unwrap_or_default(),
                )
                .map_err(|e| e.to_string())
            },
            |this, result, _cx| match result {
                Ok(_) => this.show_toast("Font mapping saved", ToastKind::Success),
                Err(err) => this.show_toast(err, ToastKind::Error),
            },
        );
    }

    pub fn verify_tool(&mut self, tool: &'static str, cx: &mut Context<Self>) {
        Self::run_bg(
            cx,
            move || ns::verify_tool(tool),
            move |this, result, _cx| match result {
                Ok(res) => {
                    let text = if res.stdout.trim().is_empty() {
                        res.stderr.trim().to_string()
                    } else {
                        res.stdout.trim().to_string()
                    };
                    this.setup_checks.insert(tool.to_string(), (true, text));
                }
                Err(err) => {
                    this.setup_checks.insert(tool.to_string(), (false, err));
                }
            },
        );
    }

    pub fn complete_setup(&mut self, cx: &mut Context<Self>) {
        if let Some(db) = &self.db {
            let _ = db.set_system_info("setupCompleted", "true");
        }
        self.setup_step = "complete";
        let _ = cx;
    }

    /// Leaves the onboarding flow and returns to the project library.
    pub fn finish_setup(&mut self, cx: &mut Context<Self>) {
        self.route = Route::Home;
        self.log_activity("system", "Setup completed", "success");
        self.show_toast("You're all set!", ToastKind::Success);
        let _ = cx;
    }

    /// Re-opens the first-run wizard from Settings.
    pub fn restart_setup(&mut self, cx: &mut Context<Self>) {
        self.setup_step = "intro";
        self.setup_os = "";
        self.setup_index = 0;
        self.route = Route::Setup;
        cx.notify();
    }

    /// Installs an npm package into the active project via `ns plugin add`.
    pub fn install_plugin(&mut self, package: String, cx: &mut Context<Self>) {
        let package = package.trim().to_string();
        if package.is_empty() {
            return;
        }
        self.manual_install_open = false;
        self.run_action("plugin-add", None, Some(package), None, cx);
    }

    /// Removes an installed package via `ns plugin remove`.
    pub fn uninstall_plugin(&mut self, package: String, cx: &mut Context<Self>) {
        self.uninstall_target = None;
        self.run_action("plugin-remove", None, Some(package), None, cx);
    }

    /// Runs one of the native resource generation actions.
    pub fn run_resource_action(&mut self, cx: &mut Context<Self>) {
        let action = self.resource_action;
        let source = self.resource_source_path.trim().to_string();
        let background = self.resource_background.trim().to_string();
        let source = if source.is_empty() { None } else { Some(source) };
        let background = if background.is_empty() {
            None
        } else {
            Some(background)
        };
        self.run_action(action, None, source, background, cx);
    }

    /// Switches to `theme`, persists it and re-themes the embedded widgets.
    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        if let Some(db) = &self.db {
            let _ = db.set_system_info("theme", theme.as_str());
        }
        crate::ui::apply_component_theme(theme, cx);
        cx.notify();
    }

    /// Toggles between the dark and light palettes.
    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        let next = match self.theme {
            Theme::Dark => Theme::Light,
            Theme::Light => Theme::Dark,
        };
        self.set_theme(next, cx);
    }
}

/// Platform availability detection — port of `detectPlatforms` in `platformDetection.ts`.
fn detect_platform_status(
    project_path: &str,
    packages: &BTreeMap<String, String>,
    is_mac: bool,
    known_platforms: &[String],
) -> PlatformStatus {
    let is_android = |p: &String| p.to_lowercase().contains("android");
    let is_ios = |p: &String| p.to_lowercase().contains("ios");

    let has_android_pkg =
        packages.contains_key("@nativescript/android") || known_platforms.iter().any(|p| is_android(p));
    let has_ios_pkg =
        packages.contains_key("@nativescript/ios") || known_platforms.iter().any(|p| is_ios(p));

    let android = if !has_android_pkg {
        PlatformAvailability {
            available: false,
            reason: "Platform Android needs to be added to the project.".to_string(),
        }
    } else if !corefs::path_exists(
        &std::path::Path::new(project_path)
            .join("node_modules")
            .join("@nativescript")
            .join("android")
            .to_string_lossy(),
    ) {
        PlatformAvailability {
            available: false,
            reason: "Android runtime not installed. It will be added automatically on run.".to_string(),
        }
    } else {
        PlatformAvailability {
            available: true,
            reason: String::new(),
        }
    };

    let ios = if !is_mac {
        PlatformAvailability {
            available: false,
            reason: "iOS development requires macOS".to_string(),
        }
    } else if !has_ios_pkg {
        PlatformAvailability {
            available: false,
            reason: "Platform iOS needs to be added to the project.".to_string(),
        }
    } else if !corefs::path_exists(
        &std::path::Path::new(project_path)
            .join("node_modules")
            .join("@nativescript")
            .join("ios")
            .to_string_lossy(),
    ) {
        PlatformAvailability {
            available: false,
            reason: "iOS runtime not installed. It will be added automatically on run.".to_string(),
        }
    } else {
        PlatformAvailability {
            available: true,
            reason: String::new(),
        }
    };

    PlatformStatus { android, ios }
}

fn activity_kind_for(action_id: &str) -> &'static str {
    if action_id.starts_with("build") {
        "build"
    } else if action_id.starts_with("run") || action_id.starts_with("debug") {
        "run"
    } else {
        "system"
    }
}

/// Extracts a package manager name (npm / yarn / pnpm / bun) from free text.
fn extract_pm(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    for pm in ["pnpm", "yarn", "npm", "bun"] {
        if lower.contains(pm) {
            return Some(pm.to_string());
        }
    }
    None
}
