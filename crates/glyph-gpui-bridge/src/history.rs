//! Undo/redo stack of document snapshots with dirty tracking.

use glyph_project::Document;

pub const MAX_HISTORY: usize = 100;

#[derive(Clone, Debug)]
struct Snapshot {
    doc: Document,
    label: String,
}

pub struct History {
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    saved_state: Option<Document>,
}

impl Default for History {
    fn default() -> Self {
        Self::new()
    }
}

impl History {
    pub fn new() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            saved_state: None,
        }
    }
    pub fn reset(&mut self, doc: &Document) {
        self.undo.clear();
        self.redo.clear();
        self.saved_state = Some(doc.clone());
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn depth(&self) -> usize {
        self.undo.len()
    }
    /// Record the state *before* a change. Clears the redo branch.
    pub fn push(&mut self, before: &Document, label: &str) {
        self.undo.push(Snapshot {
            doc: before.clone(),
            label: label.to_string(),
        });
        if self.undo.len() > MAX_HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    pub fn undo(&mut self, current: &Document) -> Option<(Document, String)> {
        let snap = self.undo.pop()?;
        self.redo.push(Snapshot {
            doc: current.clone(),
            label: snap.label.clone(),
        });
        Some((snap.doc, snap.label))
    }
    pub fn redo(&mut self, current: &Document) -> Option<(Document, String)> {
        let snap = self.redo.pop()?;
        self.undo.push(Snapshot {
            doc: current.clone(),
            label: snap.label.clone(),
        });
        Some((snap.doc, snap.label))
    }
    pub fn mark_saved(&mut self, doc: &Document) {
        self.saved_state = Some(doc.clone());
    }
    pub fn is_dirty(&self, doc: &Document) -> bool {
        match &self.saved_state {
            Some(s) => !same(s, doc),
            None => true,
        }
    }
}

/// Compare two documents ignoring `meta.modified` and asset contents.
fn same(a: &Document, b: &Document) -> bool {
    let mut a = a.clone();
    let mut b = b.clone();
    a.meta.modified.clear();
    b.meta.modified.clear();
    a.assets.clear();
    b.assets.clear();
    a == b
}
