use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use conjure_core::{Asset, AssetKind, AssetRequest, StyleCard, ValidationReport, verify_request};
use rusqlite::{Connection, OptionalExtension, params};

use crate::error::StoreError;
use crate::hash::{asset_hash, blob_hash, card_hash};

pub type RecordId = String;

pub struct Store {
    root: PathBuf,
    conn: Connection,
}

pub struct CardSummary {
    pub hash: String,
    pub id: String,
    pub name: String,
    pub saved_at: i64,
}

pub struct AssetSummary {
    pub hash: String,
    pub style_card_hash: String,
    pub name: String,
    pub kind: String,
    pub width: u32,
    pub height: u32,
    pub saved_at: i64,
    pub tags: Vec<String>,
}

pub struct ListFilter {
    pub tag: Option<String>,
}

pub struct GcReport {
    pub removed: usize,
    pub kept: usize,
}

#[derive(Debug, Clone)]
pub struct Verification(pub ValidationReport);

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Provenance {
    pub prompt: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub repairs_used: Option<u32>,
    pub parent_hash: Option<String>,
    pub spec_json: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AnimationMeta {
    pub fps: u32,
    pub looping: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AssetMeta {
    pub hash: String,
    pub style_card_hash: String,
    pub name: String,
    pub kind: String,
    pub width: u32,
    pub height: u32,
    pub saved_at: i64,
    pub tags: Vec<String>,
    pub sets: Vec<String>,
    pub prompt: Option<String>,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub repairs_used: Option<u32>,
    pub parent_hash: Option<String>,
    pub spec_json: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<AnimationMeta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pivot: Option<conjure_core::Pivot>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SetSummary {
    pub name: String,
    pub asset_count: usize,
    pub created_at: i64,
}

pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let mut i = 0;
    let mut j = 0;
    while i < ab.len() && j < bb.len() {
        let a_digit = ab[i].is_ascii_digit();
        let b_digit = bb[j].is_ascii_digit();
        if a_digit && b_digit {
            let a_start = i;
            while i < ab.len() && ab[i].is_ascii_digit() {
                i += 1;
            }
            let b_start = j;
            while j < bb.len() && bb[j].is_ascii_digit() {
                j += 1;
            }
            let a_num = &ab[a_start..i];
            let b_num = &bb[b_start..j];
            let a_trim = &a_num[a_num.iter().position(|&c| c != b'0').unwrap_or(a_num.len())..];
            let b_trim = &b_num[b_num.iter().position(|&c| c != b'0').unwrap_or(b_num.len())..];
            match a_trim
                .len()
                .cmp(&b_trim.len())
                .then_with(|| a_trim.cmp(b_trim))
            {
                Ordering::Equal => continue,
                ord => return ord,
            }
        } else {
            match ab[i].cmp(&bb[j]) {
                Ordering::Equal => {
                    i += 1;
                    j += 1;
                }
                ord => return ord,
            }
        }
    }
    ab.len().cmp(&bb.len()).then_with(|| a.cmp(b))
}

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_secs() as i64)
        .unwrap_or(0)
}

fn card_json(card: &StyleCard) -> Result<String, StoreError> {
    serde_json::to_string(card)
        .map_err(|e| StoreError::Invalid(format!("cannot serialize style card: {e}")))
}

fn kind_label(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::Sprite { .. } => "sprite",
        AssetKind::Tileset { .. } => "tile",
        AssetKind::Animation { .. } => "animation",
    }
}

fn is_hex_prefix(prefix: &str) -> bool {
    (8..=64).contains(&prefix.len()) && prefix.bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_blob_hash_name(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn blob_matches(path: &Path, expected_hash: &str) -> Result<bool, StoreError> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(blob_hash(&bytes) == expected_hash),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(StoreError::Io(e)),
    }
}

fn write_blob_atomic(dir: &Path, hash: &str, bytes: &[u8]) -> Result<(), StoreError> {
    let mut collision: Option<std::io::Error> = None;
    for _ in 0..8 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|s| s.as_nanos())
            .unwrap_or(0);
        let temp_path = dir.join(format!(
            "{hash}.{}.{}.{}.tmp",
            std::process::id(),
            nanos,
            TEMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
        {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                collision = Some(e);
                continue;
            }
            Err(e) => return Err(StoreError::Io(e)),
        };
        let write_result = file.write_all(bytes).and_then(|()| file.sync_all());
        drop(file);
        let write_result = write_result.and_then(|()| std::fs::rename(&temp_path, dir.join(hash)));
        if let Err(e) = write_result {
            let _ = std::fs::remove_file(&temp_path);
            return Err(StoreError::Io(e));
        }
        return Ok(());
    }
    Err(StoreError::Io(collision.unwrap_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            format!("temp name collision for blob {hash}"),
        )
    })))
}

impl Store {
    pub fn create(project_root: &Path) -> Result<Self, StoreError> {
        std::fs::create_dir_all(project_root.join(".conjure").join("blobs"))?;
        let conn = Connection::open(project_root.join(".conjure").join("conjure.sqlite"))?;
        let mut store = Store {
            root: project_root.to_path_buf(),
            conn,
        };
        store.setup()?;
        Ok(store)
    }

    pub fn open(project_root: &Path) -> Result<Self, StoreError> {
        let conjure_dir = project_root.join(".conjure");
        if !conjure_dir.exists() {
            return Err(StoreError::NotFound(
                "no .conjure/ found (run conjure init)".into(),
            ));
        }
        if !conjure_dir.join("conjure.sqlite").exists() {
            return Err(StoreError::Invalid(
                "store not initialized (run conjure init)".into(),
            ));
        }
        let conn = Connection::open(conjure_dir.join("conjure.sqlite"))?;
        let mut store = Store {
            root: project_root.to_path_buf(),
            conn,
        };
        store.setup()?;
        Ok(store)
    }

    fn setup(&mut self) -> Result<(), StoreError> {
        self.conn.busy_timeout(Duration::from_secs(5))?;
        self.conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA foreign_keys=ON;
             CREATE TABLE IF NOT EXISTS style_cards(hash TEXT PRIMARY KEY, id TEXT NOT NULL, name TEXT NOT NULL, json TEXT NOT NULL, saved_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS assets(hash TEXT PRIMARY KEY, style_card_hash TEXT NOT NULL REFERENCES style_cards(hash), name TEXT NOT NULL, kind TEXT NOT NULL, width INTEGER NOT NULL, height INTEGER NOT NULL, blob_hash TEXT NOT NULL, saved_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS tags(asset_hash TEXT NOT NULL REFERENCES assets(hash), tag TEXT NOT NULL, PRIMARY KEY(asset_hash, tag));",
        )?;
        let has_asset_names: bool = self
            .conn
            .query_row(
                "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'asset_names'",
                [],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if !has_asset_names {
            let tx = rusqlite::Transaction::new_unchecked(
                &self.conn,
                rusqlite::TransactionBehavior::Immediate,
            )?;
            tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS asset_names(asset_hash TEXT NOT NULL REFERENCES assets(hash), name TEXT NOT NULL, PRIMARY KEY(asset_hash, name));",
            )?;
            tx.execute(
                "INSERT OR IGNORE INTO asset_names(asset_hash, name) SELECT hash, name FROM assets",
                [],
            )?;
            tx.commit()?;
        }
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS asset_provenance(
                asset_hash TEXT PRIMARY KEY REFERENCES assets(hash) ON DELETE CASCADE,
                prompt TEXT,
                model TEXT,
                provider TEXT,
                repairs_used INTEGER,
                parent_hash TEXT,
                spec_json TEXT
             );
             CREATE TABLE IF NOT EXISTS sets(
                name TEXT PRIMARY KEY,
                created_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS set_members(
                set_name TEXT NOT NULL REFERENCES sets(name) ON DELETE CASCADE,
                asset_hash TEXT NOT NULL REFERENCES assets(hash) ON DELETE CASCADE,
                position INTEGER NOT NULL,
                PRIMARY KEY(set_name, asset_hash)
             );
             CREATE TABLE IF NOT EXISTS asset_animations(
                asset_hash TEXT PRIMARY KEY REFERENCES assets(hash) ON DELETE CASCADE,
                fps INTEGER NOT NULL,
                looping INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS asset_pivots(
                asset_hash TEXT PRIMARY KEY REFERENCES assets(hash) ON DELETE CASCADE,
                x INTEGER NOT NULL,
                y INTEGER NOT NULL
             );",
        )?;
        Ok(())
    }

    pub fn save_card(&self, card: &StyleCard) -> Result<RecordId, StoreError> {
        card.validate().map_err(StoreError::Invalid)?;
        let hash = card_hash(card)?;
        let json = card_json(card)?;
        self.conn.execute(
            "INSERT OR IGNORE INTO style_cards(hash, id, name, json, saved_at) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![hash, card.id, card.name, json, now_secs()],
        )?;
        Ok(hash)
    }

    pub fn save_assets_with_provenance(
        &self,
        request: &AssetRequest,
        assets: &[Asset],
        provenance: &Provenance,
    ) -> Result<Vec<RecordId>, StoreError> {
        request.style_card.validate().map_err(StoreError::Invalid)?;
        request.kind.validate().map_err(StoreError::Invalid)?;
        let report = verify_request(request, assets);
        if !report.passed {
            return Err(StoreError::Verify(Verification(report)));
        }
        for (i, asset) in assets.iter().enumerate() {
            if asset.style_card_id != request.style_card.id {
                return Err(StoreError::Invalid(format!(
                    "asset {i} references style card {}, expected {}",
                    asset.style_card_id, request.style_card.id
                )));
            }
        }
        let style_hash = card_hash(&request.style_card)?;
        let json = card_json(&request.style_card)?;
        let blobs_dir = self.root.join(".conjure").join("blobs");
        let mut asset_hashes = Vec::with_capacity(assets.len());
        let mut blob_hashes = Vec::with_capacity(assets.len());

        let norm = |s: &Option<String>| -> Option<String> {
            s.as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(ToOwned::to_owned)
        };
        let eff_prompt = norm(&provenance.prompt).or_else(|| {
            request
                .effective_prompt()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(ToOwned::to_owned)
        });
        let eff_model = norm(&provenance.model);
        let eff_provider = norm(&provenance.provider);
        let eff_repairs_used = provenance.repairs_used.map(|r| r as i64);
        let eff_parent_hash = norm(&provenance.parent_hash);
        let eff_spec_json = norm(&provenance.spec_json);
        let has_provenance = eff_prompt.is_some()
            || eff_model.is_some()
            || eff_provider.is_some()
            || eff_repairs_used.is_some()
            || eff_parent_hash.is_some()
            || eff_spec_json.is_some();

        // Immediate transaction: the blob check and the row insert are
        // serialized against gc's reference snapshot.
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        for asset in assets {
            let asset_hash_value = asset_hash(
                &request.style_card.id,
                asset.width,
                asset.height,
                &asset.pixels,
            );
            let blob_hash_value = blob_hash(&asset.pixels);
            let blob_path = blobs_dir.join(&blob_hash_value);
            if !blob_matches(&blob_path, &blob_hash_value)? {
                write_blob_atomic(&blobs_dir, &blob_hash_value, &asset.pixels)?;
            }
            asset_hashes.push(asset_hash_value);
            blob_hashes.push(blob_hash_value);
        }
        let now = now_secs();
        tx.execute(
            "INSERT OR IGNORE INTO style_cards(hash, id, name, json, saved_at) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                style_hash,
                request.style_card.id,
                request.style_card.name,
                json,
                now
            ],
        )?;
        for (i, asset) in assets.iter().enumerate() {
            let name = match request.kind {
                AssetKind::Sprite { .. } => request.name.clone(),
                AssetKind::Tileset { .. } => format!("{}#{i}", request.name),
                AssetKind::Animation { .. } => format!("{}#{i}", request.name),
            };
            tx.execute(
                "INSERT OR IGNORE INTO assets(hash, style_card_hash, name, kind, width, height, blob_hash, saved_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    asset_hashes[i],
                    style_hash,
                    name.clone(),
                    kind_label(request.kind),
                    asset.width,
                    asset.height,
                    blob_hashes[i],
                    now
                ],
            )?;
            tx.execute(
                "INSERT OR IGNORE INTO asset_names(asset_hash, name) VALUES (?1, ?2)",
                params![asset_hashes[i], name],
            )?;
            if has_provenance {
                tx.execute(
                    "INSERT INTO asset_provenance(asset_hash, prompt, model, provider, repairs_used, parent_hash, spec_json) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
                     ON CONFLICT(asset_hash) DO UPDATE SET \
                       prompt = COALESCE(excluded.prompt, asset_provenance.prompt), \
                       model = COALESCE(excluded.model, asset_provenance.model), \
                       provider = COALESCE(excluded.provider, asset_provenance.provider), \
                       repairs_used = COALESCE(excluded.repairs_used, asset_provenance.repairs_used), \
                       parent_hash = COALESCE(excluded.parent_hash, asset_provenance.parent_hash), \
                       spec_json = COALESCE(excluded.spec_json, asset_provenance.spec_json)",
                    params![
                        asset_hashes[i],
                        eff_prompt,
                        eff_model,
                        eff_provider,
                        eff_repairs_used,
                        eff_parent_hash,
                        eff_spec_json
                    ],
                )?;
            }
            if let AssetKind::Animation { fps, looping, .. } = request.kind {
                tx.execute(
                    "INSERT INTO asset_animations(asset_hash, fps, looping) \
                     VALUES (?1, ?2, ?3) \
                     ON CONFLICT(asset_hash) DO UPDATE SET \
                       fps = excluded.fps, \
                       looping = excluded.looping",
                    params![asset_hashes[i], i64::from(fps), i64::from(looping)],
                )?;
            }
        }
        let trimmed_set = request.name.trim();
        if assets.len() >= 2 && !trimmed_set.is_empty() {
            tx.execute(
                "INSERT OR IGNORE INTO sets(name, created_at) VALUES (?1, ?2)",
                params![trimmed_set, now],
            )?;
            tx.execute(
                "DELETE FROM set_members WHERE set_name = ?1",
                params![trimmed_set],
            )?;
            for (i, hash) in asset_hashes.iter().enumerate() {
                tx.execute(
                    "INSERT OR IGNORE INTO set_members(set_name, asset_hash, position) VALUES (?1, ?2, ?3)",
                    params![trimmed_set, hash, i as i64],
                )?;
            }
        }
        tx.commit()?;
        Ok(asset_hashes)
    }

    pub fn asset_meta(&self, hash: &str) -> Result<AssetMeta, StoreError> {
        let summary = self.asset_summary(hash)?;
        let mut stmt = self
            .conn
            .prepare("SELECT set_name FROM set_members WHERE asset_hash = ?1")?;
        let mut sets = stmt
            .query_map(params![hash], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        sets.sort_by(|a, b| natural_cmp(a, b));

        let prov = self
            .conn
            .query_row(
                "SELECT prompt, model, provider, repairs_used, parent_hash, spec_json \
                 FROM asset_provenance WHERE asset_hash = ?1",
                params![hash],
                |row| {
                    let repairs: Option<i64> = row.get(3)?;
                    Ok(Provenance {
                        prompt: row.get(0)?,
                        model: row.get(1)?,
                        provider: row.get(2)?,
                        repairs_used: repairs.and_then(|r| u32::try_from(r).ok()),
                        parent_hash: row.get(4)?,
                        spec_json: row.get(5)?,
                    })
                },
            )
            .optional()?
            .unwrap_or_default();

        let animation = self.animation_meta(hash)?;
        let pivot = self.get_pivot(hash)?;

        Ok(AssetMeta {
            hash: summary.hash,
            style_card_hash: summary.style_card_hash,
            name: summary.name,
            kind: summary.kind,
            width: summary.width,
            height: summary.height,
            saved_at: summary.saved_at,
            tags: summary.tags,
            sets,
            prompt: prov.prompt,
            model: prov.model,
            provider: prov.provider,
            repairs_used: prov.repairs_used,
            parent_hash: prov.parent_hash,
            spec_json: prov.spec_json,
            animation,
            pivot,
        })
    }

    pub fn set_pivot(
        &self,
        asset_hash: &str,
        pivot: conjure_core::Pivot,
    ) -> Result<(), StoreError> {
        let dims: Option<(i64, i64)> = self
            .conn
            .query_row(
                "SELECT width, height FROM assets WHERE hash = ?1",
                params![asset_hash],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((w, h)) = dims else {
            return Err(StoreError::NotFound(format!("no asset {asset_hash}")));
        };
        let w = u32::try_from(w).map_err(|_| StoreError::Invalid("invalid asset width".into()))?;
        let h = u32::try_from(h).map_err(|_| StoreError::Invalid("invalid asset height".into()))?;
        pivot.validate(w, h).map_err(StoreError::Invalid)?;
        self.conn.execute(
            "INSERT INTO asset_pivots(asset_hash, x, y) VALUES (?1, ?2, ?3) \
             ON CONFLICT(asset_hash) DO UPDATE SET x = excluded.x, y = excluded.y",
            params![asset_hash, i64::from(pivot.x), i64::from(pivot.y)],
        )?;
        Ok(())
    }

    pub fn clear_pivot(&self, asset_hash: &str) -> Result<(), StoreError> {
        self.ensure_asset_exists(asset_hash)?;
        self.conn.execute(
            "DELETE FROM asset_pivots WHERE asset_hash = ?1",
            params![asset_hash],
        )?;
        Ok(())
    }

    pub fn get_pivot(&self, asset_hash: &str) -> Result<Option<conjure_core::Pivot>, StoreError> {
        self.conn
            .query_row(
                "SELECT x, y FROM asset_pivots WHERE asset_hash = ?1",
                params![asset_hash],
                |row| {
                    let x: i64 = row.get(0)?;
                    let y: i64 = row.get(1)?;
                    Ok(conjure_core::Pivot {
                        x: u32::try_from(x).unwrap_or(0),
                        y: u32::try_from(y).unwrap_or(0),
                    })
                },
            )
            .optional()
            .map_err(StoreError::from)
    }

    pub fn get_pivots(
        &self,
        hashes: &[String],
    ) -> Result<std::collections::HashMap<String, conjure_core::Pivot>, StoreError> {
        let mut map = std::collections::HashMap::new();
        for hash in hashes {
            if let Some(pivot) = self.get_pivot(hash)? {
                map.insert(hash.clone(), pivot);
            }
        }
        Ok(map)
    }

    pub fn animation_meta(&self, hash: &str) -> Result<Option<AnimationMeta>, StoreError> {
        self.conn
            .query_row(
                "SELECT fps, looping FROM asset_animations WHERE asset_hash = ?1",
                params![hash],
                |row| {
                    let fps: i64 = row.get(0)?;
                    let looping: i64 = row.get(1)?;
                    Ok(AnimationMeta {
                        fps: u32::try_from(fps).unwrap_or(1),
                        looping: looping != 0,
                    })
                },
            )
            .optional()
            .map_err(StoreError::from)
    }

    fn ensure_asset_exists(&self, hash: &str) -> Result<(), StoreError> {
        let exists = self
            .conn
            .query_row(
                "SELECT 1 FROM assets WHERE hash = ?1",
                params![hash],
                |_| Ok(()),
            )
            .optional()?;
        if exists.is_none() {
            return Err(StoreError::NotFound(format!("no asset {hash}")));
        }
        Ok(())
    }

    pub fn untag(&self, hash: &str, tag: &str) -> Result<(), StoreError> {
        self.ensure_asset_exists(hash)?;
        self.conn.execute(
            "DELETE FROM tags WHERE asset_hash = ?1 AND tag = ?2",
            params![hash, tag],
        )?;
        Ok(())
    }

    pub fn rename_asset(&self, hash: &str, new_name: &str) -> Result<(), StoreError> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Err(StoreError::Invalid("asset name must not be empty".into()));
        }
        self.ensure_asset_exists(hash)?;
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        tx.execute(
            "UPDATE assets SET name = ?1 WHERE hash = ?2",
            params![trimmed, hash],
        )?;
        tx.execute(
            "DELETE FROM asset_names WHERE asset_hash = ?1",
            params![hash],
        )?;
        tx.execute(
            "INSERT INTO asset_names(asset_hash, name) VALUES (?1, ?2)",
            params![hash, trimmed],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete_asset(&self, hash: &str) -> Result<(), StoreError> {
        self.ensure_asset_exists(hash)?;
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        tx.execute("DELETE FROM tags WHERE asset_hash = ?1", params![hash])?;
        tx.execute(
            "DELETE FROM asset_names WHERE asset_hash = ?1",
            params![hash],
        )?;
        tx.execute(
            "DELETE FROM asset_provenance WHERE asset_hash = ?1",
            params![hash],
        )?;
        tx.execute(
            "DELETE FROM set_members WHERE asset_hash = ?1",
            params![hash],
        )?;
        tx.execute(
            "DELETE FROM asset_animations WHERE asset_hash = ?1",
            params![hash],
        )?;
        tx.execute(
            "DELETE FROM asset_pivots WHERE asset_hash = ?1",
            params![hash],
        )?;
        tx.execute("DELETE FROM assets WHERE hash = ?1", params![hash])?;
        tx.execute(
            "DELETE FROM sets WHERE NOT EXISTS (SELECT 1 FROM set_members WHERE set_name = sets.name)",
            [],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete_card(&self, hash: &str) -> Result<(), StoreError> {
        let exists = self
            .conn
            .query_row(
                "SELECT 1 FROM style_cards WHERE hash = ?1",
                params![hash],
                |_| Ok(()),
            )
            .optional()?;
        if exists.is_none() {
            return Err(StoreError::NotFound(format!("no style card {hash}")));
        }
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM assets WHERE style_card_hash = ?1",
            params![hash],
            |row| row.get(0),
        )?;
        if count > 0 {
            return Err(StoreError::Invalid(format!(
                "cannot delete style card {hash}: referenced by {count} asset(s)"
            )));
        }
        self.conn
            .execute("DELETE FROM style_cards WHERE hash = ?1", params![hash])?;
        Ok(())
    }

    pub fn list_sets(&self) -> Result<Vec<SetSummary>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT s.name, COUNT(m.asset_hash), s.created_at \
             FROM sets s LEFT JOIN set_members m ON m.set_name = s.name \
             GROUP BY s.name, s.created_at",
        )?;
        let mut sets = stmt
            .query_map([], |row| {
                let count: i64 = row.get(1)?;
                Ok(SetSummary {
                    name: row.get(0)?,
                    asset_count: count.max(0) as usize,
                    created_at: row.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        sets.sort_by(|a, b| natural_cmp(&a.name, &b.name));
        Ok(sets)
    }

    pub fn set_add(&self, set_name: &str, asset_hashes: &[String]) -> Result<(), StoreError> {
        let trimmed = set_name.trim();
        if trimmed.is_empty() {
            return Err(StoreError::Invalid("set name must not be empty".into()));
        }
        if asset_hashes.is_empty() {
            return Err(StoreError::Invalid(
                "at least one asset hash is required".into(),
            ));
        }
        for hash in asset_hashes {
            self.ensure_asset_exists(hash)?;
        }
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        tx.execute(
            "INSERT OR IGNORE INTO sets(name, created_at) VALUES (?1, ?2)",
            params![trimmed, now_secs()],
        )?;
        let mut next_pos: i64 = tx.query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM set_members WHERE set_name = ?1",
            params![trimmed],
            |row| row.get(0),
        )?;
        for hash in asset_hashes {
            let inserted = tx.execute(
                "INSERT OR IGNORE INTO set_members(set_name, asset_hash, position) VALUES (?1, ?2, ?3)",
                params![trimmed, hash, next_pos],
            )?;
            if inserted > 0 {
                next_pos += 1;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_remove(&self, set_name: &str, asset_hashes: &[String]) -> Result<(), StoreError> {
        let trimmed = set_name.trim();
        if trimmed.is_empty() {
            return Err(StoreError::Invalid("set name must not be empty".into()));
        }
        if asset_hashes.is_empty() {
            return Err(StoreError::Invalid(
                "at least one asset hash is required".into(),
            ));
        }
        let exists = self
            .conn
            .query_row(
                "SELECT 1 FROM sets WHERE name = ?1",
                params![trimmed],
                |_| Ok(()),
            )
            .optional()?;
        if exists.is_none() {
            return Err(StoreError::NotFound(format!("no set {trimmed}")));
        }
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        for hash in asset_hashes {
            tx.execute(
                "DELETE FROM set_members WHERE set_name = ?1 AND asset_hash = ?2",
                params![trimmed, hash],
            )?;
        }
        let remaining: i64 = tx.query_row(
            "SELECT COUNT(*) FROM set_members WHERE set_name = ?1",
            params![trimmed],
            |row| row.get(0),
        )?;
        if remaining == 0 {
            tx.execute("DELETE FROM sets WHERE name = ?1", params![trimmed])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_set_assets(
        &self,
        set_name: &str,
        tag: Option<&str>,
    ) -> Result<Vec<AssetSummary>, StoreError> {
        let trimmed = set_name.trim();
        let exists = self
            .conn
            .query_row(
                "SELECT 1 FROM sets WHERE name = ?1",
                params![trimmed],
                |_| Ok(()),
            )
            .optional()?;
        if exists.is_none() {
            return Err(StoreError::NotFound(format!("no set {trimmed}")));
        }
        let sql = match tag {
            Some(_) => {
                "SELECT a.hash, a.style_card_hash, a.name, a.kind, a.width, a.height, a.saved_at \
                 FROM set_members m JOIN assets a ON a.hash = m.asset_hash \
                 WHERE m.set_name = ?1 AND a.hash IN (SELECT asset_hash FROM tags WHERE tag = ?2) \
                 ORDER BY m.position ASC"
            }
            None => {
                "SELECT a.hash, a.style_card_hash, a.name, a.kind, a.width, a.height, a.saved_at \
                 FROM set_members m JOIN assets a ON a.hash = m.asset_hash \
                 WHERE m.set_name = ?1 \
                 ORDER BY m.position ASC"
            }
        };
        let mut stmt = self.conn.prepare(sql)?;
        let mut summaries = match tag {
            Some(t) => stmt
                .query_map(params![trimmed, t], Self::summary_row)?
                .collect::<Result<Vec<_>, _>>()?,
            None => stmt
                .query_map(params![trimmed], Self::summary_row)?
                .collect::<Result<Vec<_>, _>>()?,
        };
        for summary in &mut summaries {
            summary.tags = self.tags_for(&summary.hash)?;
        }
        Ok(summaries)
    }

    pub fn list_tagged_assets_unique(&self, tag: &str) -> Result<Vec<AssetSummary>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT a.hash, a.style_card_hash, a.name, a.kind, a.width, a.height, a.saved_at \
             FROM assets a \
             WHERE a.hash IN (SELECT asset_hash FROM tags WHERE tag = ?1)",
        )?;
        let mut summaries = stmt
            .query_map(params![tag], Self::summary_row)?
            .collect::<Result<Vec<_>, _>>()?;
        for summary in &mut summaries {
            summary.tags = self.tags_for(&summary.hash)?;
        }
        summaries.sort_by(|a, b| {
            natural_cmp(&a.name, &b.name)
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.hash.cmp(&b.hash))
        });
        Ok(summaries)
    }

    pub fn save_assets(
        &self,
        request: &AssetRequest,
        assets: &[Asset],
    ) -> Result<Vec<RecordId>, StoreError> {
        self.save_assets_with_provenance(request, assets, &Provenance::default())
    }

    pub fn load_card(&self, hash: &str) -> Result<StyleCard, StoreError> {
        let row = self
            .conn
            .query_row(
                "SELECT id, json FROM style_cards WHERE hash = ?1",
                params![hash],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?;
        let Some((row_id, json)) = row else {
            return Err(StoreError::NotFound(format!("no style card {hash}")));
        };
        let card: StyleCard = serde_json::from_str(&json)
            .map_err(|e| StoreError::Invalid(format!("cannot deserialize style card: {e}")))?;
        let recomputed = card_hash(&card)?;
        if recomputed != hash {
            return Err(StoreError::Corrupt {
                path: format!(".conjure/conjure.sqlite#style_cards:{hash}"),
                expected: hash.to_string(),
                actual: recomputed,
            });
        }
        if card.id != row_id {
            return Err(StoreError::Corrupt {
                path: format!(".conjure/conjure.sqlite#style_cards:{hash}"),
                expected: row_id,
                actual: card.id,
            });
        }
        Ok(card)
    }

    pub fn load_asset(&self, hash: &str) -> Result<Asset, StoreError> {
        let row = self
            .conn
            .query_row(
                "SELECT a.style_card_hash, c.id, a.width, a.height, a.blob_hash \
                 FROM assets a JOIN style_cards c ON a.style_card_hash = c.hash \
                 WHERE a.hash = ?1",
                params![hash],
                |row| {
                    Ok((
                        row.get::<_, String>(1)?,
                        row.get::<_, u32>(2)?,
                        row.get::<_, u32>(3)?,
                        row.get::<_, String>(4)?,
                    ))
                },
            )
            .optional()?;
        let Some((card_id, width, height, stored_blob_hash)) = row else {
            return Err(StoreError::NotFound(format!("no asset {hash}")));
        };
        let blob_path = self.blob_path(&stored_blob_hash);
        let blob_str = blob_path.to_string_lossy().into_owned();
        let pixels = match std::fs::read(blob_path) {
            Ok(pixels) => pixels,
            Err(_) => {
                return Err(StoreError::Corrupt {
                    path: blob_str,
                    expected: stored_blob_hash,
                    actual: "unreadable".to_string(),
                });
            }
        };
        let recomputed = asset_hash(&card_id, width, height, &pixels);
        if recomputed != hash {
            return Err(StoreError::Corrupt {
                path: blob_str.clone(),
                expected: hash.to_string(),
                actual: recomputed,
            });
        }
        let recomputed_blob = blob_hash(&pixels);
        if recomputed_blob != stored_blob_hash {
            return Err(StoreError::Corrupt {
                path: blob_str,
                expected: stored_blob_hash,
                actual: recomputed_blob,
            });
        }
        Ok(Asset {
            style_card_id: card_id,
            width,
            height,
            pixels,
        })
    }

    pub fn list_cards(&self) -> Result<Vec<CardSummary>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT hash, id, name, saved_at FROM style_cards ORDER BY id, hash")?;
        let cards = stmt
            .query_map([], |row| {
                Ok(CardSummary {
                    hash: row.get(0)?,
                    id: row.get(1)?,
                    name: row.get(2)?,
                    saved_at: row.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(cards)
    }

    fn summary_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AssetSummary> {
        Ok(AssetSummary {
            hash: row.get(0)?,
            style_card_hash: row.get(1)?,
            name: row.get(2)?,
            kind: row.get(3)?,
            width: row.get(4)?,
            height: row.get(5)?,
            saved_at: row.get(6)?,
            tags: Vec::new(),
        })
    }

    fn tags_for(&self, hash: &str) -> Result<Vec<String>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT tag FROM tags WHERE asset_hash = ?1 ORDER BY tag")?;
        let tags = stmt
            .query_map(params![hash], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(tags)
    }

    pub fn list_assets(&self, filter: &ListFilter) -> Result<Vec<AssetSummary>, StoreError> {
        let sql = match filter.tag {
            Some(_) => {
                "SELECT a.hash, a.style_card_hash, n.name, a.kind, a.width, a.height, a.saved_at FROM asset_names n JOIN assets a ON a.hash = n.asset_hash \
                 WHERE a.hash IN (SELECT asset_hash FROM tags WHERE tag = ?1) ORDER BY n.name, a.hash"
            }
            None => {
                "SELECT a.hash, a.style_card_hash, n.name, a.kind, a.width, a.height, a.saved_at FROM asset_names n JOIN assets a ON a.hash = n.asset_hash \
                 ORDER BY n.name, a.hash"
            }
        };
        let mut stmt = self.conn.prepare(sql)?;
        let mut summaries = match &filter.tag {
            Some(tag) => stmt
                .query_map(params![tag], Self::summary_row)?
                .collect::<Result<Vec<_>, _>>()?,
            None => stmt
                .query_map([], Self::summary_row)?
                .collect::<Result<Vec<_>, _>>()?,
        };
        for summary in &mut summaries {
            summary.tags = self.tags_for(&summary.hash)?;
        }
        summaries.sort_by(|a, b| {
            natural_cmp(&a.name, &b.name)
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.hash.cmp(&b.hash))
        });
        Ok(summaries)
    }

    pub fn asset_summary(&self, hash: &str) -> Result<AssetSummary, StoreError> {
        let row = self
            .conn
            .query_row(
                "SELECT hash, style_card_hash, name, kind, width, height, saved_at FROM assets \
                 WHERE hash = ?1",
                params![hash],
                Self::summary_row,
            )
            .optional()?;
        let Some(mut summary) = row else {
            return Err(StoreError::NotFound(format!("no asset {hash}")));
        };
        summary.tags = self.tags_for(hash)?;
        Ok(summary)
    }

    pub fn tag(&self, hash: &str, tag: &str) -> Result<(), StoreError> {
        let exists = self
            .conn
            .query_row(
                "SELECT 1 FROM assets WHERE hash = ?1",
                params![hash],
                |_| Ok(()),
            )
            .optional()?;
        if exists.is_none() {
            return Err(StoreError::NotFound(format!("no asset {hash}")));
        }
        self.conn.execute(
            "INSERT OR IGNORE INTO tags(asset_hash, tag) VALUES (?1, ?2)",
            params![hash, tag],
        )?;
        Ok(())
    }

    pub fn gc(&self) -> Result<GcReport, StoreError> {
        self.gc_with_grace(Duration::from_secs(3600))
    }

    pub fn gc_with_grace(&self, grace: Duration) -> Result<GcReport, StoreError> {
        let tx = rusqlite::Transaction::new_unchecked(
            &self.conn,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        let referenced: HashSet<String> = {
            let mut stmt = tx.prepare("SELECT DISTINCT blob_hash FROM assets")?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
            rows.collect::<Result<HashSet<_>, _>>()?
        };
        let mut report = GcReport {
            removed: 0,
            kept: 0,
        };
        for entry in std::fs::read_dir(self.blob_dir())? {
            let entry = entry?;
            if !entry.file_type()?.is_file() {
                continue;
            }
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if !is_blob_hash_name(&name) {
                continue;
            }
            if referenced.contains(&name) {
                report.kept += 1;
            } else {
                let modified = entry.metadata()?.modified()?;
                let age = SystemTime::now()
                    .duration_since(modified)
                    .unwrap_or_default();
                if age < grace {
                    report.kept += 1;
                } else {
                    std::fs::remove_file(entry.path())?;
                    report.removed += 1;
                }
            }
        }
        tx.commit()?;
        Ok(report)
    }

    pub fn resolve_card(&self, prefix: &str) -> Result<String, StoreError> {
        self.resolve_prefix("style_cards", prefix)
    }

    pub fn resolve_asset(&self, prefix: &str) -> Result<String, StoreError> {
        self.resolve_prefix("assets", prefix)
    }

    fn resolve_prefix(&self, table: &str, prefix: &str) -> Result<String, StoreError> {
        if !is_hex_prefix(prefix) {
            return Err(StoreError::Invalid(
                "hash prefix must be at least 8 hex characters".into(),
            ));
        }
        let prefix = prefix.to_ascii_lowercase();
        let sql = format!("SELECT hash FROM {table} WHERE hash LIKE ?1||'%'");
        let mut stmt = self.conn.prepare(&sql)?;
        let matches = stmt
            .query_map(params![prefix], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        match matches.len() {
            0 => Err(StoreError::NotFound(format!(
                "no match for hash prefix {prefix}"
            ))),
            1 => Ok(matches.into_iter().next().unwrap_or_default()),
            n => Err(StoreError::Invalid(format!(
                "ambiguous hash prefix {prefix}: {n} matches"
            ))),
        }
    }

    fn blob_dir(&self) -> PathBuf {
        self.root.join(".conjure").join("blobs")
    }

    fn blob_path(&self, blob_hash: &str) -> PathBuf {
        self.blob_dir().join(blob_hash)
    }
}

#[cfg(test)]
mod tests {
    use conjure_core::{Dimensions, Grid, Outline, PaletteColor, Shading, Style};

    use super::*;

    struct TempRoot(PathBuf);

    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn temp_root(label: &str) -> TempRoot {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|since| since.as_nanos())
            .unwrap_or(0);
        TempRoot(std::env::temp_dir().join(format!(
            "conjure-store-test-{}-{nanos}-{label}",
            std::process::id()
        )))
    }

    fn test_card() -> StyleCard {
        StyleCard {
            id: "card-1".into(),
            name: "card one".into(),
            palette: vec![
                PaletteColor {
                    name: "a".into(),
                    hex: "#000000".into(),
                },
                PaletteColor {
                    name: "b".into(),
                    hex: "#111111".into(),
                },
                PaletteColor {
                    name: "c".into(),
                    hex: "#222222".into(),
                },
                PaletteColor {
                    name: "d".into(),
                    hex: "#333333".into(),
                },
            ],
            grid: Grid {
                tile_size: Dimensions { w: 16, h: 16 },
                unit_scale: 1,
            },
            style: Style {
                outline: Outline::None,
                outline_color: "#000000".into(),
                shading: Shading::Flat,
                proportions: "1:1".into(),
                era: "modern".into(),
                theme: "pixel".into(),
                notes: None,
            },
            swaps: Default::default(),
        }
    }

    fn sprite_request(width: u32, height: u32) -> AssetRequest {
        AssetRequest {
            name: "hero".into(),
            prompt: None,
            kind: AssetKind::Sprite {
                size: Dimensions {
                    w: width,
                    h: height,
                },
            },
            style_card: test_card(),
        }
    }

    fn tileset_request(count: usize) -> AssetRequest {
        AssetRequest {
            name: "floor".into(),
            prompt: None,
            kind: AssetKind::Tileset {
                tile_size: Dimensions { w: 2, h: 2 },
                count,
                autotile: None,
            },
            style_card: test_card(),
        }
    }

    fn asset(width: u32, height: u32, pixels: Vec<u8>) -> Asset {
        Asset {
            style_card_id: "card-1".into(),
            width,
            height,
            pixels,
        }
    }

    fn tiles(count: usize) -> Vec<Asset> {
        (0..count).map(|i| asset(2, 2, vec![i as u8; 4])).collect()
    }

    fn blob_count(root: &Path) -> usize {
        std::fs::read_dir(root.join(".conjure").join("blobs"))
            .map(|entries| entries.count())
            .unwrap_or(0)
    }

    #[test]
    fn create_builds_schema_and_enforces_foreign_keys() {
        let root = temp_root("schema");
        let store = Store::create(&root.0).unwrap();

        let mut stmt = store
            .conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
            .unwrap();
        let tables: Vec<String> = stmt
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        for table in ["assets", "style_cards", "tags"] {
            assert!(
                tables.iter().any(|name| name == table),
                "missing table {table}"
            );
        }

        let foreign_keys: i64 = store
            .conn
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .unwrap();
        assert_eq!(foreign_keys, 1);

        let bad_insert = store.conn.execute(
            "INSERT INTO assets(hash, style_card_hash, name, kind, width, height, blob_hash, saved_at) \
             VALUES ('deadbeef', 'unknown-card', 'x', 'sprite', 1, 1, 'deadbeef', 0)",
            [],
        );
        assert!(bad_insert.is_err());
    }

    #[test]
    fn failed_verification_writes_nothing() {
        let root = temp_root("verify-fail");
        let store = Store::create(&root.0).unwrap();
        let request = tileset_request(3);
        let one_tile = tiles(1);

        let err = store.save_assets(&request, &one_tile).unwrap_err();
        let StoreError::Verify(report) = err else {
            panic!("expected a verification failure");
        };
        assert!(!report.0.passed);

        let assets: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM assets", [], |row| row.get(0))
            .unwrap();
        assert_eq!(assets, 0);
        assert_eq!(blob_count(&root.0), 0);
    }

    #[test]
    fn resaving_leaves_rows_and_blobs_untouched() {
        let root = temp_root("resave");
        let store = Store::create(&root.0).unwrap();
        let request = sprite_request(2, 2);
        let assets = vec![asset(2, 2, vec![0, 1, 1, 0])];

        let hashes = store.save_assets(&request, &assets).unwrap();
        let card_saved_at: i64 = store
            .conn
            .query_row("SELECT saved_at FROM style_cards", [], |row| row.get(0))
            .unwrap();
        let asset_saved_at: i64 = store
            .conn
            .query_row("SELECT saved_at FROM assets", [], |row| row.get(0))
            .unwrap();

        let resaved = store.save_assets(&request, &assets).unwrap();
        assert_eq!(resaved, hashes);
        assert_eq!(blob_count(&root.0), 1);

        let card_saved_again: i64 = store
            .conn
            .query_row("SELECT saved_at FROM style_cards", [], |row| row.get(0))
            .unwrap();
        assert_eq!(card_saved_again, card_saved_at);
        let asset_saved_again: i64 = store
            .conn
            .query_row("SELECT saved_at FROM assets", [], |row| row.get(0))
            .unwrap();
        assert_eq!(asset_saved_again, asset_saved_at);
    }

    #[test]
    fn saved_cards_and_assets_round_trip() {
        let root = temp_root("roundtrip");
        let store = Store::create(&root.0).unwrap();
        let card = test_card();
        let hash = store.save_card(&card).unwrap();
        let request = sprite_request(2, 2);
        let original = asset(2, 2, vec![0, 1, 1, 0]);
        let hashes = store
            .save_assets(&request, std::slice::from_ref(&original))
            .unwrap();

        assert_eq!(store.load_card(&hash).unwrap(), card);
        assert_eq!(store.load_asset(&hashes[0]).unwrap(), original);
    }

    #[test]
    fn identical_pixels_at_different_dimensions_share_one_blob() {
        let root = temp_root("shared-blob");
        let store = Store::create(&root.0).unwrap();
        let pixels = vec![0, 1, 1, 0];

        let first = store
            .save_assets(&sprite_request(2, 2), &[asset(2, 2, pixels.clone())])
            .unwrap();
        let second = store
            .save_assets(&sprite_request(4, 1), &[asset(4, 1, pixels.clone())])
            .unwrap();
        assert_ne!(first[0], second[0]);

        let assets: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM assets", [], |row| row.get(0))
            .unwrap();
        assert_eq!(assets, 2);
        assert_eq!(blob_count(&root.0), 1);
    }

    #[test]
    fn flipped_blob_byte_is_reported_as_corrupt() {
        let root = temp_root("corrupt-blob");
        let store = Store::create(&root.0).unwrap();
        let pixels = vec![0, 1, 1, 0];
        let hashes = store
            .save_assets(&sprite_request(2, 2), &[asset(2, 2, pixels.clone())])
            .unwrap();

        let mut flipped = pixels.clone();
        flipped[0] = 3;
        let blob_path = root
            .0
            .join(".conjure")
            .join("blobs")
            .join(blob_hash(&pixels));
        std::fs::write(blob_path, flipped.as_slice()).unwrap();

        let err = store.load_asset(&hashes[0]).unwrap_err();
        let StoreError::Corrupt {
            expected, actual, ..
        } = err
        else {
            panic!("expected a corrupt blob report");
        };
        assert_eq!(expected, hashes[0]);
        assert_eq!(actual, asset_hash("card-1", 2, 2, &flipped));
    }

    #[test]
    fn gc_removes_only_unreferenced_blobs() {
        let root = temp_root("gc");
        let store = Store::create(&root.0).unwrap();
        let pixels = vec![0, 1, 1, 0];
        store
            .save_assets(&sprite_request(2, 2), &[asset(2, 2, pixels.clone())])
            .unwrap();

        let blobs = root.0.join(".conjure").join("blobs");
        std::fs::write(blobs.join("b".repeat(64)), b"junk").unwrap();
        std::fs::write(blobs.join("c".repeat(64)), b"junk").unwrap();

        let report = store.gc_with_grace(Duration::ZERO).unwrap();
        assert_eq!(report.removed, 2);
        assert_eq!(report.kept, 1);
        assert_eq!(blob_count(&root.0), 1);
    }

    #[test]
    fn busy_timeout_is_set_on_open() {
        let root = temp_root("busy-timeout");
        Store::create(&root.0).unwrap();
        let store = Store::open(&root.0).unwrap();
        let timeout: i64 = store
            .conn
            .query_row("PRAGMA busy_timeout", [], |row| row.get(0))
            .unwrap();
        assert_eq!(timeout, 5000);
    }

    #[test]
    fn save_repairs_truncated_existing_blob() {
        let root = temp_root("repair-truncated-blob");
        let store = Store::create(&root.0).unwrap();
        let request = sprite_request(2, 2);
        let pixels = vec![0, 1, 1, 0];
        let original = asset(2, 2, pixels.clone());
        let hashes = store
            .save_assets(&request, std::slice::from_ref(&original))
            .unwrap();

        let blob_path = root
            .0
            .join(".conjure")
            .join("blobs")
            .join(blob_hash(&pixels));
        std::fs::write(&blob_path, b"x").unwrap();

        store
            .save_assets(&request, std::slice::from_ref(&original))
            .unwrap();
        assert_eq!(store.load_asset(&hashes[0]).unwrap(), original);
    }

    #[test]
    fn save_leaves_no_temp_files() {
        let root = temp_root("no-temp-files");
        let store = Store::create(&root.0).unwrap();
        store
            .save_assets(&sprite_request(2, 2), &[asset(2, 2, vec![0, 1, 1, 0])])
            .unwrap();

        let blobs = root.0.join(".conjure").join("blobs");
        let temp_files = std::fs::read_dir(&blobs)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .count();
        assert_eq!(temp_files, 0);
    }

    #[test]
    fn gc_skips_non_hex_names_and_young_blobs() {
        let root = temp_root("gc-skips");
        let store = Store::create(&root.0).unwrap();
        let young_orphan = "a".repeat(64);
        let blobs = root.0.join(".conjure").join("blobs");
        std::fs::write(blobs.join(&young_orphan), b"orphan").unwrap();
        std::fs::write(blobs.join("note.tmp"), b"note").unwrap();

        let report = store.gc().unwrap();
        assert_eq!(report.removed, 0);
        assert!(blobs.join(&young_orphan).exists());
        assert!(blobs.join("note.tmp").exists());
    }

    #[test]
    fn save_concurrent_same_asset_succeeds() {
        let root = temp_root("concurrent-save");
        Store::create(&root.0).unwrap();
        let request = sprite_request(2, 2);
        let pixels = vec![0, 1, 1, 0];
        let original = asset(2, 2, pixels.clone());

        std::thread::scope(|scope| {
            for _ in 0..8 {
                let root = &root.0;
                let request = &request;
                let original = &original;
                scope.spawn(move || {
                    let store = Store::open(root).unwrap();
                    store
                        .save_assets(request, std::slice::from_ref(original))
                        .unwrap();
                });
            }
        });

        let hash = asset_hash(&request.style_card.id, 2, 2, &pixels);
        let store = Store::open(&root.0).unwrap();
        assert_eq!(store.load_asset(&hash).unwrap(), original);
    }

    #[test]
    fn gc_and_save_do_not_lose_referenced_blobs() {
        for i in 0..20 {
            let root = temp_root(&format!("gc-save-race-{i}"));
            Store::create(&root.0).unwrap();
            let request = sprite_request(2, 2);
            let pixels = vec![0, 1, 1, 0];
            let original = asset(2, 2, pixels.clone());
            let hash = asset_hash(&request.style_card.id, 2, 2, &pixels);

            let (save_outcome, gc_outcome) = std::thread::scope(|scope| {
                let saver = {
                    let root = &root.0;
                    let request = &request;
                    let original = &original;
                    scope.spawn(move || {
                        let store = Store::open(root).unwrap();
                        store.save_assets(request, std::slice::from_ref(original))
                    })
                };
                let cleaner = {
                    let root = &root.0;
                    scope.spawn(move || {
                        let store = Store::open(root).unwrap();
                        store.gc_with_grace(Duration::ZERO)
                    })
                };
                (saver.join().unwrap(), cleaner.join().unwrap())
            });
            save_outcome.unwrap();
            gc_outcome.unwrap();

            let store = Store::open(&root.0).unwrap();
            assert_eq!(store.load_asset(&hash).unwrap(), original);
        }
    }

    #[test]
    fn resolve_rejects_short_unknown_and_ambiguous_prefixes() {
        let root = temp_root("resolve");
        let store = Store::create(&root.0).unwrap();

        let short = store.resolve_asset("1234567").unwrap_err();
        assert!(
            matches!(short, StoreError::Invalid(msg) if msg == "hash prefix must be at least 8 hex characters")
        );
        let unknown = store.resolve_asset("12341234").unwrap_err();
        assert!(
            matches!(unknown, StoreError::NotFound(msg) if msg == "no match for hash prefix 12341234")
        );

        let card_row_hash = "f".repeat(64);
        store
            .conn
            .execute(
                "INSERT INTO style_cards(hash, id, name, json, saved_at) VALUES (?1, 'x', 'x', '{}', 0)",
                params![card_row_hash],
            )
            .unwrap();
        let ambiguous_first = "a".repeat(64);
        let ambiguous_second = format!("{}b", "a".repeat(63));
        for hash in [&ambiguous_first, &ambiguous_second] {
            store
                .conn
                .execute(
                    "INSERT INTO assets(hash, style_card_hash, name, kind, width, height, blob_hash, saved_at) \
                     VALUES (?1, ?2, 'x', 'sprite', 1, 1, 'x', 0)",
                    params![hash, card_row_hash],
                )
                .unwrap();
        }

        let ambiguous = store.resolve_asset("aaaaaaaa").unwrap_err();
        assert!(matches!(ambiguous, StoreError::Invalid(msg) if msg.contains("ambiguous")));
        assert_eq!(
            store.resolve_asset(&ambiguous_first).unwrap(),
            ambiguous_first
        );
        assert_eq!(
            store
                .resolve_asset(&ambiguous_first.to_ascii_uppercase())
                .unwrap(),
            ambiguous_first
        );
        assert_eq!(store.resolve_card(&card_row_hash).unwrap(), card_row_hash);
    }

    #[test]
    fn mismatched_style_card_id_writes_nothing() {
        let root = temp_root("wrong-card-id");
        let store = Store::create(&root.0).unwrap();
        let mut stray = asset(2, 2, vec![0, 1, 1, 0]);
        stray.style_card_id = "other-card".into();

        let err = store
            .save_assets(&sprite_request(2, 2), &[stray])
            .unwrap_err();
        assert!(matches!(err, StoreError::Invalid(msg) if msg.contains("references style card")));

        let assets: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM assets", [], |row| row.get(0))
            .unwrap();
        assert_eq!(assets, 0);
        let cards: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM style_cards", [], |row| row.get(0))
            .unwrap();
        assert_eq!(cards, 0);
        assert_eq!(blob_count(&root.0), 0);
    }

    #[test]
    fn tileset_rows_get_indexed_names_and_tile_kind() {
        let root = temp_root("tileset-names");
        let store = Store::create(&root.0).unwrap();
        let hashes = store.save_assets(&tileset_request(3), &tiles(3)).unwrap();

        let summaries = store.list_assets(&ListFilter { tag: None }).unwrap();
        assert_eq!(summaries.len(), 3);
        let names: Vec<&str> = summaries.iter().map(|s| s.name.as_str()).collect();
        for name in ["floor#0", "floor#1", "floor#2"] {
            assert!(names.contains(&name));
        }
        for summary in &summaries {
            assert_eq!(summary.kind, "tile");
            assert_eq!(store.asset_summary(&summary.hash).unwrap().kind, "tile");
        }
        assert_eq!(hashes.len(), 3);
    }

    #[test]
    fn sprite_row_gets_request_name_and_sprite_kind() {
        let root = temp_root("sprite-name");
        let store = Store::create(&root.0).unwrap();
        let hashes = store
            .save_assets(&sprite_request(2, 2), &[asset(2, 2, vec![0, 1, 1, 0])])
            .unwrap();

        let summary = store.asset_summary(&hashes[0]).unwrap();
        assert_eq!(summary.name, "hero");
        assert_eq!(summary.kind, "sprite");
    }

    #[test]
    fn stores_in_separate_roots_are_isolated() {
        let root_a = temp_root("iso-a");
        let root_b = temp_root("iso-b");
        let store_a = Store::create(&root_a.0).unwrap();
        let store_b = Store::create(&root_b.0).unwrap();
        let hashes = store_a
            .save_assets(&sprite_request(2, 2), &[asset(2, 2, vec![0, 1, 1, 0])])
            .unwrap();

        assert!(
            store_b
                .list_assets(&ListFilter { tag: None })
                .unwrap()
                .is_empty()
        );
        assert!(
            matches!(store_b.load_asset(&hashes[0]), Err(StoreError::NotFound(msg)) if msg == format!("no asset {}", hashes[0]))
        );
    }

    #[test]
    fn tampered_card_json_is_corrupt_and_unknown_asset_not_found() {
        let root = temp_root("tamper-json");
        let store = Store::create(&root.0).unwrap();
        let hash = store.save_card(&test_card()).unwrap();

        let mut other = test_card();
        other.id = "card-2".into();
        let tampered_json = serde_json::to_string(&other).unwrap();
        store
            .conn
            .execute(
                "UPDATE style_cards SET json = ?1 WHERE hash = ?2",
                params![tampered_json, hash],
            )
            .unwrap();

        assert!(matches!(
            store.load_card(&hash),
            Err(StoreError::Corrupt { .. })
        ));

        let unknown = "1234567890abcdef".repeat(4);
        assert!(
            matches!(store.load_asset(&unknown), Err(StoreError::NotFound(msg)) if msg == format!("no asset {unknown}"))
        );
    }

    #[test]
    fn tags_filter_assets_and_survive_repeats() {
        let root = temp_root("tags");
        let store = Store::create(&root.0).unwrap();
        let first = store
            .save_assets(&sprite_request(2, 2), &[asset(2, 2, vec![0, 1, 1, 0])])
            .unwrap();
        let mut second_request = sprite_request(2, 2);
        second_request.name = "sidekick".into();
        let second = store
            .save_assets(&second_request, &[asset(2, 2, vec![1, 0, 0, 1])])
            .unwrap();

        let missing = store.tag("ffffffff", "favorite").unwrap_err();
        assert!(matches!(missing, StoreError::NotFound(msg) if msg == "no asset ffffffff"));

        store.tag(&first[0], "favorite").unwrap();
        store.tag(&first[0], "favorite").unwrap();

        let tagged = store
            .list_assets(&ListFilter {
                tag: Some("favorite".into()),
            })
            .unwrap();
        assert_eq!(tagged.len(), 1);
        assert_eq!(tagged[0].hash, first[0]);

        let summary = store.asset_summary(&first[0]).unwrap();
        assert_eq!(summary.tags, vec!["favorite".to_string()]);

        let all = store.list_assets(&ListFilter { tag: None }).unwrap();
        assert_eq!(all.len(), 2);
        assert!(all.iter().any(|s| s.hash == second[0]));
    }

    #[test]
    fn keeps_both_names_for_identical_content() {
        let root = temp_root("keeps-both-names");
        let store = Store::create(&root.0).unwrap();
        let pixels = vec![0, 1, 1, 0];
        let coin = AssetRequest {
            name: "coin".into(),
            ..sprite_request(2, 2)
        };
        let sprite_hashes = store
            .save_assets(&coin, &[asset(2, 2, pixels.clone())])
            .unwrap();
        let floor_hashes = store
            .save_assets(
                &tileset_request(2),
                &[asset(2, 2, pixels.clone()), asset(2, 2, pixels.clone())],
            )
            .unwrap();
        assert_eq!(floor_hashes[0], sprite_hashes[0]);
        assert_eq!(floor_hashes[1], sprite_hashes[0]);

        let rows = store.list_assets(&ListFilter { tag: None }).unwrap();
        assert_eq!(rows.len(), 3);
        let names: Vec<&str> = rows.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["coin", "floor#0", "floor#1"]);
        assert!(rows.iter().all(|s| s.hash == sprite_hashes[0]));
    }

    #[test]
    fn resave_under_new_name_adds_only_a_name_row() {
        let root = temp_root("new-name-row");
        let store = Store::create(&root.0).unwrap();
        let pixels = vec![0, 1, 1, 0];
        let coin = AssetRequest {
            name: "coin".into(),
            ..sprite_request(2, 2)
        };
        let first = store
            .save_assets(&coin, &[asset(2, 2, pixels.clone())])
            .unwrap();
        let second = store
            .save_assets(&sprite_request(2, 2), &[asset(2, 2, pixels.clone())])
            .unwrap();
        assert_eq!(first, second);

        let rows = store.list_assets(&ListFilter { tag: None }).unwrap();
        let names: Vec<&str> = rows.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["coin", "hero"]);
        assert!(rows.iter().all(|s| s.hash == first[0]));
        assert_eq!(blob_count(&root.0), 1);

        let assets: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM assets", [], |row| row.get(0))
            .unwrap();
        assert_eq!(assets, 1);
    }

    #[test]
    fn migration_backfills_asset_names() {
        use std::os::unix::fs::PermissionsExt;

        let root = temp_root("migrate-names");
        let store = Store::create(&root.0).unwrap();
        let coin = AssetRequest {
            name: "coin".into(),
            ..sprite_request(2, 2)
        };
        store
            .save_assets(&coin, &[asset(2, 2, vec![0, 1, 1, 0])])
            .unwrap();
        store.conn.execute("DROP TABLE asset_names", []).unwrap();
        drop(store);

        let store = Store::open(&root.0).unwrap();
        let count: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM asset_names", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
        let name: String = store
            .conn
            .query_row("SELECT name FROM asset_names", [], |row| row.get(0))
            .unwrap();
        assert_eq!(name, "coin");

        let db_path = root.0.join(".conjure").join("conjure.sqlite");
        std::fs::set_permissions(&db_path, std::fs::Permissions::from_mode(0o444)).unwrap();
        let readonly_store = Store::open(&root.0).unwrap();
        readonly_store
            .list_assets(&ListFilter { tag: None })
            .unwrap();
        std::fs::set_permissions(&db_path, std::fs::Permissions::from_mode(0o644)).unwrap();
    }

    #[test]
    fn resave_same_name_leaves_name_rows_unchanged() {
        let root = temp_root("same-name-resave");
        let store = Store::create(&root.0).unwrap();
        let coin = AssetRequest {
            name: "coin".into(),
            ..sprite_request(2, 2)
        };
        let pixels = vec![0, 1, 1, 0];
        store
            .save_assets(&coin, &[asset(2, 2, pixels.clone())])
            .unwrap();
        let name_rows: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM asset_names", [], |row| row.get(0))
            .unwrap();
        let saved_at: i64 = store
            .conn
            .query_row("SELECT saved_at FROM assets", [], |row| row.get(0))
            .unwrap();

        store
            .save_assets(&coin, &[asset(2, 2, pixels.clone())])
            .unwrap();
        let name_rows_again: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM asset_names", [], |row| row.get(0))
            .unwrap();
        assert_eq!(name_rows_again, name_rows);
        let saved_at_again: i64 = store
            .conn
            .query_row("SELECT saved_at FROM assets", [], |row| row.get(0))
            .unwrap();
        assert_eq!(saved_at_again, saved_at);
    }

    #[test]
    fn tag_filter_returns_every_name_row() {
        let root = temp_root("tag-name-rows");
        let store = Store::create(&root.0).unwrap();
        let pixels = vec![0, 1, 1, 0];
        let coin = AssetRequest {
            name: "coin".into(),
            ..sprite_request(2, 2)
        };
        let first = store
            .save_assets(&coin, &[asset(2, 2, pixels.clone())])
            .unwrap();
        store
            .save_assets(&sprite_request(2, 2), &[asset(2, 2, pixels.clone())])
            .unwrap();
        store.tag(&first[0], "keep").unwrap();

        let tagged = store
            .list_assets(&ListFilter {
                tag: Some("keep".into()),
            })
            .unwrap();
        assert_eq!(tagged.len(), 2);
        assert!(tagged.iter().all(|s| s.hash == first[0]));
    }
}
