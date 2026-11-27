//! Android / iOS permission editing — port of `src-tauri/src/commands/permissions.rs`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct PermissionInfo {
    pub name: String,
    pub description: Option<String>,
}

/// The curated permission catalogue shipped with the app.
#[derive(Deserialize)]
struct MasterFile {
    android_permissions: Vec<PermissionInfo>,
    ios_permissions: Vec<PermissionInfo>,
}

const MASTER_JSON: &str = include_str!("../data/permissions_master.json");

/// Returns `(android, ios)` permission definitions from the bundled catalogue.
pub fn master_permissions() -> (Vec<PermissionInfo>, Vec<PermissionInfo>) {
    match serde_json::from_str::<MasterFile>(MASTER_JSON) {
        Ok(file) => (file.android_permissions, file.ios_permissions),
        Err(_) => (Vec::new(), Vec::new()),
    }
}

fn manifest_path(project_path: &str) -> PathBuf {
    Path::new(project_path)
        .join("App_Resources")
        .join("Android")
        .join("src")
        .join("main")
        .join("AndroidManifest.xml")
}

fn plist_path(project_path: &str) -> PathBuf {
    Path::new(project_path)
        .join("App_Resources")
        .join("iOS")
        .join("Info.plist")
}

pub fn get_android_permissions(project_path: &str) -> Result<Vec<String>, String> {
    let path = manifest_path(project_path);
    if !path.exists() {
        return Err("AndroidManifest.xml not found".to_string());
    }
    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let doc = roxmltree::Document::parse(&content).map_err(|e| e.to_string())?;

    let mut permissions = Vec::new();
    for node in doc.descendants() {
        if node.has_tag_name("uses-permission") {
            if let Some(name) = node.attribute(("http://schemas.android.com/apk/res/android", "name")) {
                permissions.push(name.to_string());
            } else if let Some(name) = node.attribute("android:name") {
                permissions.push(name.to_string());
            }
        }
    }
    Ok(permissions)
}

pub fn get_ios_permissions(project_path: &str) -> Result<BTreeMap<String, String>, String> {
    let path = plist_path(project_path);
    if !path.exists() {
        return Err("Info.plist not found".to_string());
    }
    let value = plist::Value::from_file(path).map_err(|e| e.to_string())?;
    let dict = value.as_dictionary().ok_or("Info.plist is not a dictionary")?;

    let mut permissions = BTreeMap::new();
    for (key, val) in dict {
        if key.ends_with("UsageDescription") {
            if let Some(desc) = val.as_string() {
                permissions.insert(key.clone(), desc.to_string());
            }
        }
    }
    Ok(permissions)
}

fn backup_timestamp() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H-%M-%S-%3fZ")
        .to_string()
}

pub fn save_android_permissions(project_path: &str, permissions: &[String]) -> Result<(), String> {
    let path = manifest_path(project_path);
    if !path.exists() {
        return Err("AndroidManifest.xml not found".to_string());
    }

    let backup_dir = Path::new(project_path)
        .join(".nsforge")
        .join("backups")
        .join("permissions")
        .join("android")
        .join(backup_timestamp());
    fs::create_dir_all(&backup_dir).map_err(|e| e.to_string())?;
    fs::copy(&path, backup_dir.join("AndroidManifest.xml")).map_err(|e| e.to_string())?;

    let content = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let mut lines: Vec<String> = content.lines().map(|s| s.to_string()).collect();
    lines.retain(|l| !l.contains("<uses-permission"));

    let insert_idx = lines
        .iter()
        .position(|l| l.contains("<application"))
        .unwrap_or_else(|| lines.len().saturating_sub(1));

    for perm in permissions.iter().rev() {
        lines.insert(
            insert_idx,
            format!("    <uses-permission android:name=\"{}\" />", perm),
        );
    }

    fs::write(path, lines.join("\n")).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn save_ios_permissions(
    project_path: &str,
    permissions: &BTreeMap<String, String>,
) -> Result<(), String> {
    let path = plist_path(project_path);
    if !path.exists() {
        return Err("Info.plist not found".to_string());
    }

    let backup_dir = Path::new(project_path)
        .join(".nsforge")
        .join("backups")
        .join("permissions")
        .join("ios")
        .join(backup_timestamp());
    fs::create_dir_all(&backup_dir).map_err(|e| e.to_string())?;
    fs::copy(&path, backup_dir.join("Info.plist")).map_err(|e| e.to_string())?;

    let mut value = plist::Value::from_file(&path).map_err(|e| e.to_string())?;
    let dict = value
        .as_dictionary_mut()
        .ok_or("Info.plist is not a dictionary")?;

    let keys_to_remove: Vec<String> = dict
        .keys()
        .filter(|k| k.ends_with("UsageDescription"))
        .cloned()
        .collect();
    for key in keys_to_remove {
        dict.remove(&key);
    }

    for (key, desc) in permissions {
        dict.insert(key.clone(), plist::Value::String(desc.clone()));
    }

    value.to_file_xml(path).map_err(|e| e.to_string())?;
    Ok(())
}
