//! Bundler management — port of the Bundler tab of `ProjectConfigPage.tsx`.
//!
//! Detects whether a project currently uses Webpack or Vite, snapshots the
//! relevant files into `.nsforge/backups/bundler/...`, and switches between the
//! two bundlers (including the `npx nativescript-vite init` helper flow).

use std::path::Path;

use super::bundler_templates::{vite_template, webpack_template, ProjectFlavor};
use super::process::run_command_vec;
use super::types::{BundlerBackup, BundlerStatus};
use super::util::{self, folder_name};
use super::fs;

fn join(project: &str, rel: &str) -> String {
    Path::new(project).join(rel).to_string_lossy().to_string()
}

/// Root backup folder: `{project}/.nsforge/backups/bundler`.
fn backup_root(project: &str) -> String {
    join(project, ".nsforge/backups/bundler")
}

/// ISO-like folder name, mirroring `new Date().toISOString().replace(/[:.]/g, "-")`.
fn timestamp_slug() -> String {
    use chrono::Utc;
    Utc::now().format("%Y-%m-%dT%H-%M-%S-%3fZ").to_string()
}

/// Bundler config file names in the project root (`webpack.config.*`, `vite.config.*`).
fn config_files(project: &str) -> Vec<String> {
    fs::read_dir(project)
        .unwrap_or_default()
        .into_iter()
        .filter(|f| f.starts_with("webpack.config.") || f.starts_with("vite.config."))
        .collect()
}

fn read_pkg(project: &str) -> serde_json::Value {
    fs::read_text_file(&join(project, "package.json"))
        .ok()
        .and_then(|c| serde_json::from_str(&c).ok())
        .unwrap_or(serde_json::Value::Null)
}

fn has_dep(pkg: &serde_json::Value, key: &str) -> bool {
    super::project::get_dep_version(pkg, key).is_some()
}

/// Detect the bundler in use plus the supporting files/packages present.
pub fn detect_bundler_status(project: &str) -> BundlerStatus {
    let current = super::project::read_ns_config(project)
        .ok()
        .and_then(|c| parse_bundler_value(&c))
        .unwrap_or_else(|| "none".to_string());

    let pkg = read_pkg(project);
    let files = fs::read_dir(project).unwrap_or_default();
    let find = |needle: &str, fallbacks: &[&str]| -> Option<String> {
        files
            .iter()
            .find(|f| f.to_lowercase().trim().contains(needle))
            .cloned()
            .or_else(|| {
                fallbacks
                    .iter()
                    .find(|f| fs::path_exists(&join(project, f)))
                    .map(|f| (*f).to_string())
            })
    };

    BundlerStatus {
        current,
        webpack_config_name: find("webpack.config", &["webpack.config.js", "webpack.config.ts"]),
        vite_config_name: find("vite.config", &["vite.config.js", "vite.config.ts"]),
        webpack_pkg: has_dep(&pkg, "@nativescript/webpack"),
        vite_pkg: has_dep(&pkg, "@nativescript/vite"),
    }
}

/// Reads `bundler: '...'` out of the config source (no JS engine required).
fn parse_bundler_value(content: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("bundler:") {
            let value = rest
                .trim()
                .trim_end_matches(',')
                .trim()
                .trim_matches(|c| c == '\'' || c == '"' || c == ';' || c == ' ');
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

/// Lists backup folders, newest first.
pub fn list_backups(project: &str) -> Vec<BundlerBackup> {
    let mut out = Vec::new();
    for kind in ["webpack", "vite"] {
        let dir = Path::new(&backup_root(project)).join(kind);
        if !dir.exists() {
            continue;
        }
        let mut folders = fs::read_dir(&dir.to_string_lossy()).unwrap_or_default();
        folders.sort();
        for timestamp in folders {
            let files = fs::read_dir(&dir.join(&timestamp).to_string_lossy()).unwrap_or_default();
            out.push(BundlerBackup {
                kind: kind.to_string(),
                timestamp,
                files,
            });
        }
    }
    out.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    out
}

/// Snapshots `package.json`, `nativescript.config.ts` and the bundler config
/// files into a fresh timestamped folder. Returns the timestamp used.
pub fn perform_backup(project: &str, kind: &str) -> Result<String, String> {
    let timestamp = timestamp_slug();
    let base = Path::new(&backup_root(project)).join(kind).join(&timestamp);
    fs::create_dir(&base.to_string_lossy())?;

    let mut files = vec![
        "package.json".to_string(),
        "nativescript.config.ts".to_string(),
    ];
    files.extend(config_files(project));

    for file in files {
        let src = Path::new(project).join(&file);
        if src.exists() {
            fs::copy_file(&src.to_string_lossy(), &base.join(&file).to_string_lossy())?;
        }
    }
    Ok(timestamp)
}

/// Maps the detected framework/version to a [`ProjectFlavor`] for templates.
fn flavor_for(project: &str, pkg: &serde_json::Value) -> ProjectFlavor {
    let framework = super::project::analyze_project_path(project)
        .framework
        .unwrap_or_else(|| "core".to_string())
        .to_lowercase();
    if framework.contains("angular") {
        ProjectFlavor::Angular
    } else if framework.contains("vue") {
        let v = super::project::get_dep_version(pkg, "nativescript-vue").unwrap_or_default();
        if v.contains('3') || v.contains("next") || v.contains("beta") {
            ProjectFlavor::Vue
        } else {
            ProjectFlavor::Vue2
        }
    } else if framework.contains("react") {
        ProjectFlavor::React
    } else if framework.contains("svelte") {
        ProjectFlavor::Svelte
    } else if framework.contains("solid") {
        ProjectFlavor::Solid
    } else {
        ProjectFlavor::Core
    }
}

fn run_logged(program: &str, args: &[&str], project: &str, logs: &mut Vec<String>) {
    logs.push(format!("\n$ {} {}\n", program, args.join(" ")));
    let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    match run_command_vec(program, owned, Some(project)) {
        Ok(res) => {
            if !res.stdout.is_empty() {
                logs.push(util::strip_ansi(&res.stdout));
            }
            if !res.stderr.is_empty() {
                logs.push(util::strip_ansi(&res.stderr));
            }
        }
        Err(err) => logs.push(format!("Error: {}\n", err)),
    }
}

fn default_config(project: &str) -> String {
    format!(
        "import {{ NativeScriptConfig }} from '@nativescript/core';\n\nexport default {{\n  id: '{}',\n}} as NativeScriptConfig;\n",
        folder_name(project)
    )
}

/// Replaces (or removes, when `value` is `None`) a top-level field in the
/// config object literal without parsing the whole file.
fn set_config_field(content: &str, key: &str, value: Option<&str>) -> String {
    let prefix = format!("{}:", key);
    let mut lines: Vec<String> = content
        .lines()
        .filter(|l| !l.trim_start().starts_with(&prefix))
        .map(|s| s.to_string())
        .collect();

    if let Some(value) = value {
        let idx = lines
            .iter()
            .position(|l| l.contains('{'))
            .map(|i| i + 1)
            .unwrap_or(lines.len());
        lines.insert(idx, format!("  {}: '{}',", key, value));
    }

    let mut out = lines.join("\n");
    if content.ends_with('\n') && !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Rewrites `nativescript.config.ts` so `bundler` (and optionally
/// `bundlerConfigPath`) point at the requested tool.
fn write_bundler_config(
    project: &str,
    bundler: &str,
    bundler_config_path: Option<&str>,
) -> Result<(), String> {
    let path = join(project, "nativescript.config.ts");
    let base = fs::read_text_file(&path).unwrap_or_else(|_| default_config(project));
    let with_bundler = set_config_field(&base, "bundler", Some(bundler));
    let final_text = set_config_field(&with_bundler, "bundlerConfigPath", bundler_config_path);
    fs::write_text_file(&path, &final_text)
}

/// Drops the Vite dependency and pins `@nativescript/webpack: latest`.
fn update_package_json_for_webpack(project: &str) -> Result<(), String> {
    let path = join(project, "package.json");
    let content = fs::read_text_file(&path)?;
    let mut pkg: serde_json::Value =
        serde_json::from_str(&content).map_err(|e| format!("Invalid package.json: {}", e))?;

    if !pkg.get("devDependencies").map(|v| v.is_object()).unwrap_or(false) {
        pkg["devDependencies"] = serde_json::json!({});
    }
    if let Some(deps) = pkg.get_mut("dependencies").and_then(|v| v.as_object_mut()) {
        deps.remove("@nativescript/vite");
    }
    if let Some(dev) = pkg.get_mut("devDependencies").and_then(|v| v.as_object_mut()) {
        dev.remove("@nativescript/vite");
        dev.insert("@nativescript/webpack".to_string(), serde_json::json!("latest"));
    }
    let text = serde_json::to_string_pretty(&pkg).map_err(|e| e.to_string())?;
    fs::write_text_file(&path, &text)
}

/// Switches the project between the Webpack and Vite bundlers. Returns the
/// collected log lines and the final result.
pub fn switch_bundler(project: &str, target: &str) -> (Vec<String>, Result<(), String>) {
    let mut logs = vec![format!("Switching bundler to {}…", target)];

    let result = (|| -> Result<(), String> {
        let status = detect_bundler_status(project);
        let current = if status.current == "none" {
            status.effective().to_string()
        } else {
            status.current.clone()
        };
        perform_backup(project, &current)?;
        logs.push(format!("Backed up current state ({})", current));

        let pkg = read_pkg(project);
        let flavor = flavor_for(project, &pkg);

        if target == "vite" {
            run_logged("npm", &["uninstall", "@nativescript/webpack"], project, &mut logs);
            fs::remove_file(&join(project, "webpack.config.js"))?;
            fs::remove_file(&join(project, "webpack.config.ts"))?;
            write_bundler_config(project, "vite", Some("vite.config.ts"))?;
            run_logged(
                "npm",
                &["install", "@nativescript/vite", "--save-dev"],
                project,
                &mut logs,
            );
            run_logged("npx", &["nativescript-vite", "init"], project, &mut logs);

            if flavor == ProjectFlavor::Angular {
                let ts_app = join(project, "tsconfig.app.json");
                if !fs::path_exists(&ts_app) {
                    let content = "{\n  \"extends\": \"./tsconfig.json\",\n  \"compilerOptions\": {\n    \"outDir\": \"./dist/out-tsc\",\n    \"types\": [\"node\"]\n  },\n  \"files\": [\"src/main.ts\", \"src/polyfills.ts\"],\n  \"include\": [\"src/**/*.d.ts\"]\n}";
                    fs::write_text_file(&ts_app, content)?;
                }
            }
            fs::write_text_file(&join(project, "vite.config.ts"), &vite_template(flavor))?;
        } else {
            update_package_json_for_webpack(project)?;
            fs::remove_file(&join(project, "vite.config.ts"))?;
            fs::remove_file(&join(project, "vite.config.js"))?;
            write_bundler_config(project, "webpack", None)?;

            let has_webpack = fs::read_dir(project)
                .unwrap_or_default()
                .iter()
                .any(|f| f.to_lowercase().starts_with("webpack.config"));
            if !has_webpack {
                fs::write_text_file(
                    &join(project, "webpack.config.js"),
                    &webpack_template(flavor),
                )?;
            }
            run_logged("npm", &["install"], project, &mut logs);
        }
        Ok(())
    })();

    match &result {
        Ok(_) => logs.push(format!("\nSuccessfully switched to {}.\n", target)),
        Err(err) => logs.push(format!("\nFailed to switch bundler: {}\n", err)),
    }
    (logs, result)
}

/// Copies every file from a backup folder back into the project.
pub fn restore_backup(project: &str, kind: &str, timestamp: &str) -> Result<Vec<String>, String> {
    let dir = Path::new(&backup_root(project)).join(kind).join(timestamp);
    if !dir.exists() {
        return Err("Backup files not found".to_string());
    }
    let files = fs::read_dir(&dir.to_string_lossy())?;
    for file in &files {
        fs::copy_file(
            &dir.join(file).to_string_lossy(),
            &Path::new(project).join(file).to_string_lossy(),
        )?;
    }
    Ok(files)
}

/// Removes one backup folder, or the whole history when `kind`/`timestamp` are
/// `None`.
pub fn delete_backup(
    project: &str,
    kind: Option<&str>,
    timestamp: Option<&str>,
) -> Result<(), String> {
    let path = match (kind, timestamp) {
        (Some(kind), Some(ts)) => Path::new(&backup_root(project))
            .join(kind)
            .join(ts)
            .to_string_lossy()
            .to_string(),
        _ => backup_root(project),
    };
    fs::remove_dir(&path)
}
