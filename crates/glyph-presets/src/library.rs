//! On-disk preset library: style presets, effect presets, recipes and the
//! built-in tutorial set. User presets live as `.glyphrecipe` files under the
//! presets directory and load lazily with validation on every read.

use crate::recipe::Recipe;
use glyph_core::GlyphResult;
use std::path::{Path, PathBuf};

pub const USER_RECIPES_DIR: &str = "recipes";
pub const MAX_RECIPE_BYTES: u64 = 256 * 1024;

#[derive(Clone, Debug)]
pub struct LibraryEntry {
    pub path: PathBuf,
    pub id: String,
    pub recipe: Recipe,
}

#[derive(Clone, Debug)]
pub struct Library {
    pub root: PathBuf,
}

impl Library {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn recipes_dir(&self) -> PathBuf {
        self.root.join(USER_RECIPES_DIR)
    }

    pub fn ensure(&self) -> GlyphResult<()> {
        std::fs::create_dir_all(self.recipes_dir()).map_err(|e| {
            glyph_core::GlyphError::new(
                glyph_core::codes::IO_ERROR,
                format!("{}: {e}", self.recipes_dir().display()),
            )
        })
    }

    fn slug(name: &str) -> String {
        let mut out = String::new();
        for c in name.trim().chars() {
            if c.is_ascii_alphanumeric() {
                out.push(c.to_ascii_lowercase());
            } else if !out.ends_with('-') && !out.is_empty() {
                out.push('-');
            }
        }
        let out = out.trim_matches('-').to_string();
        if out.is_empty() {
            "recipe".into()
        } else {
            out
        }
    }

    /// Save a user recipe; assigns a unique id if `id` is None or already used.
    pub fn save_user(&self, recipe: &Recipe, id: Option<&str>) -> GlyphResult<String> {
        self.ensure()?;
        recipe.validate()?;
        let base = id.map(Self::slug).unwrap_or_else(|| {
            Self::slug(if recipe.name.is_empty() {
                "recipe"
            } else {
                &recipe.name
            })
        });
        let mut cand = base.clone();
        let mut n = 2;
        while self
            .recipes_dir()
            .join(format!("{cand}.glyphrecipe"))
            .exists()
        {
            cand = format!("{base}-{n}");
            n += 1;
        }
        recipe.save_file(&self.recipes_dir().join(format!("{cand}.glyphrecipe")))?;
        Ok(cand)
    }

    pub fn overwrite_user(&self, id: &str, recipe: &Recipe) -> GlyphResult<String> {
        self.ensure()?;
        recipe.validate()?;
        let id = Self::slug(id);
        recipe.save_file(&self.recipes_dir().join(format!("{id}.glyphrecipe")))?;
        Ok(id)
    }

    pub fn delete_user(&self, id: &str) -> GlyphResult<()> {
        let p = self
            .recipes_dir()
            .join(format!("{}.glyphrecipe", Self::slug(id)));
        match std::fs::remove_file(&p) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(glyph_core::GlyphError::new(
                glyph_core::codes::RECIPE_NOT_FOUND,
                format!("no user recipe '{id}'"),
            )),
            Err(e) => Err(glyph_core::GlyphError::new(
                glyph_core::codes::IO_ERROR,
                format!("{}: {e}", p.display()),
            )),
        }
    }

    pub fn list_user(&self) -> Vec<LibraryEntry> {
        let dir = self.recipes_dir();
        let mut out = Vec::new();
        let Ok(rd) = std::fs::read_dir(&dir) else {
            return out;
        };
        for ent in rd.flatten() {
            let path = ent.path();
            if path.extension().and_then(|e| e.to_str()) != Some("glyphrecipe") {
                continue;
            }
            let id = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            match Self::load_recipe(&path) {
                Ok(recipe) => out.push(LibraryEntry { path, id, recipe }),
                Err(_) => continue,
            }
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }

    fn load_recipe(path: &Path) -> GlyphResult<Recipe> {
        let meta = std::fs::metadata(path)
            .map_err(|e| glyph_core::GlyphError::new(glyph_core::codes::IO_ERROR, e.to_string()))?;
        if meta.len() > MAX_RECIPE_BYTES {
            return Err(glyph_core::GlyphError::new(
                glyph_core::codes::RECIPE_MALFORMED,
                "recipe file is too large",
            ));
        }
        Recipe::load_file(path)
    }

    /// Search user presets by name, description and mode.
    pub fn search_user(&self, query: &str) -> Vec<LibraryEntry> {
        let q = query.trim().to_lowercase();
        self.list_user()
            .into_iter()
            .filter(|e| {
                q.is_empty()
                    || e.id.contains(&q)
                    || e.recipe.name.to_lowercase().contains(&q)
                    || e.recipe.description.to_lowercase().contains(&q)
                    || e.recipe.mode.to_lowercase().contains(&q)
                    || e.recipe.author.to_lowercase().contains(&q)
            })
            .collect()
    }

    /// Validate every user recipe and report the broken files by path.
    pub fn audit(&self) -> Vec<(PathBuf, String)> {
        let mut bad = Vec::new();
        let Ok(rd) = std::fs::read_dir(self.recipes_dir()) else {
            return bad;
        };
        for ent in rd.flatten() {
            let path = ent.path();
            if path.extension().and_then(|e| e.to_str()) != Some("glyphrecipe") {
                continue;
            }
            if let Err(e) = Self::load_recipe(&path) {
                bad.push((path, format!("{}: {}", e.code, e.message)));
            }
        }
        bad
    }
}
