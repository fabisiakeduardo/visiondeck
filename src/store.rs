use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;

pub const CATALOGUE_URL: &str = "https://openactionapi.github.io/plugins/catalogue.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorePlugin {
    pub id: String,
    pub name: String,
    pub author: String,
    pub repository: String,
    pub description: String,
    pub icon_url: String,
    pub featured: bool,
    /// Direct .streamDeckPlugin download link when the catalogue provides one.
    #[serde(default)]
    pub download_url: Option<String>,
}

fn is_featured_plugin(id: &str, repo: &str, name: &str) -> bool {
    let id_l = id.to_lowercase();
    let repo_l = repo.to_lowercase();
    let name_l = name.to_lowercase();
    repo_l.contains("github.com/openactionplugins/")
        || id_l.contains("essentials-for-spotify")
        || id_l.contains("homeassistant")
        || id_l.contains("obs")
        || id_l.contains("discord")
        || id_l.contains("twitch")
        || name_l.contains("spotify")
        || name_l.contains("obs studio")
        || name_l.contains("discord")
        || name_l.contains("home assistant")
        || name_l.contains("pipewire")
        || name_l.contains("audio switcher")
        || name_l.contains("linux app launcher")
}

fn http_client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent("VisionDeck/0.1")
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(60))
        .build()
        .context("Failed to build HTTP client")
}

pub async fn fetch_catalogue() -> Result<Vec<StorePlugin>> {
    let client = http_client()?;
    let map: HashMap<String, Value> = client
        .get(CATALOGUE_URL)
        .send()
        .await
        .context("Could not reach the OpenAction catalogue")?
        .error_for_status()
        .context("OpenAction catalogue returned an error status")?
        .json()
        .await
        .context("OpenAction catalogue returned invalid JSON")?;
    let mut items: Vec<StorePlugin> = map
        .into_iter()
        .filter_map(|(id, v)| {
            // Skip malformed entries instead of failing the whole catalogue.
            if !v.is_object() {
                return None;
            }
            let name = v.get("name").and_then(|s| s.as_str()).unwrap_or("Plugin").to_string();
            let author = v.get("author").and_then(|s| s.as_str()).unwrap_or("").to_string();
            let repository = v.get("repository").and_then(|s| s.as_str()).unwrap_or("").to_string();
            let description = v.get("description").and_then(|s| s.as_str()).unwrap_or("").to_string();
            let download_url = v
                .get("download_url")
                .and_then(|s| s.as_str())
                .filter(|s| s.starts_with("https://"))
                .map(|s| s.to_string());
            let icon_url = format!("https://openactionapi.github.io/plugins/icons/{id}.png");
            let featured = is_featured_plugin(&id, &repository, &name);
            Some(StorePlugin {
                id,
                name,
                author,
                repository,
                description,
                icon_url,
                featured,
                download_url,
            })
        })
        .collect();
    items.sort_by(|a, b| {
        b.featured
            .cmp(&a.featured)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(items)
}

/// Scores a release asset for Linux compatibility. Higher is better; None = unusable.
/// Windows/macOS-only packages are rejected so they can never be installed by mistake.
fn linux_asset_score(name: &str) -> Option<u32> {
    let low = name.to_lowercase();
    let foreign_os = low.contains("windows")
        || low.contains("win32")
        || low.contains("win64")
        || low.contains("-win")
        || low.contains("_win")
        || low.contains(".exe")
        || low.contains("macos")
        || low.contains("darwin")
        || low.contains("osx")
        || low.contains("apple")
        || low.contains("-mac")
        || low.contains("_mac");
    if foreign_os {
        return None;
    }
    let ext_score = if low.ends_with(".streamdeckplugin") {
        3
    } else if low.ends_with(".sdplugin.zip") {
        2
    } else if low.ends_with(".zip") {
        1
    } else {
        return None;
    };
    let linux_bonus = if low.contains("linux") { 10 } else { 0 };
    Some(ext_score + linux_bonus)
}

fn pick_linux_asset(assets: &[Value]) -> Option<String> {
    assets
        .iter()
        .filter_map(|a| {
            let name = a.get("name")?.as_str()?;
            let url = a.get("browser_download_url")?.as_str()?;
            Some((linux_asset_score(name)?, url.to_string()))
        })
        .max_by_key(|(score, _)| *score)
        .map(|(_, url)| url)
}

/// Downloads a `.streamDeckPlugin` package directly from a catalogue `download_url`.
pub async fn download_plugin_from_url(url: &str) -> Result<Vec<u8>> {
    if !url.starts_with("https://") {
        bail!("Refusing non-HTTPS download URL: {url}");
    }
    let client = http_client()?;
    let bytes = client
        .get(url)
        .send()
        .await
        .context("Download request failed")?
        .error_for_status()
        .context("Download returned an error status")?
        .bytes()
        .await
        .context("Download interrupted")?;
    Ok(bytes.to_vec())
}

/// Downloads the latest `.streamDeckPlugin` (or `.zip`) release asset from a GitHub repo URL
pub async fn download_plugin_from_repo(repo_url: &str) -> Result<Vec<u8>> {
    let trimmed = repo_url.trim().trim_end_matches('/');
    let parts: Vec<&str> = trimmed.split('/').collect();
    if parts.len() < 2 {
        bail!("Invalid GitHub repository URL: {repo_url}");
    }
    let owner = parts[parts.len() - 2];
    let repo = parts[parts.len() - 1].trim_end_matches(".git");

    let client = http_client()?;

    // Try /releases/latest first; repos that only publish pre-releases need the list endpoint.
    let latest_url = format!("https://api.github.com/repos/{owner}/{repo}/releases/latest");
    let mut release: Option<Value> = match client.get(&latest_url).send().await {
        Ok(resp) if resp.status().is_success() => resp
            .json::<Value>()
            .await
            .ok()
            .filter(|r| {
                r.get("assets")
                    .and_then(|a| a.as_array())
                    .map(|a| !a.is_empty())
                    .unwrap_or(false)
            }),
        _ => None,
    };
    if release.is_none() {
        let list_url = format!("https://api.github.com/repos/{owner}/{repo}/releases?per_page=20");
        let list: Vec<Value> = client
            .get(&list_url)
            .send()
            .await
            .context("Could not reach the GitHub API")?
            .error_for_status()
            .with_context(|| format!("No published releases in {owner}/{repo}"))?
            .json()
            .await
            .context("GitHub API returned invalid JSON")?;
        release = list
            .into_iter()
            .find(|r| {
                !r.get("draft").and_then(|d| d.as_bool()).unwrap_or(false)
                    && r.get("assets")
                        .and_then(|a| a.as_array())
                        .map(|a| !a.is_empty())
                        .unwrap_or(false)
            });
    }
    let rel = release.with_context(|| format!("No published releases in {owner}/{repo}"))?;

    let assets = rel
        .get("assets")
        .and_then(|a| a.as_array())
        .context("Release has no attached assets")?;

    let asset_url = pick_linux_asset(assets).with_context(|| {
        format!(
            "No Linux-compatible .streamDeckPlugin package found in {owner}/{repo}'s latest release (Windows/macOS-only assets are skipped)"
        )
    })?;

    let bytes = client
        .get(&asset_url)
        .send()
        .await
        .context("Asset download request failed")?
        .error_for_status()
        .context("Asset download returned an error status")?
        .bytes()
        .await
        .context("Asset download interrupted")?;

    Ok(bytes.to_vec())
}
