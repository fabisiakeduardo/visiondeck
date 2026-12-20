use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

pub const CATALOGUE_URL: &str = "https://openactionapi.github.io/plugins/catalogue.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorePlugin {
    pub id: String,
    pub name: String,
    pub author: String,
    pub repository: String,
    pub description: String,
}

pub async fn fetch_catalogue() -> Result<Vec<StorePlugin>> {
    let client = reqwest::Client::builder()
        .user_agent("VisionDeck/0.1")
        .build()?;
    let map: HashMap<String, Value> = client.get(CATALOGUE_URL).send().await?.json().await?;
    let mut items: Vec<StorePlugin> = map
        .into_iter()
        .map(|(id, v)| StorePlugin {
            id,
            name: v.get("name").and_then(|s| s.as_str()).unwrap_or("Plugin").to_string(),
            author: v.get("author").and_then(|s| s.as_str()).unwrap_or("").to_string(),
            repository: v.get("repository").and_then(|s| s.as_str()).unwrap_or("").to_string(),
            description: v.get("description").and_then(|s| s.as_str()).unwrap_or("").to_string(),
        })
        .collect();
    items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(items)
}

/// Downloads the latest `.streamDeckPlugin` (or `.zip`) release asset from a GitHub repo URL
pub async fn download_plugin_from_repo(repo_url: &str) -> Result<Vec<u8>> {
    let trimmed = repo_url.trim().trim_end_matches('/');
    let parts: Vec<&str> = trimmed.split('/').collect();
    if parts.len() < 2 {
        bail!("URL de repositório GitHub inválida: {repo_url}");
    }
    let owner = parts[parts.len() - 2];
    let repo = parts[parts.len() - 1];

    let api_url = format!("https://api.github.com/repos/{owner}/{repo}/releases/latest");
    let client = reqwest::Client::builder()
        .user_agent("VisionDeck/0.1")
        .build()?;

    let rel: Value = client
        .get(&api_url)
        .send()
        .await?
        .error_for_status()
        .with_context(|| format!("Sem releases publicadas em {owner}/{repo}"))?
        .json()
        .await?;

    let assets = rel
        .get("assets")
        .and_then(|a| a.as_array())
        .context("Release sem arquivos anexados")?;

    // Prefer Linux .streamDeckPlugin first, then generic .streamDeckPlugin, then Linux .zip
    let asset_url = assets
        .iter()
        .find_map(|a| {
            let name = a.get("name")?.as_str()?;
            let low = name.to_lowercase();
            if (low.ends_with(".streamdeckplugin") || low.ends_with(".sdplugin.zip"))
                && low.contains("linux")
            {
                a.get("browser_download_url")?.as_str().map(|s| s.to_string())
            } else {
                None
            }
        })
        .or_else(|| {
            assets.iter().find_map(|a| {
                let name = a.get("name")?.as_str()?;
                let low = name.to_lowercase();
                if (low.ends_with(".streamdeckplugin") || low.ends_with(".sdplugin.zip"))
                    && !low.contains("win")
                    && !low.contains("mac")
                    && !low.contains("darwin")
                {
                    a.get("browser_download_url")?.as_str().map(|s| s.to_string())
                } else {
                    None
                }
            })
        })
        .or_else(|| {
            assets.iter().find_map(|a| {
                let name = a.get("name")?.as_str()?;
                if name.ends_with(".streamDeckPlugin") || name.ends_with(".sdPlugin.zip") {
                    a.get("browser_download_url")?.as_str().map(|s| s.to_string())
                } else {
                    None
                }
            })
        })
        .or_else(|| {
            assets.iter().find_map(|a| {
                let name = a.get("name")?.as_str()?.to_lowercase();
                if name.ends_with(".zip") && (name.contains("linux") || !name.contains("win")) {
                    a.get("browser_download_url")?.as_str().map(|s| s.to_string())
                } else {
                    None
                }
            })
        })
        .context("Nenhum pacote .streamDeckPlugin compatível encontrado na última release deste repositório")?;

    let bytes = client
        .get(&asset_url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;

    Ok(bytes.to_vec())
}
