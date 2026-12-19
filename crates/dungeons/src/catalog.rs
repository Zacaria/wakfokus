use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

pub const CATALOG_URL: &str = "https://stratfu.fr/outils/companion/dungeon-catalog.json";
pub const VERSION_URL: &str = "https://stratfu.fr/outils/companion/dungeon-overlay-version.json";
const SEED: &str = include_str!("../data/dungeon-catalog.seed.json");
const VERSION: &str = include_str!("../data/dungeon-overlay-version.seed.json");

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    #[serde(default)]
    pub generated_at: String,
    pub dungeons: Vec<Dungeon>,
    #[serde(skip)]
    pub raw: String,
}
#[derive(Debug, Clone, Deserialize)]
pub struct Dungeon {
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub page: String,
    #[serde(default)]
    pub monsters: Vec<Monster>,
}
#[derive(Debug, Clone, Deserialize)]
pub struct Monster {
    #[serde(default)]
    pub name: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CatalogMeta {
    pub version: String,
    pub generated_at: String,
    pub hash: String,
    pub fetched_at: Option<String>,
    pub checked_at: Option<String>,
}
#[derive(Debug, Clone)]
pub enum Refresh {
    Updated {
        previous_generated_at: String,
        new_generated_at: String,
    },
    Unchanged,
    Kept {
        reason: String,
    },
}

fn parse(raw: &str) -> Result<Catalog, String> {
    let mut c: Catalog = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    if c.dungeons.is_empty() {
        return Err("empty catalog".into());
    }
    c.raw = raw.to_owned();
    Ok(c)
}
fn hash(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
fn version(raw: &str) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    v.get("version")
        .and_then(|v| v.as_str())
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "missing version".into())
}
fn atomic(path: &Path, contents: &str) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, contents).map_err(|e| e.to_string())?;
    fs::rename(tmp, path).map_err(|e| e.to_string())
}
pub struct CatalogStore {
    pub dir: PathBuf,
    pub meta: CatalogMeta,
    pub status: String,
    pub message: String,
}
impl CatalogStore {
    pub fn new(dir: impl AsRef<Path>) -> Self {
        let dir = dir.as_ref().to_path_buf();
        let meta = fs::read_to_string(dir.join("catalog-meta.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Self {
            dir,
            meta,
            status: "seed".into(),
            message: String::new(),
        }
    }
    pub fn load(&self) -> Catalog {
        fs::read_to_string(self.dir.join("dungeon-catalog.json"))
            .ok()
            .and_then(|s| parse(&s).ok())
            .unwrap_or_else(|| parse(SEED).expect("valid bundled catalog"))
    }
    pub fn refresh(&mut self, fetch: &dyn Fn(&str) -> Result<String, String>) -> Refresh {
        let old = self.load();
        let result = (|| -> Result<Refresh, String> {
            let new_version = version(&fetch(VERSION_URL)?)?;
            let new = parse(&fetch(CATALOG_URL)?)?;
            let previous_version = if self.meta.version.is_empty() {
                version(VERSION)?
            } else {
                self.meta.version.clone()
            };
            let changed = new_version != previous_version
                || new.generated_at != old.generated_at
                || hash(&new.raw) != hash(&old.raw);
            let now = chrono::Utc::now().to_rfc3339();
            let mut meta = self.meta.clone();
            meta.version = new_version;
            meta.generated_at = new.generated_at.clone();
            meta.hash = hash(&new.raw);
            meta.checked_at = Some(now.clone());
            if changed {
                meta.fetched_at = Some(now);
            }
            fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
            let catalog_path = self.dir.join("dungeon-catalog.json");
            let previous_file = fs::read(&catalog_path).ok();
            if changed {
                atomic(&catalog_path, &new.raw)?;
            }
            if let Err(error) = atomic(
                &self.dir.join("catalog-meta.json"),
                &serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?,
            ) {
                if changed {
                    let rollback = match previous_file {
                        Some(bytes) => fs::write(&catalog_path, bytes),
                        None => fs::remove_file(&catalog_path),
                    };
                    if let Err(rollback_error) = rollback {
                        return Err(format!(
                            "{error}; catalog rollback failed: {rollback_error}"
                        ));
                    }
                }
                return Err(error);
            }
            self.meta = meta;
            Ok(if changed {
                Refresh::Updated {
                    previous_generated_at: old.generated_at,
                    new_generated_at: new.generated_at,
                }
            } else {
                Refresh::Unchanged
            })
        })();
        let result = result.unwrap_or_else(|reason| Refresh::Kept { reason });
        self.status = match &result {
            Refresh::Updated { .. } => "updated",
            Refresh::Unchanged => "unchanged",
            Refresh::Kept { .. } => "kept",
        }
        .into();
        self.message = match &result {
            Refresh::Kept { reason } => reason.clone(),
            _ => String::new(),
        };
        result
    }
}
// stratfu.fr answers 403 to browser-like or anonymous user agents.
const USER_AGENT: &str = concat!(
    "WakFocus/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/Zacaria/wakfokus)"
);
fn request(method: &str, url: &str) -> Result<ureq::Response, String> {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(30))
        .build()
        .request(method, url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| e.to_string())
}
pub fn fetch(url: &str) -> Result<String, String> {
    request("GET", url)?
        .into_string()
        .map_err(|e| e.to_string())
}
/// Change marker of a remote file from a HEAD request: ETag, Last-Modified, length.
pub fn stamp(url: &str) -> Result<String, String> {
    let response = request("HEAD", url)?;
    Ok(["etag", "last-modified", "content-length"]
        .map(|h| response.header(h).unwrap_or_default().to_owned())
        .join("|"))
}
