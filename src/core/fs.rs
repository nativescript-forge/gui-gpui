//! Filesystem helpers — port of `src-tauri/src/commands/fs.rs`.

use std::path::Path;

#[allow(unused_imports)]
use image::GenericImageView;

pub fn path_exists(path: &str) -> bool {
    Path::new(path).exists()
}

pub fn read_text_file(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| e.to_string())
}

pub fn write_text_file(path: &str, content: &str) -> Result<(), String> {
    std::fs::write(path, content).map_err(|e| e.to_string())
}

pub fn create_dir(path: &str) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|e| e.to_string())
}

pub fn copy_file(src: &str, dest: &str) -> Result<(), String> {
    std::fs::copy(src, dest).map(|_| ()).map_err(|e| e.to_string())
}

pub fn remove_file(path: &str) -> Result<(), String> {
    if Path::new(path).exists() {
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn remove_dir(path: &str) -> Result<(), String> {
    if Path::new(path).exists() {
        std::fs::remove_dir_all(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Lists the file *names* of a directory.
pub fn read_dir(path: &str) -> Result<Vec<String>, String> {
    let entries = std::fs::read_dir(path).map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    for entry in entries.flatten() {
        if let Some(name) = entry.file_name().to_str() {
            files.push(name.to_string());
        }
    }
    Ok(files)
}

/// Opens the platform file manager with the given path selected.
pub fn reveal_in_explorer(path: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let normalized = path.replace('/', "\\");
        std::process::Command::new("explorer")
            .arg("/select,")
            .arg(&normalized)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Opens a URL/path with the OS default handler.
pub fn open_external(target: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        std::process::Command::new("cmd")
            .arg("/C")
            .arg("start")
            .arg("")
            .arg(target)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Locates the project's launcher icon — the highest-resolution Android
/// `ic_launcher` PNG available — and returns its absolute path so it can be
/// rendered with [`crate::ui::img`]. Returns `None` when the project has no
/// `App_Resources` icon.
pub fn get_project_icon(path: &str) -> Option<String> {
    let base = Path::new(path)
        .join("App_Resources")
        .join("Android")
        .join("src")
        .join("main")
        .join("res");
    let candidates = [
        "mipmap-xxxhdpi/ic_launcher.png",
        "mipmap-xxhdpi/ic_launcher.png",
        "mipmap-xhdpi/ic_launcher.png",
        "mipmap-hdpi/ic_launcher.png",
        "mipmap-mdpi/ic_launcher.png",
        "drawable-ldpi/ic_launcher_foreground.png",
    ];
    for candidate in candidates {
        let icon_path = base.join(candidate);
        if icon_path.exists() {
            return Some(icon_path.to_string_lossy().to_string());
        }
    }
    None
}

/// Builds an `.ico` from the framework PNG and points `desktop.ini` at it.
/// Windows-only; a no-op everywhere else.
pub fn set_project_folder_icon(project_path: &str) -> Result<(), String> {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = project_path;
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use std::path::PathBuf;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        let project_path_buf = PathBuf::from(project_path);
        if !project_path_buf.exists() {
            return Err("Project path does not exist".to_string());
        }

        let analysis = super::project::analyze_project_path(project_path);
        let framework = analysis.framework.unwrap_or_else(|| "Core".to_string());

        let icon_name = match framework.as_str() {
            "Angular" | "React" | "Solid" | "Svelte" | "Vue" | "Core (TS)" | "Core (JS)" => {
                super::brand::folder_icon_name(&framework)
            }
            _ => {
                let lower = framework.to_lowercase();
                if lower.contains("typescript") {
                    "nsf-typescript.png"
                } else {
                    "nsf-javascript.png"
                }
            }
        };

        let mut search_paths: Vec<PathBuf> = Vec::new();
        if let Ok(cwd) = std::env::current_dir() {
            search_paths.push(
                cwd.join("assets").join("images").join("folders").join(icon_name),
            );
            search_paths.push(
                cwd.join("public")
                    .join("assets")
                    .join("images")
                    .join("folders")
                    .join(icon_name),
            );
            search_paths.push(
                cwd.join("..")
                    .join("assets")
                    .join("images")
                    .join("folders")
                    .join(icon_name),
            );
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                search_paths.push(
                    parent.join("assets").join("images").join("folders").join(icon_name),
                );
                search_paths.push(parent.join(icon_name));
            }
        }

        let resource_path = search_paths
            .into_iter()
            .find(|p| p.exists())
            .ok_or_else(|| format!("Source icon not found: {}", icon_name))?;

        let nsforge_dir = project_path_buf.join(".nsforge");
        if !nsforge_dir.exists() {
            std::fs::create_dir_all(&nsforge_dir).map_err(|e| e.to_string())?;
        }

        let now = super::util::now_secs();
        let ico_filename = format!("folder_icon_{}.ico", now);
        let ico_path = nsforge_dir.join(&ico_filename);
        let desktop_ini_path = project_path_buf.join("desktop.ini");

        let img = image::open(&resource_path)
            .map_err(|e| format!("Failed to open source icon {:?}: {}", resource_path, e))?;
        let (width, height) = img.dimensions();
        let rgba = img.to_rgba8();

        let mut icon_dir = ico::IconDir::new(ico::ResourceType::Icon);
        let icon_image = ico::IconImage::from_rgba_data(width, height, rgba.into_raw());
        icon_dir.add_entry(
            ico::IconDirEntry::encode(&icon_image).map_err(|e: std::io::Error| e.to_string())?,
        );
        let ico_file = std::fs::File::create(&ico_path).map_err(|e: std::io::Error| e.to_string())?;
        icon_dir.write(ico_file).map_err(|e| e.to_string())?;

        if desktop_ini_path.exists() {
            let _ = std::process::Command::new("attrib")
                .args(["-s", "-h", "-r", &desktop_ini_path.to_string_lossy()])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }

        let desktop_ini_content = format!(
            "[.ShellClassInfo]\r\nIconResource=.nsforge\\{},0\r\n[ViewState]\r\nMode=\r\nVid=\r\nFolderType=Generic\r\n;Refresh={}\r\n",
            ico_filename, now
        );
        let mut utf16_bytes: Vec<u8> = vec![0xFF, 0xFE];
        for c in desktop_ini_content.encode_utf16() {
            utf16_bytes.extend_from_slice(&c.to_le_bytes());
        }
        std::fs::write(&desktop_ini_path, utf16_bytes).map_err(|e| e.to_string())?;

        let _ = std::process::Command::new("attrib")
            .args(["+s", "+h", &ico_path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = std::process::Command::new("attrib")
            .args(["+s", "+h", &desktop_ini_path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let _ = std::process::Command::new("attrib")
            .args(["+r", "."])
            .current_dir(project_path)
            .creation_flags(CREATE_NO_WINDOW)
            .status();

        if let Ok(entries) = std::fs::read_dir(&nsforge_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name_str = name.to_string_lossy().to_string();
                if name_str.starts_with("folder_icon_")
                    && name_str.ends_with(".ico")
                    && name_str != ico_filename
                {
                    let path = entry.path();
                    let _ = std::process::Command::new("attrib")
                        .args(["-s", "-h", &path.to_string_lossy()])
                        .creation_flags(CREATE_NO_WINDOW)
                        .status();
                    let _ = std::fs::remove_file(path);
                }
            }
        }

        // Ask the shell to refresh its icon cache.
        let _ = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "$sig='[DllImport(\"shell32.dll\")]public static extern void SHChangeNotify(int wEventId,int uFlags,IntPtr dwItem1,IntPtr dwItem2);'; \
                 $t=Add-Type -MemberDefinition $sig -Name Shell32 -Namespace Win32 -PassThru; \
                 $t::SHChangeNotify(0x08000000,0,[IntPtr]::Zero,[IntPtr]::Zero)",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status();

        Ok(())
    }
}

/// Applies folder icons for several projects at once.
pub fn bulk_set_project_icons(paths: &[String]) -> Result<(), String> {
    for path in paths {
        let _ = set_project_folder_icon(path);
    }
    Ok(())
}
