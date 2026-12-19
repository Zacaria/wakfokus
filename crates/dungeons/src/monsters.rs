use crate::catalog::Refresh;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

pub const HP_URL: &str = "https://stratfu.fr/data/monster_hp.json";
pub const INDEX_URL: &str = "https://stratfu.fr/data/monster_sheets/index.json";
const BASE: &str = "https://stratfu.fr/data/monster_sheets/";
const SEED: &str = include_str!("../../../apps/desktop/public/data/stratfu/monsters.json");

pub fn chunk_url(file: &str) -> Result<String, String> {
    let digits = file
        .strip_prefix("chunk-")
        .and_then(|s| s.strip_suffix(".json"))
        .ok_or("invalid chunk filename")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err("invalid chunk filename".into());
    }
    Ok(format!("{BASE}{file}"))
}
fn array<'a>(v: &'a Value, key: &str) -> Result<&'a Vec<Value>, String> {
    v.get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("missing {key}"))
}
fn field<'a>(v: &'a Value, key: &str) -> Result<&'a Value, String> {
    v.get(key).ok_or_else(|| format!("missing {key}"))
}
fn default(v: Option<&Value>, fallback: Value) -> Value {
    v.cloned().unwrap_or(fallback)
}
/// Ankama illustration id of a sheet: the `data/monsters/<id>.png` portrait
/// file name, else the index entry's `illustration`.
fn illustration(sheet: &Value, fallback: Option<u64>) -> Option<u64> {
    sheet
        .get("portrait")
        .and_then(Value::as_str)
        .and_then(|p| p.rsplit('/').next())
        .and_then(|f| f.strip_suffix(".png"))
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|s| s.parse().ok())
        .or(fallback)
        .filter(|&id| id > 0)
}
fn compact(sheet: &Value, image: Option<u64>) -> Result<Value, String> {
    let stats = field(sheet, "stats")?;
    let hp = field(stats, "hp")?;
    let level = field(sheet, "level")?;
    let mut res = serde_json::Map::new();
    if let Some(rs) = stats.get("resistances") {
        for r in rs.as_array().ok_or("invalid resistances")? {
            let key = field(r, "element")?.as_str().ok_or("invalid element")?;
            res.insert(
                key.into(),
                json!([field(r, "base")?, default(r.get("slope"), json!(0))]),
            );
        }
    }
    let mut spells = Vec::new();
    if let Some(ss) = sheet.get("spells") {
        for s in ss.as_array().ok_or("invalid spells")? {
            let damage = match s.get("damage") {
                None | Some(Value::Null) => continue,
                Some(d) => d.as_array().ok_or("invalid damage")?,
            };
            if damage.is_empty() {
                continue;
            }
            let mut ds = Vec::new();
            for d in damage {
                let element = d
                    .get("resistanceElement")
                    .filter(|v| !v.is_null() && v.as_str() != Some(""))
                    .or_else(|| d.get("element"));
                ds.push(json!({"element": element, "base": default(d.get("base").or_else(|| d.get("value")),json!(0)), "slope": default(d.get("slope"),json!(0))}));
            }
            let range = s.get("range").unwrap_or(&Value::Null);
            spells.push(json!({"name":default(s.get("name"),json!("")), "pa":default(s.get("costs").and_then(|v|v.get("pa")),json!(0)), "range":[default(range.get("min"),json!(0)),default(range.get("max"),json!(0))], "damage":ds, "effects":default(s.get("effects"),json!([]))}));
        }
    }
    Ok(
        json!({"name":field(sheet,"name")?,"level":[field(level,"min")?,field(level,"max")?],"hp":[field(hp,"base")?,default(hp.get("perLevel"),json!(0))],"armor":default(stats.get("armor"),json!(0)),"pa":default(stats.get("pa"),json!(0)),"pm":default(stats.get("pm"),json!(0)),"mastery":default(stats.get("mastery"),json!({})),"resistances":res,"spells":spells,"image":image}),
    )
}
struct Plan {
    hp: Value,
    index: Value,
    wanted: HashSet<u64>,
    dungeons: serde_json::Map<String, Value>,
    files: BTreeSet<String>,
}
fn plan(hp_raw: &str, index_raw: &str) -> Result<Plan, String> {
    let hp: Value = serde_json::from_str(hp_raw).map_err(|e| e.to_string())?;
    let index: Value = serde_json::from_str(index_raw).map_err(|e| e.to_string())?;
    let mut wanted = HashSet::new();
    let mut dungeons = serde_json::Map::new();
    for (page, entries) in field(&hp, "donjons")?
        .as_object()
        .ok_or("invalid donjons")?
    {
        let mut ids = BTreeSet::new();
        for entry in entries.as_array().ok_or("invalid dungeon entries")? {
            let id = entry.get(0).ok_or("missing id")?;
            let id = id
                .as_u64()
                .or_else(|| id.as_str().and_then(|s| s.parse().ok()))
                .ok_or("invalid id")?;
            if id > u32::MAX as u64 {
                return Err("invalid id".into());
            }
            ids.insert(id);
        }
        dungeons.insert(page.trim_matches('/').into(), json!(ids));
    }
    let mut files = BTreeSet::new();
    for item in array(&index, "monsters")? {
        let id = field(item, "id")?.as_u64().ok_or("invalid index id")?;
        if id > u32::MAX as u64 {
            return Err("invalid index id".into());
        }
        wanted.insert(id);
        let file = field(item, "file")?.as_str().ok_or("invalid chunk file")?;
        chunk_url(file)?;
        files.insert(file.to_owned());
    }
    Ok(Plan {
        hp,
        index,
        wanted,
        dungeons,
        files,
    })
}
/// All chunk files referenced by the monster index.
pub fn chunk_files(hp_raw: &str, index_raw: &str) -> Result<Vec<String>, String> {
    Ok(plan(hp_raw, index_raw)?.files.into_iter().collect())
}
pub fn build(
    hp_raw: &str,
    index_raw: &str,
    fetch: &dyn Fn(&str) -> Result<String, String>,
) -> Result<String, String> {
    let Plan {
        hp,
        index,
        wanted,
        dungeons,
        files,
    } = plan(hp_raw, index_raw)?;
    let names: HashMap<u64, Value> = array(&index, "monsters")?
        .iter()
        .filter_map(|item| Some((item.get("id")?.as_u64()?, item.get("name")?.clone())))
        .collect();
    let illustrations: HashMap<u64, u64> = array(&index, "monsters")?
        .iter()
        .filter_map(|item| {
            Some((
                item.get("id")?.as_u64()?,
                item.get("illustration")?.as_u64()?,
            ))
        })
        .collect();
    let mut monsters = serde_json::Map::new();
    for file in files {
        let raw = fetch(&chunk_url(&file)?)?;
        let chunk: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        for sheet in array(&chunk, "monsters")? {
            let id = field(sheet, "id")?.as_u64().ok_or("invalid sheet id")?;
            if wanted.contains(&id) {
                let mut sheet = sheet.clone();
                if sheet.get("name").is_none() {
                    let name = names.get(&id).cloned().unwrap_or_else(|| json!(""));
                    sheet
                        .as_object_mut()
                        .ok_or("invalid sheet")?
                        .insert("name".into(), name);
                }
                monsters.insert(
                    id.to_string(),
                    compact(
                        &sheet,
                        illustration(&sheet, illustrations.get(&id).copied()),
                    )?,
                );
            }
        }
    }
    if monsters.len() != wanted.len() || monsters.is_empty() {
        return Err("incomplete monster sheets".into());
    }
    let generated = hp
        .get("generatedAt")
        .filter(|v| !v.is_null() && v.as_str() != Some(""))
        .or_else(|| index.get("generatedAt"))
        .cloned()
        .unwrap_or(Value::Null);
    serde_json::to_string(&json!({"source":"Stratf'Overlay 0.3.5 (MIT, IttleDew) — data/monster_sheets, data/monster_hp.json", "generatedAt":generated,"dungeons":dungeons,"monsters":monsters})).map_err(|e|e.to_string())
}
fn null_as_empty<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonsterData {
    #[serde(skip)]
    pub raw: String,
    #[serde(default, deserialize_with = "null_as_empty")]
    pub generated_at: String,
    pub dungeons: HashMap<String, Vec<u32>>,
}
impl MonsterData {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let mut data: Self = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        let v: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        if v.get("monsters")
            .and_then(Value::as_object)
            .is_none_or(|m| m.is_empty())
        {
            return Err("no monsters".into());
        }
        data.raw = raw.into();
        Ok(data)
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MonsterMeta {
    pub source_hash: String,
    pub generated_at: String,
    pub fetched_at: Option<String>,
    pub checked_at: Option<String>,
}
pub struct MonsterStore {
    pub dir: PathBuf,
    pub meta: MonsterMeta,
    pub status: String,
    pub message: String,
}
fn atomic(path: &Path, content: &str) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, content).map_err(|e| e.to_string())?;
    fs::rename(tmp, path).map_err(|e| e.to_string())
}
impl MonsterStore {
    pub fn new(dir: impl AsRef<Path>) -> Self {
        let dir = dir.as_ref().to_path_buf();
        let meta = fs::read_to_string(dir.join("monsters-meta.json"))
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
    pub fn load(&self) -> MonsterData {
        fs::read_to_string(self.dir.join("monsters.json"))
            .ok()
            .and_then(|s| MonsterData::parse(&s).ok())
            .unwrap_or_else(|| MonsterData::parse(SEED).expect("valid bundled monsters"))
    }
    /// `stamp` returns a cheap change marker for a chunk URL (HTTP ETag,
    /// Last-Modified, length): sheets change on Stratfu without the index
    /// changing, so every needed chunk is stamped, but only downloaded on change.
    pub fn refresh(
        &mut self,
        fetch: &dyn Fn(&str) -> Result<String, String>,
        stamp: &dyn Fn(&str) -> Result<String, String>,
    ) -> Refresh {
        let result = (|| -> Result<Refresh, String> {
            let hp = fetch(HP_URL)?;
            let index = fetch(INDEX_URL)?;
            // Invalidate pre-panel caches that only retained dungeon monsters.
            let mut source = format!("all-indexed-monsters-v3\n{hp}\n{index}");
            for file in chunk_files(&hp, &index)? {
                source.push('\n');
                source.push_str(&stamp(&chunk_url(&file)?)?);
            }
            let hash = format!("{:x}", Sha256::digest(source.as_bytes()));
            let old = self.load();
            let mut meta = self.meta.clone();
            let now = chrono::Utc::now().to_rfc3339();
            meta.checked_at = Some(now.clone());
            let new = if hash == meta.source_hash {
                None
            } else {
                Some(MonsterData::parse(&build(&hp, &index, fetch)?)?)
            };
            let changed = new.as_ref().is_some_and(|v| v.raw != old.raw);
            meta.source_hash = hash;
            if let Some(ref data) = new {
                meta.generated_at = data.generated_at.clone();
            }
            if changed {
                meta.fetched_at = Some(now);
            }
            fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
            let path = self.dir.join("monsters.json");
            let previous = fs::read(&path).ok();
            if changed {
                atomic(&path, &new.as_ref().unwrap().raw)?;
            }
            if let Err(e) = atomic(
                &self.dir.join("monsters-meta.json"),
                &serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?,
            ) {
                if changed {
                    let rollback = match previous {
                        Some(bytes) => fs::write(&path, bytes),
                        None => fs::remove_file(&path),
                    };
                    if let Err(r) = rollback {
                        return Err(format!("{e}; monster rollback failed: {r}"));
                    }
                }
                return Err(e);
            }
            self.meta = meta;
            Ok(if changed {
                Refresh::Updated {
                    previous_generated_at: old.generated_at,
                    new_generated_at: new.unwrap().generated_at,
                }
            } else {
                Refresh::Unchanged
            })
        })()
        .unwrap_or_else(|reason| Refresh::Kept { reason });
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
