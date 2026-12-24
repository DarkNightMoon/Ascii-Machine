//! File operations: save, save as, open, autosave, crash recovery and recent
//! projects. Every write is atomic (temp file + rename) and keeps one `.bak`.

use crate::codec;
use crate::model::{Document, FORMAT};
use glyph_core::{codes, GlyphError, GlyphResult};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const EXT: &str = "glyphproj";
pub const MAX_RECENT: usize = 20;
pub const AUTOSAVE_INTERVAL_S: u64 = 30;

pub fn now_iso() -> String {
    let d = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("{}", d.as_secs())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecentEntry {
    pub path: String,
    pub name: String,
    pub opened: String,
}

#[derive(Clone, Debug)]
pub struct ProjectStore {
    /// Directory holding recent list, recovery and autosave files.
    pub data_dir: PathBuf,
}

#[derive(Clone, Debug)]
pub struct OpenOutcome {
    pub document: Document,
    pub recovered: bool,
    pub notice: Option<String>,
}

impl ProjectStore {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
        }
    }

    fn ensure(&self) -> GlyphResult<()> {
        std::fs::create_dir_all(&self.data_dir).map_err(|e| {
            GlyphError::new(codes::IO_ERROR, format!("{}: {e}", self.data_dir.display()))
        })
    }

    fn recents_path(&self) -> PathBuf {
        self.data_dir.join("recent.json")
    }

    fn autosave_dir(&self) -> PathBuf {
        self.data_dir.join("autosave")
    }

    fn lock_path(&self) -> PathBuf {
        self.data_dir.join("session.lock")
    }

    /// Save a project atomically. `path` is normally `<name>.glyphproj`.
    pub fn save(&self, path: &Path, doc: &mut Document) -> GlyphResult<()> {
        if doc.meta.name.is_empty() {
            doc.meta.name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Untitled")
                .to_string();
        }
        doc.meta.modified = now_iso();
        let bytes = codec::encode(doc)?;
        write_atomic(path, &bytes)?;
        self.add_recent(path, &doc.meta.name)?;
        Ok(())
    }

    /// Save As: writes to a new path and makes it the current file.
    pub fn save_as(&self, path: &Path, doc: &mut Document) -> GlyphResult<()> {
        if !path.extension().map(|e| e == EXT).unwrap_or(false) && path.extension().is_none() {
            let p = path.with_extension(EXT);
            return self.save(&p, doc);
        }
        self.save(path, doc)
    }

    /// Open a project. Falls back to the autosave and the `.bak` copy when the
    /// main file is damaged; reports what happened in `OpenOutcome`.
    pub fn open(&self, path: &Path) -> GlyphResult<OpenOutcome> {
        let bytes = std::fs::read(path)
            .map_err(|e| GlyphError::new(codes::IO_ERROR, format!("{}: {e}", path.display())))?;
        match codec::decode(&bytes) {
            Ok(document) => {
                self.add_recent(path, &document.meta.name)?;
                Ok(OpenOutcome {
                    document,
                    recovered: false,
                    notice: None,
                })
            }
            Err(main_err) => {
                let mut tried = vec![main_err.message.clone()];
                let mut candidates = Vec::new();
                if let Some(id) = self.autosave_path(path) {
                    candidates.push((id, "autosave"));
                }
                candidates.push((path.with_extension("glyphproj.bak"), "backup"));
                for (cand, label) in candidates {
                    if let Ok(b) = std::fs::read(&cand) {
                        if let Ok(document) = codec::decode(&b) {
                            self.add_recent(path, &document.meta.name)?;
                            return Ok(OpenOutcome {
                                document,
                                recovered: true,
                                notice: Some(format!(
                                    "main project file is damaged ({}); recovered from {label}",
                                    tried.join("; ")
                                )),
                            });
                        }
                        tried.push(format!("{label} is damaged too"));
                    }
                }
                Err(GlyphError::new(
                    codes::RECIPE_MALFORMED,
                    format!("could not open {}: {}", path.display(), tried.join("; ")),
                ))
            }
        }
    }

    /// Autosave a document under its recovery id (path hash or `untitled`).
    pub fn autosave(&self, path: Option<&Path>, doc: &mut Document) -> GlyphResult<PathBuf> {
        self.ensure()?;
        std::fs::create_dir_all(self.autosave_dir())
            .map_err(|e| GlyphError::new(codes::IO_ERROR, e.to_string()))?;
        let id = Self::recovery_id(path);
        let target = self.autosave_dir().join(format!("{id}.glyphproj"));
        doc.meta.modified = now_iso();
        let bytes = codec::encode(doc)?;
        write_atomic(&target, &bytes)?;
        let _ = std::fs::write(
            self.autosave_dir().join(format!("{id}.json")),
            serde_json::json!({
                "project": path.map(|p| p.to_string_lossy().to_string()),
                "name": doc.meta.name,
                "saved": now_iso(),
            })
            .to_string(),
        );
        Ok(target)
    }

    fn autosave_path(&self, path: &Path) -> Option<PathBuf> {
        let id = Self::recovery_id(Some(path));
        let p = self.autosave_dir().join(format!("{id}.glyphproj"));
        p.exists().then_some(p)
    }

    pub fn recovery_id(path: Option<&Path>) -> String {
        match path {
            Some(p) => {
                let s = p.to_string_lossy().to_lowercase();
                let h = s.bytes().fold(0xcbf29ce484222325u64, |h, b| {
                    (h ^ b as u64).wrapping_mul(0x100000001b3)
                });
                format!("p-{h:016x}")
            }
            None => "untitled".into(),
        }
    }

    /// Recover an unsaved or crashed session for a path (or `None` for untitled).
    pub fn recover(&self, path: Option<&Path>) -> GlyphResult<Option<Document>> {
        let id = Self::recovery_id(path);
        let p = self.autosave_dir().join(format!("{id}.glyphproj"));
        if !p.exists() {
            return Ok(None);
        }
        let bytes =
            std::fs::read(&p).map_err(|e| GlyphError::new(codes::IO_ERROR, e.to_string()))?;
        Ok(Some(codec::decode(&bytes)?))
    }

    /// List every autosaved recovery file (after a crash, at startup).
    pub fn list_recovery(&self) -> Vec<(PathBuf, Option<String>, String)> {
        let mut out = Vec::new();
        let Ok(rd) = std::fs::read_dir(self.autosave_dir()) else {
            return out;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("glyphproj") {
                continue;
            }
            let meta_p = p.with_extension("json");
            let info: serde_json::Value = std::fs::read_to_string(&meta_p)
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or(serde_json::Value::Null);
            out.push((
                p,
                info.get("project")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                info.get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Untitled")
                    .to_string(),
            ));
        }
        out.sort_by(|a, b| b.0.cmp(&a.0));
        out
    }

    /// Called after a clean save/close: the autosave is no longer needed.
    pub fn clear_recovery(&self, path: Option<&Path>) {
        let id = Self::recovery_id(path);
        let _ = std::fs::remove_file(self.autosave_dir().join(format!("{id}.glyphproj")));
        let _ = std::fs::remove_file(self.autosave_dir().join(format!("{id}.json")));
    }

    /// Mark the session as cleanly closed (no crash recovery prompt next start).
    pub fn mark_clean_exit(&self) {
        let _ = std::fs::remove_file(self.lock_path());
    }

    /// True when the previous run did not mark a clean exit.
    pub fn crashed_last_run(&self) -> bool {
        self.lock_path().exists()
    }

    pub fn begin_session(&self) -> GlyphResult<()> {
        self.ensure()?;
        std::fs::write(self.lock_path(), std::process::id().to_string())
            .map_err(|e| GlyphError::new(codes::IO_ERROR, e.to_string()))
    }

    pub fn recents(&self) -> Vec<RecentEntry> {
        std::fs::read_to_string(self.recents_path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn add_recent(&self, path: &Path, name: &str) -> GlyphResult<()> {
        self.ensure()?;
        let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let p = abs.to_string_lossy().to_string();
        let mut list = self.recents();
        list.retain(|e| e.path != p);
        list.insert(
            0,
            RecentEntry {
                path: p,
                name: name.to_string(),
                opened: now_iso(),
            },
        );
        list.truncate(MAX_RECENT);
        std::fs::write(
            self.recents_path(),
            serde_json::to_string_pretty(&list).unwrap_or_else(|_| "[]".into()),
        )
        .map_err(|e| GlyphError::new(codes::IO_ERROR, e.to_string()))
    }

    pub fn remove_recent(&self, path: &str) -> GlyphResult<()> {
        self.ensure()?;
        let mut list = self.recents();
        list.retain(|e| e.path != path);
        std::fs::write(
            self.recents_path(),
            serde_json::to_string_pretty(&list).unwrap_or_else(|_| "[]".into()),
        )
        .map_err(|e| GlyphError::new(codes::IO_ERROR, e.to_string()))
    }

    /// Recents whose file still exists.
    pub fn existing_recents(&self) -> Vec<RecentEntry> {
        let list = self.recents();
        let live: Vec<RecentEntry> = list
            .iter()
            .filter(|e| Path::new(&e.path).exists())
            .cloned()
            .collect();
        if live.len() != list.len() {
            let _ = std::fs::write(
                self.recents_path(),
                serde_json::to_string_pretty(&live).unwrap_or_else(|_| "[]".into()),
            );
        }
        live
    }
}

/// Atomic write with a one-deep backup: write `.tmp`, copy old to `.bak`,
/// rename temp over the target.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> GlyphResult<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| {
                GlyphError::new(codes::IO_ERROR, format!("{}: {e}", parent.display()))
            })?;
        }
    }
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or("tmp")
    ));
    std::fs::write(&tmp, bytes)
        .map_err(|e| GlyphError::new(codes::IO_ERROR, format!("{}: {e}", tmp.display())))?;
    if path.exists() {
        let bak = path.with_extension(format!(
            "{}.bak",
            path.extension()
                .and_then(|e| e.to_str())
                .unwrap_or("glyphproj")
        ));
        let _ = std::fs::copy(path, &bak);
    }
    std::fs::rename(&tmp, path)
        .map_err(|e| GlyphError::new(codes::IO_ERROR, format!("{}: {e}", path.display())))?;
    Ok(())
}

/// Migrate a JSON project document from an older schema to the current one.
/// v0 (pre-release flat JSON) → v1.
pub fn migrate(mut v: serde_json::Value) -> GlyphResult<Document> {
    let ver = v
        .get("version")
        .or_else(|| v.get("meta").and_then(|m| m.get("version")))
        .and_then(|x| x.as_u64())
        .unwrap_or(0);
    if ver > crate::model::VERSION as u64 {
        return Err(GlyphError::recipe_needs_newer_version(ver));
    }
    if ver == 0 {
        if let Some(o) = v.as_object_mut() {
            if let Some(d) = o.get("doc").cloned() {
                v = d;
            }
        }
        if v.get("meta").is_none() {
            if let Some(o) = v.as_object_mut() {
                o.insert("meta".into(), serde_json::json!({ "id": "migrated", "name": "Migrated", "version": 1, "created": now_iso(), "modified": now_iso() }));
            }
        }
        if v.get("source").is_none() {
            if let Some(o) = v.as_object_mut() {
                o.insert("source".into(), serde_json::json!({ "kind": "none" }));
            }
        }
        v["meta"]["version"] = serde_json::json!(1);
    }
    if v.get("format")
        .and_then(|f| f.as_str())
        .map(|f| f != FORMAT)
        .unwrap_or(false)
    {
        return Err(GlyphError::recipe_malformed("not a GLYPH project document"));
    }
    serde_json::from_value(v).map_err(|e| GlyphError::recipe_malformed(e.to_string()))
}
