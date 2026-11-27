//! NativeScript CLI integration — port of `src-tauri/src/commands/ns.rs`.

use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use super::process::{run_command, run_command_vec, run_resolved};
use super::types::{
    AdbDevice, BuildConfig, CommandResult, DoctorCheck, InstalledPlugin, NsReport, RunConfig,
};

// ---------------------------------------------------------------------------
// Environment
// ---------------------------------------------------------------------------

/// Sets `ANDROID_HOME` / `JAVA_HOME` when they are not already defined.
pub fn setup_environment() {
    if std::env::var("ANDROID_HOME").is_err() && std::env::var("ANDROID_SDK_ROOT").is_err() {
        #[cfg(target_os = "windows")]
        if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
            let sdk_path = PathBuf::from(local_appdata).join("Android").join("Sdk");
            if sdk_path.exists() {
                std::env::set_var("ANDROID_HOME", &sdk_path);
            } else {
                for path in ["C:\\Android\\sdk", "C:\\Program Files (x86)\\Android\\android-sdk"] {
                    let p = PathBuf::from(path);
                    if p.exists() {
                        std::env::set_var("ANDROID_HOME", &p);
                        break;
                    }
                }
            }
        }
        #[cfg(target_os = "macos")]
        if let Ok(home) = std::env::var("HOME") {
            let sdk_path = PathBuf::from(home).join("Library").join("Android").join("sdk");
            if sdk_path.exists() {
                std::env::set_var("ANDROID_HOME", &sdk_path);
            }
        }
        #[cfg(target_os = "linux")]
        if let Ok(home) = std::env::var("HOME") {
            let sdk_path = PathBuf::from(home).join("Android").join("Sdk");
            if sdk_path.exists() {
                std::env::set_var("ANDROID_HOME", &sdk_path);
            }
        }
    }

    if std::env::var("JAVA_HOME").is_err() {
        #[cfg(target_os = "windows")]
        {
            for base_dir in [
                PathBuf::from("C:\\Program Files\\Java"),
                PathBuf::from("C:\\Program Files\\Eclipse Adoptium"),
            ] {
                if base_dir.exists() {
                    if let Ok(entries) = fs::read_dir(base_dir) {
                        for entry in entries.flatten() {
                            if entry.path().is_dir() {
                                std::env::set_var("JAVA_HOME", entry.path());
                                return;
                            }
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// CLI resolution
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct ResolvedCli {
    pub launcher: String,
    pub base_args: Vec<String>,
    pub display: String,
}

fn cli_cache() -> &'static Mutex<Option<ResolvedCli>> {
    static CACHE: OnceLock<Mutex<Option<ResolvedCli>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn path_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|v| std::env::split_paths(&v).collect())
        .unwrap_or_default();

    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            dirs.push(PathBuf::from(appdata).join("npm"));
        }
        if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
            dirs.push(PathBuf::from(local_appdata).join("npm"));
        }
    }
    if let Ok(nvm_bin) = std::env::var("NVM_BIN") {
        dirs.push(PathBuf::from(nvm_bin));
    }
    if let Ok(nvm_dir) = std::env::var("NVM_DIR") {
        let versions = PathBuf::from(nvm_dir).join("versions").join("node");
        if let Ok(entries) = fs::read_dir(versions) {
            for entry in entries.flatten() {
                dirs.push(entry.path().join("bin"));
            }
        }
    }
    if run_command("node", &["-v"], None).is_ok() {
        if let Ok(prefix) = run_command("npm", &["config", "get", "prefix"], None) {
            let prefix = prefix.stdout.trim().to_string();
            if !prefix.is_empty() {
                let prefix_path = PathBuf::from(&prefix);
                dirs.push(prefix_path.clone());
                dirs.push(prefix_path.join("bin"));
            }
        }
    }
    dirs
}

fn first_existing_in_dirs(dirs: &[PathBuf], names: &[&str]) -> Option<PathBuf> {
    for dir in dirs {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Resolves the NativeScript CLI, using (and filling) a process-wide cache.
pub fn resolve_cli() -> Option<ResolvedCli> {
    if let Ok(guard) = cli_cache().lock() {
        if let Some(cached) = guard.as_ref() {
            return Some(cached.clone());
        }
    }

    // Fast path: the usual npm global locations.
    #[cfg(target_os = "windows")]
    {
        let mut found = None;
        let candidates = [
            std::env::var("APPDATA").ok().map(|p| PathBuf::from(p).join("npm")),
            std::env::var("LOCALAPPDATA").ok().map(|p| PathBuf::from(p).join("npm")),
        ];
        'outer: for path in candidates.into_iter().flatten() {
            for name in ["ns.cmd", "nativescript.cmd"] {
                let candidate = path.join(name);
                if candidate.is_file() {
                    let path_str = candidate.to_string_lossy().to_string();
                    found = Some(ResolvedCli {
                        launcher: "cmd".to_string(),
                        base_args: vec!["/C".to_string(), path_str.clone()],
                        display: format!("cmd /C {}", path_str),
                    });
                    break 'outer;
                }
            }
        }
        if let Some(r) = found {
            store_cli(&r);
            return Some(r);
        }
    }

    let dirs = path_dirs();

    #[cfg(target_os = "windows")]
    let names = ["ns.cmd", "ns.exe", "nativescript.cmd", "nativescript.exe", "tns.cmd", "tns.exe"];
    #[cfg(not(target_os = "windows"))]
    let names = ["ns", "nativescript", "tns"];

    if let Some(path) = first_existing_in_dirs(&dirs, &names) {
        let path_str = path.to_string_lossy().to_string();

        #[cfg(target_os = "windows")]
        {
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if ext == "cmd" || ext == "bat" {
                let r = ResolvedCli {
                    launcher: "cmd".to_string(),
                    base_args: vec!["/C".to_string(), path_str.clone()],
                    display: format!("cmd /C {}", path_str),
                };
                store_cli(&r);
                return Some(r);
            }
        }

        let r = ResolvedCli {
            launcher: path_str.clone(),
            base_args: Vec::new(),
            display: path_str,
        };
        store_cli(&r);
        return Some(r);
    }

    if run_command("ns", &["--version"], None).is_ok() {
        let r = ResolvedCli {
            launcher: "ns".to_string(),
            base_args: Vec::new(),
            display: "ns".to_string(),
        };
        store_cli(&r);
        return Some(r);
    }

    None
}

fn store_cli(cli: &ResolvedCli) {
    if let Ok(mut guard) = cli_cache().lock() {
        *guard = Some(cli.clone());
    }
}

// ---------------------------------------------------------------------------
// Tool verification
// ---------------------------------------------------------------------------

pub fn verify_tool(tool: &str) -> Result<CommandResult, String> {
    setup_environment();

    let (program, args, env_vars): (&str, Vec<&str>, Vec<&str>) = match tool {
        "node" => ("node", vec!["-v"], vec![]),
        "javac" => ("javac", vec!["-version"], vec!["JAVA_HOME"]),
        "adb" => (
            if cfg!(target_os = "windows") { "adb.exe" } else { "adb" },
            vec!["--version"],
            vec!["ANDROID_HOME", "ANDROID_SDK_ROOT"],
        ),
        "ns" => {
            if let Some(cli) = resolve_cli() {
                let mut full_args = cli.base_args.clone();
                full_args.push("-v".to_string());
                return run_command_vec(&cli.launcher, full_args, None);
            }
            ("ns", vec!["-v"], vec![])
        }
        "brew" => ("brew", vec!["--version"], vec![]),
        "xcode-select" => ("xcode-select", vec!["-p"], vec![]),
        "pod" => ("pod", vec!["--version"], vec![]),
        _ => return Err(format!("Unknown tool: {}", tool)),
    };

    if let Ok(res) = run_command(program, &args, None) {
        if res.status_code == Some(0) {
            return Ok(res);
        }
    }

    let mut search_roots: Vec<PathBuf> = Vec::new();
    for env_var in env_vars {
        if let Ok(root) = std::env::var(env_var) {
            search_roots.push(PathBuf::from(root));
        }
    }

    #[cfg(target_os = "windows")]
    if tool == "adb" || tool == "javac" {
        if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
            let sdk_path = PathBuf::from(local_appdata).join("Android").join("Sdk");
            if sdk_path.exists() {
                if std::env::var("ANDROID_HOME").is_err() {
                    std::env::set_var("ANDROID_HOME", &sdk_path);
                }
                search_roots.push(sdk_path);
            }
        }
        for path in ["C:\\Android\\sdk", "C:\\Program Files (x86)\\Android\\android-sdk"] {
            let p = PathBuf::from(path);
            if p.exists() {
                if std::env::var("ANDROID_HOME").is_err() {
                    std::env::set_var("ANDROID_HOME", &p);
                }
                search_roots.push(p);
            }
        }
        if tool == "javac" {
            search_roots.push(PathBuf::from("C:\\Program Files\\Java"));
        }
    }

    for root_path in search_roots {
        if !root_path.exists() {
            continue;
        }
        let subdirs: Vec<&str> = match tool {
            "javac" => vec!["bin"],
            "adb" => vec!["platform-tools"],
            _ => vec!["bin", ""],
        };
        for subdir in subdirs {
            let bin_path = if subdir.is_empty() {
                root_path.join(program)
            } else {
                root_path.join(subdir).join(program)
            };
            if bin_path.exists() {
                let bin_str = bin_path.to_string_lossy().to_string();
                if let Ok(res) = run_command(&bin_str, &args, None) {
                    if res.status_code == Some(0) {
                        return Ok(res);
                    }
                }
            }
        }
    }

    Err(format!("Could not find or execute tool: {}", tool))
}

pub fn detect_available_package_managers() -> Vec<String> {
    let mut available = Vec::new();
    for pm in ["npm", "yarn", "pnpm", "bun"] {
        if let Ok(res) = run_command(pm, &["--version"], None) {
            if res.status_code == Some(0) {
                available.push(pm.to_string());
            }
        }
    }
    available
}

// ---------------------------------------------------------------------------
// Plugin scanning
// ---------------------------------------------------------------------------

pub fn scan_ns_plugins(project_path: &str) -> Result<Vec<InstalledPlugin>, String> {
    let pkg_path = PathBuf::from(project_path).join("package.json");
    if !pkg_path.exists() {
        return Err("Project package.json not found".to_string());
    }
    let pkg: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&pkg_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;

    let mut all_packages: Vec<(String, String, String)> = Vec::new();
    if let Some(deps) = pkg.get("dependencies").and_then(|d| d.as_object()) {
        for (name, version) in deps {
            all_packages.push((
                name.clone(),
                version.as_str().unwrap_or("").to_string(),
                "Dependencies".to_string(),
            ));
        }
    }
    if let Some(dev_deps) = pkg.get("devDependencies").and_then(|d| d.as_object()) {
        for (name, version) in dev_deps {
            all_packages.push((
                name.clone(),
                version.as_str().unwrap_or("").to_string(),
                "Dev Dependencies".to_string(),
            ));
        }
    }

    let mut scanned = Vec::new();
    for (name, version, source) in all_packages {
        let pkg_dir = PathBuf::from(project_path).join("node_modules").join(&name);
        let pkg_json_path = pkg_dir.join("package.json");
        let mut is_plugin = false;

        if pkg_json_path.exists() {
            if let Ok(content) = fs::read_to_string(&pkg_json_path) {
                if let Ok(inner) = serde_json::from_str::<serde_json::Value>(&content) {
                    let (mut has_android, mut has_ios) = (false, false);
                    if let Ok(entries) = fs::read_dir(&pkg_dir) {
                        for entry in entries.flatten() {
                            if let Some(file_name) = entry.file_name().to_str() {
                                if file_name.ends_with(".android.d.ts")
                                    || file_name.ends_with(".android.d.js")
                                    || file_name.ends_with(".android.ts")
                                    || file_name.ends_with(".android.js")
                                {
                                    has_android = true;
                                }
                                if file_name.ends_with(".ios.d.ts")
                                    || file_name.ends_with(".ios.d.js")
                                    || file_name.ends_with(".ios.ts")
                                    || file_name.ends_with(".ios.js")
                                {
                                    has_ios = true;
                                }
                            }
                        }
                    }
                    let platforms = inner.get("nativescript").and_then(|ns| ns.get("platforms"));
                    let has_platforms = platforms.and_then(|p| p.get("ios")).is_some()
                        && platforms.and_then(|p| p.get("android")).is_some();
                    if (has_android || has_ios) && has_platforms {
                        is_plugin = true;
                    }
                }
            }
        }

        scanned.push(InstalledPlugin {
            name,
            version,
            r#type: if is_plugin { "plugin".to_string() } else { "common module".to_string() },
            source,
        });
    }

    let config_dir = PathBuf::from(project_path).join(".nsforge").join("configs");
    if !config_dir.exists() {
        let _ = fs::create_dir_all(&config_dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(&scanned) {
        let _ = fs::write(config_dir.join("plugins.json"), json);
    }

    Ok(scanned)
}

// ---------------------------------------------------------------------------
// Doctor / report
// ---------------------------------------------------------------------------

fn doctor_command_check(id: &str, label: &str, program: &str, args: &[&str], hint: &str) -> DoctorCheck {
    match run_command(program, args, None) {
        Ok(result) => {
            let combined = format!("{}{}", result.stdout, result.stderr).trim().to_string();
            let summary = if combined.is_empty() {
                "Detected".to_string()
            } else {
                combined.lines().next().unwrap_or("Detected").to_string()
            };
            DoctorCheck {
                id: id.to_string(),
                label: label.to_string(),
                status: if result.status_code == Some(0) { "ok" } else { "warning" }.to_string(),
                summary,
                details: Some(combined),
                hint: None,
            }
        }
        Err(err) => DoctorCheck {
            id: id.to_string(),
            label: label.to_string(),
            status: "error".to_string(),
            summary: "Not found".to_string(),
            details: Some(err),
            hint: Some(hint.to_string()),
        },
    }
}

pub fn doctor_checks() -> Vec<DoctorCheck> {
    setup_environment();
    let mut checks = Vec::new();

    checks.push(doctor_command_check(
        "node",
        "Node.js",
        "node",
        &["-v"],
        "Install Node.js and make sure it's available in PATH.",
    ));

    let ns_hint = "Install NativeScript CLI (npm i -g nativescript). If you use nvm, ensure npm's global bin is in PATH.";
    let ns_check = match resolve_cli() {
        Some(cli) => match run_resolved(&cli, &["--version"], None) {
            Ok(result) => {
                let combined = format!("{}{}", result.stdout, result.stderr).trim().to_string();
                let mut details = combined.clone();
                if !details.is_empty() {
                    details.push_str("\n\n");
                }
                details.push_str(&format!("Resolved command: {}", cli.display));
                DoctorCheck {
                    id: "nativescript".to_string(),
                    label: "NativeScript CLI".to_string(),
                    status: if result.status_code == Some(0) { "ok" } else { "warning" }.to_string(),
                    summary: format!("ns {}", combined.lines().next().unwrap_or("Detected").trim()),
                    details: Some(details),
                    hint: None,
                }
            }
            Err(err) => DoctorCheck {
                id: "nativescript".to_string(),
                label: "NativeScript CLI".to_string(),
                status: "error".to_string(),
                summary: "Not found".to_string(),
                details: Some(err),
                hint: Some(ns_hint.to_string()),
            },
        },
        None => DoctorCheck {
            id: "nativescript".to_string(),
            label: "NativeScript CLI".to_string(),
            status: "error".to_string(),
            summary: "Not found".to_string(),
            details: None,
            hint: Some(ns_hint.to_string()),
        },
    };
    checks.push(ns_check);

    checks.push(doctor_command_check(
        "java",
        "Java (JDK)",
        "java",
        &["-version"],
        "Install a JDK (e.g. Temurin) and verify JAVA_HOME and PATH.",
    ));

    let android_path = std::env::var("ANDROID_HOME")
        .ok()
        .or_else(|| std::env::var("ANDROID_SDK_ROOT").ok());
    checks.push(match android_path {
        Some(value) => DoctorCheck {
            id: "androidSdk".to_string(),
            label: "Android SDK".to_string(),
            status: "ok".to_string(),
            summary: "Detected".to_string(),
            details: Some(value),
            hint: None,
        },
        None => DoctorCheck {
            id: "androidSdk".to_string(),
            label: "Android SDK".to_string(),
            status: "warning".to_string(),
            summary: "Not detected".to_string(),
            details: None,
            hint: Some("Set ANDROID_HOME or ANDROID_SDK_ROOT to your SDK location.".to_string()),
        },
    });

    #[cfg(target_os = "macos")]
    {
        checks.push(doctor_command_check(
            "xcode",
            "Xcode",
            "xcodebuild",
            &["-version"],
            "Install Xcode and run xcode-select --install.",
        ));
        checks.push(doctor_command_check(
            "cocoapods",
            "CocoaPods",
            "pod",
            &["--version"],
            "Install CocoaPods (gem install cocoapods).",
        ));
    }
    #[cfg(not(target_os = "macos"))]
    {
        checks.push(DoctorCheck {
            id: "xcode".to_string(),
            label: "Xcode".to_string(),
            status: "skipped".to_string(),
            summary: "macOS only".to_string(),
            details: None,
            hint: None,
        });
        checks.push(DoctorCheck {
            id: "cocoapods".to_string(),
            label: "CocoaPods".to_string(),
            status: "skipped".to_string(),
            summary: "macOS only".to_string(),
            details: None,
            hint: None,
        });
    }

    checks
}

pub fn get_ns_report() -> Result<NsReport, String> {
    let cli = resolve_cli().ok_or("NativeScript CLI not found")?;
    let collect = |args: &[&str]| -> String {
        run_resolved(&cli, args, None)
            .map(|r| r.stdout + &r.stderr)
            .unwrap_or_else(|e| e)
    };
    Ok(NsReport {
        info: collect(&["info"]),
        doctor: collect(&["doctor"]),
        package_manager: collect(&["package-manager"]),
    })
}

// ---------------------------------------------------------------------------
// ADB devices
// ---------------------------------------------------------------------------

pub fn get_adb_devices() -> Result<Vec<AdbDevice>, String> {
    let adb_path = verify_tool("adb")
        .ok()
        .and_then(|res| res.resolved_path)
        .unwrap_or_else(|| if cfg!(target_os = "windows") { "adb.exe".to_string() } else { "adb".to_string() });

    let _ = run_command(&adb_path, &["kill-server"], None);
    let _ = run_command(&adb_path, &["start-server"], None);

    let output = run_command(&adb_path, &["devices", "-l"], None)?;
    let mut devices = Vec::new();
    let mut start_parsing = false;

    for line in output.stdout.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("List of devices attached") {
            start_parsing = true;
            continue;
        }
        if !start_parsing {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 {
            let id = parts[0].to_string();
            let status = parts[1].to_string();
            let mut model = id.clone();
            for part in parts.iter().skip(2) {
                if let Some(stripped) = part.strip_prefix("model:") {
                    model = stripped.replace('_', " ");
                }
            }
            devices.push(AdbDevice { id, model, status, platform: "android".to_string() });
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(xc) = run_command("xcrun", &["simctl", "list", "devices", "booted"], None) {
            for line in xc.stdout.lines() {
                if line.contains('(') && line.contains(')') && line.contains("Booted") {
                    let parts: Vec<&str> = line.split('(').collect();
                    if parts.len() >= 2 {
                        let model = parts[0].trim().to_string();
                        let id_part = parts[1].split(')').next().unwrap_or("").trim();
                        devices.push(AdbDevice {
                            id: id_part.to_string(),
                            model,
                            status: "device".to_string(),
                            platform: "ios".to_string(),
                        });
                    }
                }
            }
        }
    }

    Ok(devices)
}

// ---------------------------------------------------------------------------
// NativeScript argument builders
// ---------------------------------------------------------------------------

/// Which action the "Actions" page is running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NsAction {
    RunAndroid,
    RunIos,
    DebugAndroid,
    DebugIos,
    Clean,
    Install,
    Doctor,
    Info,
    Update,
    Migrate,
    PackageManager,
    PlatformAddAndroid,
    PlatformAddIos,
    PluginAdd,
    PluginRemove,
    ResourcesUpdate,
    ResourcesGenerateSplashes,
    ResourcesGenerateIcons,
    Fonts,
    Build,
}

impl NsAction {
    pub fn from_id(id: &str) -> Option<NsAction> {
        Some(match id {
            "run-android" => NsAction::RunAndroid,
            "run-ios" => NsAction::RunIos,
            "debug-android" => NsAction::DebugAndroid,
            "debug-ios" => NsAction::DebugIos,
            "clean" => NsAction::Clean,
            "install" => NsAction::Install,
            "doctor" => NsAction::Doctor,
            "info" => NsAction::Info,
            "update" => NsAction::Update,
            "migrate" => NsAction::Migrate,
            "package-manager" => NsAction::PackageManager,
            "platform-add-android" => NsAction::PlatformAddAndroid,
            "platform-add-ios" => NsAction::PlatformAddIos,
            "plugin-add" => NsAction::PluginAdd,
            "plugin-remove" => NsAction::PluginRemove,
            "resources-update" => NsAction::ResourcesUpdate,
            "resources-generate-splashes" => NsAction::ResourcesGenerateSplashes,
            "resources-generate-icons" => NsAction::ResourcesGenerateIcons,
            "fonts" => NsAction::Fonts,
            "build" => NsAction::Build,
            _ => return None,
        })
    }
}

fn push_env_flags(args: &mut Vec<String>, config: &BuildConfig) {
    if config.uglify.unwrap_or(false) {
        args.push("--env.uglify".to_string());
    }
    if config.aot.unwrap_or(false) {
        args.push("--env.aot".to_string());
    }
    if config.snapshot.unwrap_or(false) {
        args.push("--env.snapshot".to_string());
    }
    if config.compile_snapshot.unwrap_or(false) {
        args.push("--env.compileSnapshot".to_string());
    }
    if config.report.unwrap_or(false) {
        args.push("--env.report".to_string());
    }
    if config.source_map.unwrap_or(false) {
        args.push("--env.sourceMap".to_string());
    }
    if config.hidden_source_map.unwrap_or(false) {
        args.push("--env.hiddenSourceMap".to_string());
    }
    if config.v8cache.unwrap_or(false) {
        args.push("--env.v8cache".to_string());
    }
    if config.force.unwrap_or(false) {
        args.push("--force".to_string());
    }
    if let Some(options) = &config.additional_options {
        if !options.is_empty() {
            for opt in options.split_whitespace() {
                args.push(opt.to_string());
            }
        }
    }
}

/// Builds the `ns` argument list for the legacy action dispatcher.
pub fn build_ns_args(
    action: NsAction,
    device_id: Option<&str>,
    build_config: Option<&BuildConfig>,
    source_path: Option<&str>,
    background_color: Option<&str>,
) -> Result<Vec<String>, String> {
    let mut args: Vec<String> = match action {
        NsAction::RunAndroid | NsAction::RunIos | NsAction::DebugAndroid | NsAction::DebugIos => {
            let cmd = if matches!(action, NsAction::RunAndroid | NsAction::RunIos) {
                "run"
            } else {
                "debug"
            };
            let platform = if matches!(action, NsAction::RunAndroid | NsAction::DebugAndroid) {
                "android"
            } else {
                "ios"
            };
            let mut r_args = vec![cmd.to_string(), platform.to_string()];
            if let Some(config) = build_config {
                push_env_flags(&mut r_args, config);
            }
            r_args
        }
        NsAction::Clean => vec!["clean".to_string()],
        NsAction::Install => vec!["install".to_string()],
        NsAction::Doctor => vec!["doctor".to_string()],
        NsAction::Info => vec!["info".to_string()],
        NsAction::Update => vec!["update".to_string()],
        NsAction::Migrate => vec!["migrate".to_string()],
        NsAction::PackageManager => vec!["package-manager".to_string()],
        NsAction::PlatformAddAndroid => vec!["platform".into(), "add".into(), "android".into()],
        NsAction::PlatformAddIos => vec!["platform".into(), "add".into(), "ios".into()],
        NsAction::PluginAdd => {
            let mut p_args = vec!["plugin".into(), "add".into()];
            if let Some(name) = source_path {
                if !name.is_empty() {
                    p_args.push(name.to_string());
                }
            }
            p_args
        }
        NsAction::PluginRemove => {
            let mut p_args = vec!["plugin".into(), "remove".into()];
            if let Some(name) = source_path {
                if !name.is_empty() {
                    p_args.push(name.to_string());
                }
            }
            p_args
        }
        NsAction::ResourcesUpdate => vec!["resources".into(), "update".into()],
        NsAction::ResourcesGenerateSplashes => {
            let mut r = vec!["resources".into(), "generate".into(), "splashes".into()];
            if let Some(path) = source_path {
                if !path.is_empty() {
                    r.push(path.to_string());
                }
            }
            if let Some(color) = background_color {
                if !color.is_empty() {
                    r.push("--background".to_string());
                    r.push(color.to_string());
                }
            }
            r
        }
        NsAction::ResourcesGenerateIcons => {
            let mut r = vec!["resources".into(), "generate".into(), "icons".into()];
            if let Some(path) = source_path {
                if !path.is_empty() {
                    r.push(path.to_string());
                }
            }
            r
        }
        NsAction::Fonts => vec!["fonts".to_string()],
        NsAction::Build => build_args(build_config)?,
    };

    if let Some(id) = device_id {
        if !id.is_empty() {
            args.push("--device".to_string());
            args.push(id.to_string());
        }
    }

    Ok(args)
}

/// Builds the `ns build` argument list, validating Android release keystore options.
pub fn build_args(config: Option<&BuildConfig>) -> Result<Vec<String>, String> {
    let Some(config) = config else {
        return Ok(vec!["build".to_string()]);
    };

    let mut args = vec!["build".to_string(), config.platform.clone()];
    if config.mode == "release" {
        args.push("--release".to_string());
    }

    if config.platform == "android" {
        if config.format == "aab" {
            args.push("--aab".to_string());
        }

        if config.mode == "release" {
            let missing = config.key_store_path.as_ref().map_or(true, |s| s.is_empty())
                || config.key_store_password.as_ref().map_or(true, |s| s.is_empty())
                || config.key_store_alias.as_ref().map_or(true, |s| s.is_empty())
                || config.key_store_alias_password.as_ref().map_or(true, |s| s.is_empty());
            if missing {
                return Err(
                    "When producing a release build for Android, you must specify all key-store options (path, password, alias, and alias password)."
                        .to_string(),
                );
            }
        }

        push_env_flags(&mut args, config);

        if let Some(sdk) = &config.compile_sdk {
            if !sdk.is_empty() {
                args.push("--compileSdk".to_string());
                args.push(sdk.clone());
            }
        }
        if let Some(copy_to) = &config.copy_to {
            if !copy_to.is_empty() {
                args.push("--copy-to".to_string());
                args.push(copy_to.clone());
            }
        }

        if config.mode == "release" {
            if let Some(path) = &config.key_store_path {
                if !path.is_empty() {
                    args.push("--key-store-path".to_string());
                    args.push(path.clone());
                }
            }
            if let Some(pwd) = &config.key_store_password {
                if !pwd.is_empty() {
                    args.push("--key-store-password".to_string());
                    args.push(pwd.clone());
                }
            }
            if let Some(alias) = &config.key_store_alias {
                if !alias.is_empty() {
                    args.push("--key-store-alias".to_string());
                    args.push(alias.clone());
                }
            }
            if let Some(alias_pwd) = &config.key_store_alias_password {
                if !alias_pwd.is_empty() {
                    args.push("--key-store-alias-password".to_string());
                    args.push(alias_pwd.clone());
                }
            }
        }
    } else {
        // Additional options apply to iOS too (except the Android-only flags).
        if let Some(options) = &config.additional_options {
            if !options.is_empty() {
                for opt in options.split_whitespace() {
                    args.push(opt.to_string());
                }
            }
        }
    }

    if config.platform == "ios" && config.build_type == "simulator" {
        args.push("--emulator".to_string());
    }

    Ok(args)
}

/// Builds the `ns run/debug` argument list from the Run wizard config.
pub fn build_run_args(config: &RunConfig, device_id: Option<&str>) -> Vec<String> {
    let mut args = vec![config.action.clone(), config.platform.clone()];

    let flag = |cond: bool, name: &str, args: &mut Vec<String>| {
        if cond {
            args.push(name.to_string());
        }
    };

    flag(config.mode.as_deref() == Some("release"), "--release", &mut args);
    flag(config.format.as_deref() == Some("aab"), "--aab", &mut args);
    flag(config.emulator.unwrap_or(false), "--emulator", &mut args);
    flag(config.debug_brk.unwrap_or(false), "--debug-brk", &mut args);
    flag(config.no_watch.unwrap_or(false), "--no-watch", &mut args);
    flag(config.no_hmr.unwrap_or(false), "--no-hmr", &mut args);
    flag(config.clean.unwrap_or(false), "--clean", &mut args);
    flag(config.force.unwrap_or(false), "--force", &mut args);
    flag(config.uglify.unwrap_or(false), "--env.uglify", &mut args);
    flag(config.aot.unwrap_or(false), "--env.aot", &mut args);
    flag(config.snapshot.unwrap_or(false), "--env.snapshot", &mut args);
    flag(config.v8cache.unwrap_or(false), "--env.v8cache", &mut args);
    flag(config.compile_snapshot.unwrap_or(false), "--env.compileSnapshot", &mut args);
    flag(config.report.unwrap_or(false), "--env.report", &mut args);
    flag(config.source_map.unwrap_or(false), "--env.sourceMap", &mut args);
    flag(config.hidden_source_map.unwrap_or(false), "--env.hiddenSourceMap", &mut args);

    if let Some(timeout) = config.timeout {
        args.push("--timeout".to_string());
        args.push(timeout.to_string());
    }

    if let Some(options) = &config.additional_options {
        if !options.is_empty() {
            for opt in options.split_whitespace() {
                args.push(opt.to_string());
            }
        }
    }

    if let Some(id) = device_id {
        if !id.is_empty() {
            args.push("--device".to_string());
            args.push(id.to_string());
        }
    }

    args
}

/// Builds the `ns create` argument list.
pub fn build_create_args(
    project_name: &str,
    flavor: &str,
    template: &str,
    platform: &str,
) -> Vec<String> {
    let mut args = vec!["create".to_string(), project_name.to_string()];
    let is_vision = platform == "vision";

    if !template.is_empty() && template != "none" {
        args.push("--template".to_string());
        args.push(template.to_string());
        return args;
    }

    if is_vision {
        match flavor {
            "angular" | "ng" => args.push("--vision-ng".to_string()),
            "vue" | "vue-ts" => args.push("--vision-vue".to_string()),
            "react" => args.push("--vision-react".to_string()),
            "solid" => args.push("--vision-solid".to_string()),
            "svelte" => args.push("--vision-svelte".to_string()),
            "js" | "ts" => args.push("--vision".to_string()),
            _ => {}
        }
    } else {
        match flavor {
            "angular" | "ng" => args.push("--ng".to_string()),
            "vue" | "vue-ts" => args.push("--vue".to_string()),
            "react" => args.push("--react".to_string()),
            "solid" => args.push("--solid".to_string()),
            "svelte" => args.push("--svelte".to_string()),
            "ts" => args.push("--ts".to_string()),
            _ => {}
        }
    }
    args
}

/// Reads the app id (`nativescript.id` or `name`) from a project's package.json,
/// used to force-stop the app on a device.
pub fn read_package_name(project_path: &str) -> Option<String> {
    let pkg_path = PathBuf::from(project_path).join("package.json");
    let content = fs::read_to_string(pkg_path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&content).ok()?;
    value
        .get("nativescript")
        .and_then(|ns| ns.get("id"))
        .and_then(|id| id.as_str())
        .or_else(|| value.get("name").and_then(|n| n.as_str()))
        .map(|s| s.to_string())
}
