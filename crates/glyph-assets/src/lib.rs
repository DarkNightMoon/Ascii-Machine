//! Asset library: SQLite index of imported images, videos, generated images
//! and exports, with favorites, recents, collections, tags, thumbnails and
//! search/filter/sort. Files are content-addressed under `<root>/blobs`.

use glyph_core::{codes, Bitmap, GlyphError, GlyphResult};
use glyph_media::image_io;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const SCHEMA_VERSION: i64 = 1;
pub const THUMB_MAX: u32 = 320;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AssetKind {
    Image,
    Video,
    Generated,
    Export,
    Font,
}

impl AssetKind {
    pub fn id(self) -> &'static str {
        match self {
            AssetKind::Image => "image",
            AssetKind::Video => "video",
            AssetKind::Generated => "generated",
            AssetKind::Export => "export",
            AssetKind::Font => "font",
        }
    }
    pub fn from_id(s: &str) -> AssetKind {
        match s {
            "video" => AssetKind::Video,
            "generated" => AssetKind::Generated,
            "export" => AssetKind::Export,
            "font" => AssetKind::Font,
            _ => AssetKind::Image,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asset {
    pub id: i64,
    pub hash: String,
    pub name: String,
    pub kind: AssetKind,
    pub path: String,
    pub thumb: Option<String>,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
    pub created_ms: i64,
    pub modified_ms: i64,
    pub favorite: bool,
    pub rating: u8,
    pub last_used_ms: i64,
    pub use_count: u32,
    pub tags: Vec<String>,
    pub metadata: serde_json::Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sort {
    Newest,
    Oldest,
    Name,
    Size,
    MostUsed,
    LastUsed,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Filter {
    pub kind: Option<AssetKind>,
    pub favorite_only: bool,
    pub collection: Option<i64>,
    pub query: String,
    pub tag: Option<String>,
    pub min_rating: u8,
    pub sort: Option<Sort>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    pub id: i64,
    pub name: String,
    pub created_ms: i64,
    pub count: u32,
}

pub struct AssetStore {
    conn: Connection,
    pub root: PathBuf,
}

fn err(e: rusqlite::Error) -> GlyphError {
    GlyphError::new(codes::STORAGE_ERROR, format!("asset database: {e}"))
}

fn io_err(e: impl std::fmt::Display) -> GlyphError {
    GlyphError::new(codes::IO_ERROR, e.to_string())
}

/// Stable 128-bit content hash (two independent FNV-1a passes).
pub fn content_hash(bytes: &[u8]) -> String {
    let mut a = 0xcbf29ce484222325u64;
    let mut b = 0x84222325cbf29ce4u64;
    for (i, &x) in bytes.iter().enumerate() {
        a ^= x as u64;
        a = a.wrapping_mul(0x100000001b3);
        b = b
            .wrapping_mul(0x9e3779b97f4a7c15)
            .wrapping_add(x as u64 ^ i as u64);
    }
    format!("{a:016x}{b:016x}")
}

impl AssetStore {
    /// Open (creating if needed) the store under `root`, with the SQLite file
    /// at `<root>/assets.db` and blobs under `<root>/blobs`.
    pub fn open(root: &Path) -> GlyphResult<Self> {
        std::fs::create_dir_all(root.join("blobs")).map_err(io_err)?;
        std::fs::create_dir_all(root.join("thumbs")).map_err(io_err)?;
        let conn = Connection::open(root.join("assets.db")).map_err(err)?;
        let s = Self {
            conn,
            root: root.to_path_buf(),
        };
        s.migrate()?;
        Ok(s)
    }

    pub fn open_in_memory(root: &Path) -> GlyphResult<Self> {
        let conn = Connection::open_in_memory().map_err(err)?;
        let s = Self {
            conn,
            root: root.to_path_buf(),
        };
        s.migrate()?;
        Ok(s)
    }

    fn migrate(&self) -> GlyphResult<()> {
        let v: i64 = self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(err)?;
        if v == SCHEMA_VERSION {
            return Ok(());
        }
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS assets (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    hash TEXT NOT NULL UNIQUE,
                    name TEXT NOT NULL,
                    kind TEXT NOT NULL,
                    path TEXT NOT NULL,
                    thumb TEXT,
                    width INTEGER NOT NULL DEFAULT 0,
                    height INTEGER NOT NULL DEFAULT 0,
                    bytes INTEGER NOT NULL DEFAULT 0,
                    created_ms INTEGER NOT NULL,
                    modified_ms INTEGER NOT NULL,
                    favorite INTEGER NOT NULL DEFAULT 0,
                    rating INTEGER NOT NULL DEFAULT 0,
                    last_used_ms INTEGER NOT NULL DEFAULT 0,
                    use_count INTEGER NOT NULL DEFAULT 0,
                    tags TEXT NOT NULL DEFAULT '[]',
                    metadata TEXT NOT NULL DEFAULT '{}'
                );
                CREATE TABLE IF NOT EXISTS collections (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL UNIQUE,
                    created_ms INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS collection_assets (
                    collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
                    asset_id INTEGER NOT NULL REFERENCES assets(id) ON DELETE CASCADE,
                    PRIMARY KEY (collection_id, asset_id)
                );
                CREATE INDEX IF NOT EXISTS idx_assets_kind ON assets(kind);
                CREATE INDEX IF NOT EXISTS idx_assets_last_used ON assets(last_used_ms);
                CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                PRAGMA foreign_keys = ON;",
            )
            .map_err(err)?;
        self.conn
            .execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION}"))
            .map_err(err)?;
        Ok(())
    }

    fn row_to_asset(row: &rusqlite::Row<'_>) -> rusqlite::Result<Asset> {
        let tags: String = row.get(15)?;
        let meta: String = row.get(16)?;
        Ok(Asset {
            id: row.get(0)?,
            hash: row.get(1)?,
            name: row.get(2)?,
            kind: AssetKind::from_id(&row.get::<_, String>(3)?),
            path: row.get(4)?,
            thumb: row.get(5)?,
            width: row.get(6)?,
            height: row.get(7)?,
            bytes: row.get::<_, i64>(8)? as u64,
            created_ms: row.get(9)?,
            modified_ms: row.get(10)?,
            favorite: row.get::<_, i64>(11)? != 0,
            rating: row.get::<_, i64>(12)?.clamp(0, 5) as u8,
            last_used_ms: row.get(13)?,
            use_count: row.get::<_, i64>(14)? as u32,
            tags: serde_json::from_str(&tags).unwrap_or_default(),
            metadata: serde_json::from_str(&meta).unwrap_or(serde_json::Value::Null),
        })
    }

    fn asset_by_hash(&self, hash: &str) -> GlyphResult<Option<Asset>> {
        let mut st = self.conn.prepare("SELECT id,hash,name,kind,path,thumb,width,height,bytes,created_ms,modified_ms,favorite,rating,last_used_ms,use_count,tags,metadata FROM assets WHERE hash = ?1").map_err(err)?;
        let a = st
            .query_row(params![hash], Self::row_to_asset)
            .optional()
            .map_err(err)?;
        Ok(a)
    }

    /// Import bytes into the content-addressed store. Duplicate content
    /// returns the existing asset (its name and kind are kept).
    pub fn import_bytes(
        &self,
        name: &str,
        kind: AssetKind,
        bytes: &[u8],
        now_ms: i64,
        metadata: serde_json::Value,
    ) -> GlyphResult<Asset> {
        let hash = content_hash(bytes);
        if let Some(a) = self.asset_by_hash(&hash)? {
            return Ok(a);
        }
        let blob = self.root.join("blobs").join(&hash);
        if !blob.exists() {
            std::fs::write(&blob, bytes).map_err(io_err)?;
        }
        let (mut width, mut height) = (0u32, 0u32);
        if matches!(
            kind,
            AssetKind::Image | AssetKind::Export | AssetKind::Generated
        ) {
            if let Ok(info) = image_io::decode_image(bytes) {
                width = info.bitmap.width;
                height = info.bitmap.height;
            }
        } else if let Some(w) = metadata.get("width").and_then(|v| v.as_u64()) {
            width = w as u32;
        }
        if let Some(h) = metadata.get("height").and_then(|v| v.as_u64()) {
            if height == 0 {
                height = h as u32;
            }
        }
        self.conn
            .execute(
                "INSERT INTO assets (hash,name,kind,path,width,height,bytes,created_ms,modified_ms,metadata) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8,?9)",
                params![hash, name, kind.id(), blob.to_string_lossy(), width, height, bytes.len() as i64, now_ms, metadata.to_string()],
            )
            .map_err(err)?;
        Ok(self.asset_by_hash(&hash)?.unwrap())
    }

    /// Import an image or video file from disk (copied into the store).
    pub fn import_file(&self, path: &Path, kind: AssetKind, now_ms: i64) -> GlyphResult<Asset> {
        let bytes = std::fs::read(path).map_err(io_err)?;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file")
            .to_string();
        let meta = if kind == AssetKind::Video {
            glyph_media::video::probe(path).map(|v| serde_json::json!({ "width": v.width, "height": v.height, "duration": v.duration, "fps": v.fps, "codec": v.video_codec })).unwrap_or(serde_json::json!({}))
        } else {
            serde_json::json!({})
        };
        self.import_bytes(&name, kind, &bytes, now_ms, meta)
    }

    /// Render and save a thumbnail (PNG under `<root>/thumbs`), returning its path.
    pub fn save_thumbnail(&self, hash: &str, bmp: &Bitmap) -> GlyphResult<String> {
        let long = bmp.width.max(bmp.height).max(1);
        let scale = (THUMB_MAX as f32 / long as f32).min(1.0);
        let w = ((bmp.width as f32 * scale).round() as u32).max(1);
        let h = ((bmp.height as f32 * scale).round() as u32).max(1);
        let mut small = Bitmap::new(w, h, [0, 0, 0, 0]);
        for y in 0..h {
            for x in 0..w {
                small.set(
                    x as i32,
                    y as i32,
                    bmp.get_clamped(
                        ((x as f32 + 0.5) * bmp.width as f32 / w as f32) as i32,
                        ((y as f32 + 0.5) * bmp.height as f32 / h as f32) as i32,
                    ),
                );
            }
        }
        let bytes = image_io::encode_png(&small, None)?;
        let p = self.root.join("thumbs").join(format!("{hash}.png"));
        std::fs::write(&p, bytes).map_err(io_err)?;
        let ps = p.to_string_lossy().to_string();
        self.conn
            .execute(
                "UPDATE assets SET thumb = ?1 WHERE hash = ?2",
                params![ps, hash],
            )
            .map_err(err)?;
        Ok(ps)
    }

    pub fn get(&self, id: i64) -> GlyphResult<Option<Asset>> {
        let mut st = self.conn.prepare("SELECT id,hash,name,kind,path,thumb,width,height,bytes,created_ms,modified_ms,favorite,rating,last_used_ms,use_count,tags,metadata FROM assets WHERE id = ?1").map_err(err)?;
        st.query_row(params![id], Self::row_to_asset)
            .optional()
            .map_err(err)
    }

    pub fn remove(&self, id: i64) -> GlyphResult<bool> {
        let Some(a) = self.get(id)? else {
            return Ok(false);
        };
        self.conn
            .execute("DELETE FROM assets WHERE id = ?1", params![id])
            .map_err(err)?;
        let hash_refs: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM assets WHERE hash = ?1",
                params![a.hash],
                |r| r.get(0),
            )
            .map_err(err)?;
        if hash_refs == 0 {
            let _ = std::fs::remove_file(&a.path);
            if let Some(t) = &a.thumb {
                let _ = std::fs::remove_file(t);
            }
        }
        Ok(true)
    }

    pub fn set_favorite(&self, id: i64, favorite: bool) -> GlyphResult<()> {
        self.conn
            .execute(
                "UPDATE assets SET favorite = ?1, modified_ms = ?2 WHERE id = ?3",
                params![favorite as i64, now(), id],
            )
            .map_err(err)?;
        Ok(())
    }

    pub fn set_rating(&self, id: i64, rating: u8) -> GlyphResult<()> {
        self.conn
            .execute(
                "UPDATE assets SET rating = ?1 WHERE id = ?2",
                params![rating.min(5) as i64, id],
            )
            .map_err(err)?;
        Ok(())
    }

    pub fn rename(&self, id: i64, name: &str) -> GlyphResult<()> {
        if name.trim().is_empty() {
            return Err(GlyphError::new(
                codes::INVALID_PARAMETER,
                "asset name cannot be empty",
            ));
        }
        self.conn
            .execute(
                "UPDATE assets SET name = ?1, modified_ms = ?2 WHERE id = ?3",
                params![name.trim(), now(), id],
            )
            .map_err(err)?;
        Ok(())
    }

    pub fn set_tags(&self, id: i64, tags: &[String]) -> GlyphResult<()> {
        let t = serde_json::to_string(tags).unwrap_or_else(|_| "[]".into());
        self.conn
            .execute("UPDATE assets SET tags = ?1 WHERE id = ?2", params![t, id])
            .map_err(err)?;
        Ok(())
    }

    /// Record that an asset was used (recents).
    pub fn touch(&self, id: i64, now_ms: i64) -> GlyphResult<()> {
        self.conn
            .execute(
                "UPDATE assets SET last_used_ms = ?1, use_count = use_count + 1 WHERE id = ?2",
                params![now_ms, id],
            )
            .map_err(err)?;
        Ok(())
    }

    pub fn recents(&self, limit: u32) -> GlyphResult<Vec<Asset>> {
        self.query(&Filter {
            sort: Some(Sort::LastUsed),
            limit: Some(limit),
            ..Default::default()
        })
    }

    pub fn create_collection(&self, name: &str, now_ms: i64) -> GlyphResult<i64> {
        let n = name.trim();
        if n.is_empty() {
            return Err(GlyphError::new(
                codes::INVALID_PARAMETER,
                "collection name cannot be empty",
            ));
        }
        self.conn
            .execute(
                "INSERT INTO collections (name, created_ms) VALUES (?1, ?2)",
                params![n, now_ms],
            )
            .map_err(|e| GlyphError::new(codes::STORAGE_ERROR, format!("collection '{n}': {e}")))?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn collections(&self) -> GlyphResult<Vec<Collection>> {
        let mut st = self.conn.prepare("SELECT c.id, c.name, c.created_ms, (SELECT COUNT(*) FROM collection_assets ca WHERE ca.collection_id = c.id) FROM collections c ORDER BY c.name").map_err(err)?;
        let rows = st
            .query_map([], |r| {
                Ok(Collection {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    created_ms: r.get(2)?,
                    count: r.get::<_, i64>(3)? as u32,
                })
            })
            .map_err(err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(err)
    }

    pub fn delete_collection(&self, id: i64) -> GlyphResult<bool> {
        Ok(self
            .conn
            .execute("DELETE FROM collections WHERE id = ?1", params![id])
            .map_err(err)?
            > 0)
    }

    pub fn add_to_collection(&self, collection: i64, asset: i64) -> GlyphResult<()> {
        self.conn
            .execute(
                "INSERT OR IGNORE INTO collection_assets (collection_id, asset_id) VALUES (?1, ?2)",
                params![collection, asset],
            )
            .map_err(err)?;
        Ok(())
    }

    pub fn remove_from_collection(&self, collection: i64, asset: i64) -> GlyphResult<()> {
        self.conn
            .execute(
                "DELETE FROM collection_assets WHERE collection_id = ?1 AND asset_id = ?2",
                params![collection, asset],
            )
            .map_err(err)?;
        Ok(())
    }

    /// List assets with filter, search, sort and paging.
    pub fn query(&self, f: &Filter) -> GlyphResult<Vec<Asset>> {
        let mut sql = String::from("SELECT a.id,a.hash,a.name,a.kind,a.path,a.thumb,a.width,a.height,a.bytes,a.created_ms,a.modified_ms,a.favorite,a.rating,a.last_used_ms,a.use_count,a.tags,a.metadata FROM assets a");
        let mut conds: Vec<String> = Vec::new();
        let mut vals: Vec<rusqlite::types::Value> = Vec::new();
        if let Some(k) = f.kind {
            conds.push(format!("a.kind = ?{}", vals.len() + 1));
            vals.push(k.id().to_string().into());
        }
        if f.favorite_only {
            conds.push("a.favorite = 1".into());
        }
        if let Some(c) = f.collection {
            sql.push_str(" JOIN collection_assets ca ON ca.asset_id = a.id");
            conds.push(format!("ca.collection_id = ?{}", vals.len() + 1));
            vals.push(c.into());
        }
        if f.min_rating > 0 {
            conds.push(format!("a.rating >= ?{}", vals.len() + 1));
            vals.push((f.min_rating as i64).into());
        }
        let q = f.query.trim().to_lowercase();
        if !q.is_empty() {
            conds.push(format!(
                "(lower(a.name) LIKE ?{0} OR lower(a.kind) LIKE ?{0} OR lower(a.tags) LIKE ?{0})",
                vals.len() + 1
            ));
            vals.push(format!("%{q}%").into());
        }
        if let Some(t) = &f.tag {
            conds.push(format!("a.tags LIKE ?{}", vals.len() + 1));
            vals.push(format!("%\"{}\"%", t.replace('"', "")).into());
        }
        if !conds.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&conds.join(" AND "));
        }
        let order = match f.sort.unwrap_or(Sort::Newest) {
            Sort::Newest => "a.created_ms DESC, a.id DESC",
            Sort::Oldest => "a.created_ms ASC, a.id ASC",
            Sort::Name => "lower(a.name) ASC",
            Sort::Size => "a.bytes DESC",
            Sort::MostUsed => "a.use_count DESC, a.last_used_ms DESC",
            Sort::LastUsed => "a.last_used_ms DESC, a.id DESC",
        };
        sql.push_str(&format!(
            " ORDER BY {order} LIMIT ?{} OFFSET ?{}",
            vals.len() + 1,
            vals.len() + 2
        ));
        vals.push((f.limit.unwrap_or(500).min(5000) as i64).into());
        vals.push((f.offset.unwrap_or(0) as i64).into());
        let mut st = self.conn.prepare(&sql).map_err(err)?;
        let rows = st
            .query_map(rusqlite::params_from_iter(vals.iter()), Self::row_to_asset)
            .map_err(err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(err)
    }

    pub fn tags(&self) -> GlyphResult<Vec<(String, u32)>> {
        let mut counts: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
        for a in self.query(&Filter {
            limit: Some(5000),
            ..Default::default()
        })? {
            for t in a.tags {
                *counts.entry(t).or_insert(0) += 1;
            }
        }
        Ok(counts.into_iter().collect())
    }

    pub fn stats(&self) -> GlyphResult<serde_json::Value> {
        let total: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM assets", [], |r| r.get(0))
            .map_err(err)?;
        let fav: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM assets WHERE favorite = 1", [], |r| {
                r.get(0)
            })
            .map_err(err)?;
        let bytes: i64 = self
            .conn
            .query_row("SELECT COALESCE(SUM(bytes),0) FROM assets", [], |r| {
                r.get(0)
            })
            .map_err(err)?;
        Ok(serde_json::json!({ "assets": total, "favorites": fav, "bytes": bytes }))
    }

    /// Copy the SQLite database to `dest` as a consistent backup.
    pub fn backup(&self, dest: &Path) -> GlyphResult<()> {
        if let Some(p) = dest.parent() {
            std::fs::create_dir_all(p).map_err(io_err)?;
        }
        self.conn
            .execute("VACUUM INTO ?1", params![dest.to_string_lossy()])
            .map_err(err)?;
        Ok(())
    }

    /// Delete assets that are not referenced and older than `now_ms - max_age_ms`
    /// with use_count 0 and not a favorite. Returns the number removed.
    pub fn prune(&self, now_ms: i64, max_age_ms: i64) -> GlyphResult<u32> {
        let cutoff = now_ms - max_age_ms;
        let ids: Vec<i64> = {
            let mut st = self.conn.prepare("SELECT id FROM assets WHERE favorite = 0 AND use_count = 0 AND created_ms < ?1").map_err(err)?;
            let rows = st.query_map(params![cutoff], |r| r.get(0)).map_err(err)?;
            rows.collect::<Result<Vec<i64>, _>>().map_err(err)?
        };
        let mut n = 0;
        for id in ids {
            if self.remove(id)? {
                n += 1;
            }
        }
        Ok(n)
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
