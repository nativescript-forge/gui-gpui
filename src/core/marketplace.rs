//! Plugin catalogue fetching — ports the three data sources used by
//! `src/pages/app-mode/PluginsPage.tsx`.

use super::types::PluginCatalogEntry;
use super::util::clean_description;

const DATA_URL: &str = "https://dyazincahya.github.io/awesome-nativescript/assets/data.json";
const MARKET_API_URL: &str = "https://market.nativescript.org/api/plugins.json";
const NPM_SEARCH_URL: &str = "https://registry.npmjs.org/-/v1/search";
const NPM_LATEST_URL: &str = "https://registry.npmjs.org/nativescript/latest";

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(20))
        .build()
}

fn get_json(url: &str) -> Result<serde_json::Value, String> {
    let response = agent()
        .get(url)
        .set("User-Agent", "nsforge-gpui")
        .call()
        .map_err(|e| format!("Request failed for {}: {}", url, e))?;
    let mut reader = response.into_reader();
    serde_json::from_reader(&mut reader).map_err(|e| format!("Invalid JSON from {}: {}", url, e))
}

/// Guesses an npm package name from the various URLs used by the awesome list.
fn extract_package_name(item_name: &str, url: &str) -> String {
    let url = url.to_lowercase();
    let url = url.trim();
    let name: String = item_name
        .to_lowercase()
        .replace(char::is_whitespace, "-")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();

    if url.contains("plugins.nstudio.io") {
        if let Some(last) = url.split('/').filter(|s| !s.is_empty()).next_back() {
            return format!("@nstudio/{}", last);
        }
    }

    if url.contains("github.com") && url.contains("/packages/") {
        let owner = url
            .split("github.com/")
            .nth(1)
            .and_then(|rest| rest.split('/').next());
        let package = url.split("/packages/").nth(1).and_then(|rest| rest.split('/').next());
        if let (Some(owner), Some(package)) = (owner, package) {
            return format!("@{}/{}", owner, package);
        }
    }

    if url.contains("github.com") {
        let parts: Vec<&str> = url.split('/').filter(|s| !s.is_empty()).collect();
        if let Some(pos) = parts.iter().position(|p| *p == "github.com") {
            let owner = parts.get(pos + 1).copied();
            let repo = parts.get(pos + 2).copied();
            if let (Some(owner), Some(repo)) = (owner, repo) {
                return match owner {
                    "nstudio" => format!("@nstudio/{}", repo),
                    "nativescript-community" => format!("@nativescript-community/{}", repo),
                    "nativescript" => format!("@nativescript/{}", repo),
                    _ => repo.to_string(),
                };
            }
        }
    }

    if name.starts_with("nativescript-") {
        name
    } else {
        format!("nativescript-{}", name)
    }
}

/// Curated list from `awesome-nativescript` (only the `Plugins` top-level items).
pub fn fetch_awesome() -> Result<Vec<PluginCatalogEntry>, String> {
    let data = get_json(DATA_URL)?;
    let items = data
        .get("items")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut out: Vec<PluginCatalogEntry> = items
        .iter()
        .filter(|item| item.get("top").and_then(|t| t.as_str()) == Some("Plugins"))
        .map(|item| {
            let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let url = item.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let sub = item.get("sub").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let domain = url
                .split("//")
                .nth(1)
                .and_then(|s| s.split('/').next())
                .unwrap_or("")
                .to_string();
            PluginCatalogEntry {
                package_name: extract_package_name(&name, &url),
                name,
                description: clean_description(
                    item.get("description").and_then(|v| v.as_str()).unwrap_or(""),
                ),
                url,
                top: "Plugins".to_string(),
                category: sub.replace(" Plugins", ""),
                sub,
                domain,
                added_at: item.get("addedAt").and_then(|v| v.as_str()).map(|s| s.to_string()),
                author_name: item
                    .get("meta")
                    .and_then(|m| m.get("authorName"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                author_url: item
                    .get("meta")
                    .and_then(|m| m.get("authorUrl"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                source: "awesome".to_string(),
            }
        })
        .collect();

    // Newest first.
    out.sort_by(|a, b| b.added_at.cmp(&a.added_at));
    Ok(out)
}

/// Uncurated list from `market.nativescript.org`.
pub fn fetch_market() -> Result<Vec<PluginCatalogEntry>, String> {
    let data = get_json(MARKET_API_URL)?;
    let items = data.as_array().cloned().unwrap_or_default();

    Ok(items
        .iter()
        .map(|item| {
            let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let npm = item
                .get("links")
                .and_then(|l| l.get("npm"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("https://www.npmjs.com/package/{}", name));
            PluginCatalogEntry {
                package_name: name.clone(),
                name,
                description: clean_description(
                    item.get("description").and_then(|v| v.as_str()).unwrap_or("No description provided"),
                ),
                url: npm.clone(),
                top: "Plugins".to_string(),
                sub: "Market".to_string(),
                category: "Market".to_string(),
                domain: "market.nativescript.org".to_string(),
                added_at: item.get("date").and_then(|v| v.as_str()).map(|s| s.to_string()),
                author_name: item
                    .get("publisher")
                    .and_then(|p| p.get("username"))
                    .and_then(|v| v.as_str())
                    .or_else(|| {
                        item.get("author")
                            .and_then(|a| a.get("name"))
                            .and_then(|v| v.as_str())
                    })
                    .map(|s| s.to_string()),
                author_url: Some(npm),
                source: "market".to_string(),
            }
        })
        .collect())
}

/// Searches the npm registry for `<query> nativescript`.
pub fn search_npm(query: &str) -> Result<Vec<PluginCatalogEntry>, String> {
    let trimmed = query.trim();
    if trimmed.len() < 2 {
        return Ok(Vec::new());
    }

    let url = format!(
        "{}?text={}&size=30",
        NPM_SEARCH_URL,
        urlencode(&format!("{} nativescript", trimmed))
    );
    let data = get_json(&url)?;
    let objects = data
        .get("objects")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    Ok(objects
        .iter()
        .filter_map(|obj| {
            let package = obj.get("package")?;
            let name = package.get("name")?.as_str()?.to_string();
            let npm = package
                .get("links")
                .and_then(|l| l.get("npm"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("https://www.npmjs.com/package/{}", name));
            Some(PluginCatalogEntry {
                package_name: name.clone(),
                name,
                description: clean_description(
                    package.get("description").and_then(|v| v.as_str()).unwrap_or("No description provided"),
                ),
                url: npm.clone(),
                top: "Plugins".to_string(),
                sub: "NPM".to_string(),
                category: "NPM".to_string(),
                domain: "npmjs.com".to_string(),
                added_at: package.get("date").and_then(|v| v.as_str()).map(|s| s.to_string()),
                author_name: package
                    .get("publisher")
                    .and_then(|p| p.get("username"))
                    .and_then(|v| v.as_str())
                    .or_else(|| {
                        package.get("author")
                            .and_then(|a| a.get("name"))
                            .and_then(|v| v.as_str())
                    })
                    .map(|s| s.to_string()),
                author_url: Some(npm),
                source: "npm".to_string(),
            })
        })
        .collect())
}

/// Latest published version of the `nativescript` package.
pub fn latest_ns_version() -> Result<String, String> {
    let data = get_json(NPM_LATEST_URL)?;
    data.get("version")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "version field missing".to_string())
}

fn urlencode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 3);
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            b' ' => out.push_str("%20"),
            other => out.push_str(&format!("%{:02X}", other)),
        }
    }
    out
}
