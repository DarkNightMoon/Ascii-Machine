//! Commands and the keyboard shortcut map shared by the GPUI views, the menu
//! bar and the command palette.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Command {
    NewProject,
    OpenProject,
    SaveProject,
    SaveProjectAs,
    ImportImage,
    ImportVideo,
    Export,
    QuickExport,
    Undo,
    Redo,
    StudioWorkspace,
    FlowWorkspace,
    MediaWorkspace,
    GenerativePanel,
    ToggleLeftPanel,
    ToggleRightPanel,
    FitView,
    ZoomIn,
    ZoomOut,
    Zoom100,
    CompareOriginal,
    PlayPause,
    PrevFrame,
    NextFrame,
    Fullscreen,
    CommandPalette,
    ToggleTheme,
    ResetParams,
    RandomizeSeed,
    DuplicateNode,
    DeleteSelection,
    OrganiseGraph,
    CancelJob,
    HelpShortcuts,
}

impl Command {
    pub const ALL: [Command; 34] = [
        Command::NewProject,
        Command::OpenProject,
        Command::SaveProject,
        Command::SaveProjectAs,
        Command::ImportImage,
        Command::ImportVideo,
        Command::Export,
        Command::QuickExport,
        Command::Undo,
        Command::Redo,
        Command::StudioWorkspace,
        Command::FlowWorkspace,
        Command::MediaWorkspace,
        Command::GenerativePanel,
        Command::ToggleLeftPanel,
        Command::ToggleRightPanel,
        Command::FitView,
        Command::ZoomIn,
        Command::ZoomOut,
        Command::Zoom100,
        Command::CompareOriginal,
        Command::PlayPause,
        Command::PrevFrame,
        Command::NextFrame,
        Command::Fullscreen,
        Command::CommandPalette,
        Command::ToggleTheme,
        Command::ResetParams,
        Command::RandomizeSeed,
        Command::DuplicateNode,
        Command::DeleteSelection,
        Command::OrganiseGraph,
        Command::CancelJob,
        Command::HelpShortcuts,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Command::NewProject => "project.new",
            Command::OpenProject => "project.open",
            Command::SaveProject => "project.save",
            Command::SaveProjectAs => "project.saveAs",
            Command::ImportImage => "media.importImage",
            Command::ImportVideo => "media.importVideo",
            Command::Export => "export.open",
            Command::QuickExport => "export.quick",
            Command::Undo => "edit.undo",
            Command::Redo => "edit.redo",
            Command::StudioWorkspace => "workspace.studio",
            Command::FlowWorkspace => "workspace.flow",
            Command::MediaWorkspace => "workspace.media",
            Command::GenerativePanel => "panel.generative",
            Command::ToggleLeftPanel => "view.toggleLeft",
            Command::ToggleRightPanel => "view.toggleRight",
            Command::FitView => "view.fit",
            Command::ZoomIn => "view.zoomIn",
            Command::ZoomOut => "view.zoomOut",
            Command::Zoom100 => "view.zoom100",
            Command::CompareOriginal => "view.compare",
            Command::PlayPause => "playback.playPause",
            Command::PrevFrame => "playback.prevFrame",
            Command::NextFrame => "playback.nextFrame",
            Command::Fullscreen => "view.fullscreen",
            Command::CommandPalette => "palette.open",
            Command::ToggleTheme => "view.toggleTheme",
            Command::ResetParams => "edit.resetParams",
            Command::RandomizeSeed => "edit.randomizeSeed",
            Command::DuplicateNode => "flow.duplicate",
            Command::DeleteSelection => "flow.delete",
            Command::OrganiseGraph => "flow.organise",
            Command::CancelJob => "job.cancel",
            Command::HelpShortcuts => "help.shortcuts",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Command::NewProject => "New project",
            Command::OpenProject => "Open project",
            Command::SaveProject => "Save",
            Command::SaveProjectAs => "Save as",
            Command::ImportImage => "Import image",
            Command::ImportVideo => "Import video",
            Command::Export => "Export",
            Command::QuickExport => "Quick export",
            Command::Undo => "Undo",
            Command::Redo => "Redo",
            Command::StudioWorkspace => "Studio",
            Command::FlowWorkspace => "Flow",
            Command::MediaWorkspace => "Media",
            Command::GenerativePanel => "Generative",
            Command::ToggleLeftPanel => "Toggle left panel",
            Command::ToggleRightPanel => "Toggle right panel",
            Command::FitView => "Fit view",
            Command::ZoomIn => "Zoom in",
            Command::ZoomOut => "Zoom out",
            Command::Zoom100 => "Zoom 100%",
            Command::CompareOriginal => "Compare original",
            Command::PlayPause => "Play / pause",
            Command::PrevFrame => "Previous frame",
            Command::NextFrame => "Next frame",
            Command::Fullscreen => "Fullscreen",
            Command::CommandPalette => "Command palette",
            Command::ToggleTheme => "Toggle light / dark",
            Command::ResetParams => "Reset parameters",
            Command::RandomizeSeed => "Randomize seed",
            Command::DuplicateNode => "Duplicate node",
            Command::DeleteSelection => "Delete selection",
            Command::OrganiseGraph => "Organise graph",
            Command::CancelJob => "Cancel job",
            Command::HelpShortcuts => "Keyboard shortcuts",
        }
    }

    pub fn default_shortcut(self) -> Option<&'static str> {
        Some(match self {
            Command::NewProject => "Ctrl+N",
            Command::OpenProject => "Ctrl+O",
            Command::SaveProject => "Ctrl+S",
            Command::SaveProjectAs => "Ctrl+Shift+S",
            Command::ImportImage => "Ctrl+I",
            Command::Export => "Ctrl+E",
            Command::QuickExport => "Ctrl+Shift+E",
            Command::Undo => "Ctrl+Z",
            Command::Redo => "Ctrl+Shift+Z",
            Command::StudioWorkspace => "Ctrl+1",
            Command::FlowWorkspace => "Ctrl+2",
            Command::MediaWorkspace => "Ctrl+3",
            Command::GenerativePanel => "Ctrl+G",
            Command::ToggleLeftPanel => "Ctrl+B",
            Command::ToggleRightPanel => "Ctrl+Alt+B",
            Command::FitView => "F",
            Command::ZoomIn => "Ctrl+=",
            Command::ZoomOut => "Ctrl+-",
            Command::Zoom100 => "Ctrl+0",
            Command::CompareOriginal => "C",
            Command::PlayPause => "Space",
            Command::PrevFrame => "Left",
            Command::NextFrame => "Right",
            Command::Fullscreen => "F11",
            Command::CommandPalette => "Ctrl+K",
            Command::ToggleTheme => "Ctrl+Shift+L",
            Command::RandomizeSeed => "R",
            Command::DuplicateNode => "Ctrl+D",
            Command::DeleteSelection => "Delete",
            Command::OrganiseGraph => "Shift+O",
            Command::HelpShortcuts => "F1",
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Shortcut {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: String,
}

impl Shortcut {
    pub fn parse(s: &str) -> Option<Shortcut> {
        let mut ctrl = false;
        let mut shift = false;
        let mut alt = false;
        let mut key = None;
        for part in s.split('+').map(|p| p.trim()) {
            if part.is_empty() {
                continue;
            }
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => ctrl = true,
                "shift" => shift = true,
                "alt" | "option" => alt = true,
                k => {
                    if key.is_some() {
                        return None;
                    }
                    let canonical = canonical_key(k);
                    if !is_valid_key(&canonical) {
                        return None;
                    }
                    key = Some(canonical);
                }
            }
        }
        key.map(|key| Shortcut {
            ctrl,
            shift,
            alt,
            key,
        })
    }

    /// Normalise an incoming keyboard event, mapping the platform modifier to
    /// Ctrl so the same bindings work on Windows and Linux.
    pub fn from_event(ctrl: bool, shift: bool, alt: bool, key: &str) -> Shortcut {
        Shortcut {
            ctrl,
            shift,
            alt,
            key: canonical_key(key),
        }
    }

    pub fn display(&self) -> String {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        parts.push(match self.key.as_str() {
            "space" => "Space".into(),
            "left" => "Left".into(),
            "right" => "Right".into(),
            "up" => "Up".into(),
            "down" => "Down".into(),
            "delete" => "Delete".into(),
            "escape" => "Esc".into(),
            "enter" => "Enter".into(),
            k if k.len() == 1 => k.to_uppercase(),
            k => {
                let mut c = k.chars();
                match c.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                    None => String::new(),
                }
            }
        });
        parts.join("+")
    }
}

fn is_valid_key(k: &str) -> bool {
    if k.chars().count() == 1 {
        return true;
    }
    matches!(
        k,
        "space"
            | "delete"
            | "left"
            | "right"
            | "up"
            | "down"
            | "escape"
            | "enter"
            | "tab"
            | "home"
            | "end"
            | "pageup"
            | "pagedown"
            | "backspace"
            | "insert"
            | "f1"
            | "f2"
            | "f3"
            | "f4"
            | "f5"
            | "f6"
            | "f7"
            | "f8"
            | "f9"
            | "f10"
            | "f11"
            | "f12"
    )
}

fn canonical_key(k: &str) -> String {
    match k.to_ascii_lowercase().as_str() {
        " " | "spacebar" | "space" => "space".into(),
        "del" | "delete" => "delete".into(),
        "arrowleft" => "left".into(),
        "arrowright" => "right".into(),
        "arrowup" => "up".into(),
        "arrowdown" => "down".into(),
        "esc" | "escape" => "escape".into(),
        "return" | "enter" => "enter".into(),
        "plus" | "=" | "+" => "=".into(),
        "-" | "minus" | "_" => "-".into(),
        other => other.to_string(),
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ShortcutMap {
    /// command id → shortcut display string ("Ctrl+S").
    pub bindings: HashMap<String, String>,
}

impl ShortcutMap {
    pub fn defaults() -> Self {
        let mut bindings = HashMap::new();
        for c in Command::ALL {
            if let Some(s) = c.default_shortcut() {
                bindings.insert(c.id().to_string(), s.to_string());
            }
        }
        bindings.insert(Command::CancelJob.id().to_string(), "Escape".to_string());
        Self { bindings }
    }

    pub fn binding(&self, cmd: Command) -> Option<String> {
        self.bindings.get(cmd.id()).cloned()
    }

    /// Rebind a command, rejecting conflicts with another command.
    pub fn rebind(&mut self, cmd: Command, shortcut: &str) -> Result<(), String> {
        let parsed = Shortcut::parse(shortcut)
            .ok_or_else(|| format!("'{shortcut}' is not a valid shortcut"))?;
        for (id, s) in &self.bindings {
            if id != cmd.id() && Shortcut::parse(s).as_ref() == Some(&parsed) {
                return Err(format!(
                    "{} is already bound to {}",
                    parsed.display(),
                    Self::command_by_id(id).map(|c| c.label()).unwrap_or(id)
                ));
            }
        }
        self.bindings
            .insert(cmd.id().to_string(), shortcut.to_string());
        Ok(())
    }

    pub fn reset(&mut self) {
        *self = Self::defaults();
    }

    fn command_by_id(id: &str) -> Option<Command> {
        Command::ALL.into_iter().find(|c| c.id() == id)
    }

    /// Resolve a keyboard event to a command.
    pub fn resolve(&self, ev: &Shortcut) -> Option<Command> {
        for (id, s) in &self.bindings {
            if Shortcut::parse(s).as_ref() == Some(ev) {
                if let Some(c) = Self::command_by_id(id) {
                    return Some(c);
                }
            }
        }
        None
    }

    /// Commands whose label or id match the palette query.
    pub fn palette_matches(&self, query: &str) -> Vec<Command> {
        let q = query.trim().to_lowercase();
        Command::ALL
            .into_iter()
            .filter(|c| {
                q.is_empty()
                    || c.label().to_lowercase().contains(&q)
                    || c.id().to_lowercase().contains(&q)
            })
            .collect()
    }
}
