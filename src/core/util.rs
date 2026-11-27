//! Small string/path helpers — ports of `src/shared/utils.ts`, `logging.ts` and
//! a couple of helpers that lived inline in the Tauri commands.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Milliseconds since the UNIX epoch.
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Seconds since the UNIX epoch.
pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Platform data directory: `%APPDATA%\nsforge` on Windows, `~/.nsforge` elsewhere.
pub fn data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("nsforge");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".nsforge");
    }
    PathBuf::from(".nsforge")
}

/// Location of the user's home directory.
pub fn home_dir() -> Option<PathBuf> {
    std::env::var("HOME")
        .ok()
        .or_else(|| std::env::var("USERPROFILE").ok())
        .map(PathBuf::from)
}

/// Strips ANSI escape codes from a string.
pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' || c == '\u{9b}' {
            // Skip the escape sequence: CSI ... final byte in @-~
            while let Some(&next) = chars.peek() {
                chars.next();
                if ('@'..='~').contains(&next) {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

const SENSITIVE_FLAGS: [&str; 4] = [
    "--key-store-password",
    "--key-password",
    "--certificate-password",
    "--provision",
];

/// Redacts secrets from a NativeScript command line before it is displayed.
pub fn redact_command(command: &str) -> String {
    let mut result = command.to_string();
    for flag in SENSITIVE_FLAGS {
        let mut search_from = 0usize;
        while let Some(rel) = result[search_from..].find(flag) {
            let start = search_from + rel;
            let after_flag = start + flag.len();
            // Skip whitespace and an optional '='.
            let bytes = result.as_bytes();
            let mut idx = after_flag;
            while idx < bytes.len() && (bytes[idx] == b' ' || bytes[idx] == b'=') {
                idx += 1;
            }
            // Consume the value token (quoted or bare).
            let mut end = idx;
            if idx < bytes.len() && (bytes[idx] == b'"' || bytes[idx] == b'\'') {
                let quote = bytes[idx];
                end = idx + 1;
                while end < bytes.len() && bytes[end] != quote {
                    end += 1;
                }
                if end < bytes.len() {
                    end += 1;
                }
            } else {
                while end < bytes.len() && !bytes[end].is_ascii_whitespace() {
                    end += 1;
                }
            }
            result.replace_range(idx..end, "********");
            search_from = idx + 8;
        }
    }
    result
}

/// Removes HTML tags and markdown artefacts from marketplace descriptions.
pub fn clean_description(text: &str) -> String {
    let mut without_tags = String::with_capacity(text.len());
    let mut depth = 0usize;
    for c in text.chars() {
        match c {
            '<' => depth += 1,
            '>' => {
                if depth > 0 {
                    depth -= 1;
                }
            }
            _ if depth == 0 => without_tags.push(c),
            _ => {}
        }
    }

    // Collapse markdown links `[label](url)` -> `label`.
    let bytes = without_tags.as_bytes();
    let mut out = String::with_capacity(without_tags.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'[' {
            if let Some(close) = without_tags[i..].find(']') {
                let label_end = i + close;
                if bytes.get(label_end + 1) == Some(&b'(') {
                    if let Some(paren) = without_tags[label_end..].find(')') {
                        out.push_str(&without_tags[i + 1..label_end]);
                        i = label_end + paren + 1;
                        continue;
                    }
                }
            }
        }
        out.push(bytes[i] as char);
        i += 1;
    }

    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Shortens a long absolute path for display, e.g. `C:\...\tauri\NS-Forge`.
pub fn shorten_path(path: &str, max_segments: usize) -> String {
    if path.is_empty() {
        return String::new();
    }
    let separator = if path.contains('\\') { '\\' } else { '/' };
    let segments: Vec<&str> = path.split(separator).filter(|s| !s.is_empty()).collect();
    if segments.len() <= max_segments + 1 {
        return path.to_string();
    }
    let drive = if path.starts_with(separator) {
        String::new()
    } else {
        segments[0].to_string()
    };
    let last: Vec<&str> = segments[segments.len() - max_segments..].to_vec();
    let prefix = if drive.is_empty() {
        separator.to_string()
    } else {
        format!("{}{}", drive, separator)
    };
    format!("{}...{}{}", prefix, separator, last.join(&separator.to_string()))
}

/// Finds an output artefact path (`.apk`, `.aab`, `.ipa`) inside build logs.
pub fn extract_output_path(text: &str) -> Option<String> {
    const EXTS: [&str; 3] = [".apk", ".aab", ".ipa"];
    for line in text.lines() {
        let cleaned = strip_ansi(line);
        for ext in EXTS {
            if let Some(pos) = cleaned.to_lowercase().rfind(ext) {
                let end = pos + ext.len();
                // Walk backwards to the start of the path token.
                let bytes = cleaned.as_bytes();
                let mut start = end;
                while start > 0 {
                    let c = bytes[start - 1] as char;
                    if c == ' ' || c == '"' || c == '\'' || c == '(' || c == '\t' {
                        break;
                    }
                    start -= 1;
                }
                let candidate = cleaned[start..end].trim().to_string();
                if candidate.len() > ext.len() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

/// Human readable duration (port of `formatDuration`).
pub fn format_duration(ms: u64) -> String {
    if ms < 1000 {
        format!("{}ms", ms)
    } else if ms < 60_000 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else {
        format!("{:.1}m", ms as f64 / 60_000.0)
    }
}

/// Formats a unix timestamp (seconds) as `YYYY-MM-DD HH:MM`.
pub fn format_timestamp(secs: i64) -> String {
    use chrono::{Local, TimeZone};
    match Local.timestamp_opt(secs, 0).single() {
        Some(dt) => dt.format("%Y-%m-%d %H:%M").to_string(),
        None => "—".to_string(),
    }
}

/// Formats a unix timestamp (seconds) as a relative "x ago" string.
pub fn relative_time(secs: i64) -> String {
    let now = now_secs() as i64;
    let diff = now - secs;
    if diff < 60 {
        "just now".to_string()
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86_400 {
        format!("{}h ago", diff / 3600)
    } else if diff < 2_592_000 {
        format!("{}d ago", diff / 86_400)
    } else {
        format!("{}mo ago", diff / 2_592_000)
    }
}

/// Returns the last path component (folder name) of a path.
pub fn folder_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
        .to_string()
}
