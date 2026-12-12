//! Workspace tree model: folder structure and metadata for the project sidebar.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A single node in the workspace tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum WorkspaceEntry {
    /// Root placeholder before a workspace is loaded.
    #[default]
    None,
    Directory {
        name: String,
        path: PathBuf,
        children: Vec<WorkspaceEntry>,
        expanded: bool,
    },
    File {
        name: String,
        path: PathBuf,
    },
}

impl WorkspaceEntry {
    /// The file name shown in the tree.
    pub fn name(&self) -> &str {
        match self {
            WorkspaceEntry::None => "",
            WorkspaceEntry::Directory { name, .. } | WorkspaceEntry::File { name, .. } => name,
        }
    }

    /// Full filesystem path.
    pub fn path(&self) -> Option<&Path> {
        match self {
            WorkspaceEntry::None => None,
            WorkspaceEntry::Directory { path, .. } | WorkspaceEntry::File { path, .. } => {
                Some(path)
            }
        }
    }

    /// True if this is a directory and `expanded` is set.
    pub fn is_expanded_dir(&self) -> bool {
        matches!(self, WorkspaceEntry::Directory { expanded: true, .. })
    }

    /// Toggle the expanded state of a directory, if this node is one.
    pub fn toggle(&mut self) {
        if let WorkspaceEntry::Directory { expanded, .. } = self {
            *expanded = !*expanded;
        }
    }
}

/// Errors while scanning a workspace.
#[derive(Debug)]
pub enum WorkspaceError {
    /// The root path does not exist or is not a directory.
    InvalidRoot(PathBuf),
    /// An I/O error occurred while reading a directory.
    Io(std::io::Error),
}

impl std::fmt::Display for WorkspaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WorkspaceError::InvalidRoot(p) => write!(f, "invalid workspace root: {}", p.display()),
            WorkspaceError::Io(e) => write!(f, "workspace I/O error: {e}"),
        }
    }
}

impl std::error::Error for WorkspaceError {}

impl From<std::io::Error> for WorkspaceError {
    fn from(e: std::io::Error) -> Self {
        WorkspaceError::Io(e)
    }
}

/// A lightweight in-memory project tree.
#[derive(Clone, Debug, Default)]
pub struct WorkspaceTree {
    root: Option<PathBuf>,
    root_entry: WorkspaceEntry,
}

impl WorkspaceTree {
    /// Create an empty tree.
    pub fn new() -> Self {
        Self::default()
    }

    /// Load a directory as the workspace root.
    pub fn open(&mut self, root: impl AsRef<Path>) -> Result<(), WorkspaceError> {
        let root = root.as_ref().to_path_buf();
        if !root.is_dir() {
            return Err(WorkspaceError::InvalidRoot(root));
        }
        self.root_entry = scan_directory(&root)?;
        self.root = Some(root);
        Ok(())
    }

    /// Clear the workspace.
    pub fn close(&mut self) {
        self.root = None;
        self.root_entry = WorkspaceEntry::None;
    }

    /// The root directory path, if any.
    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    /// Mutable access to the root entry (for UI expansion toggles).
    pub fn root_entry(&mut self) -> &mut WorkspaceEntry {
        &mut self.root_entry
    }

    /// Read-only root entry.
    pub fn root_entry_ref(&self) -> &WorkspaceEntry {
        &self.root_entry
    }

    /// Rescan the workspace from disk.
    pub fn refresh(&mut self) -> Result<(), WorkspaceError> {
        if let Some(root) = self.root.clone() {
            self.open(root)?;
        }
        Ok(())
    }

    /// Return every file path in the workspace recursively.
    pub fn all_file_paths(&self) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        if let WorkspaceEntry::Directory { children, .. } = &self.root_entry {
            collect_file_paths(children, &mut paths);
        }
        paths
    }
}

/// Collect all file paths under `root`, recursively, skipping hidden entries.
pub fn file_paths_under(root: &Path) -> Vec<PathBuf> {
    fn recurse(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name();
            if name.to_str().map(|n| n.starts_with('.')).unwrap_or(false) {
                continue;
            }
            let path = entry.path();
            if file_type.is_dir() {
                recurse(&path, out);
            } else if file_type.is_file() {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    recurse(root, &mut out);
    out
}

fn collect_file_paths(entries: &[WorkspaceEntry], out: &mut Vec<PathBuf>) {
    for entry in entries {
        match entry {
            WorkspaceEntry::File { path, .. } => out.push(path.clone()),
            WorkspaceEntry::Directory { children, .. } => collect_file_paths(children, out),
            WorkspaceEntry::None => {}
        }
    }
}

/// Recursively scan a directory into a sorted tree.
fn scan_directory(path: &Path) -> Result<WorkspaceEntry, WorkspaceError> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .map_or_else(|| path.to_string_lossy().into_owned(), |n| n.to_string());

    let mut entries: BTreeMap<String, std::fs::DirEntry> = BTreeMap::new();
    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        // Skip hidden files/directories so the tree stays clean.
        if name.starts_with('.') {
            continue;
        }
        entries.insert(name, entry);
    }

    let mut children = Vec::with_capacity(entries.len());
    for (_, entry) in entries {
        let child_path = entry.path();
        let child = if child_path.is_dir() {
            // Only expand the first level by default to keep rendering cheap.
            let mut dir = scan_directory(&child_path)?;
            if let WorkspaceEntry::Directory { expanded, .. } = &mut dir {
                *expanded = false;
            }
            dir
        } else {
            WorkspaceEntry::File {
                name: entry.file_name().to_string_lossy().into_owned(),
                path: child_path,
            }
        };
        children.push(child);
    }

    Ok(WorkspaceEntry::Directory {
        name,
        path: path.to_path_buf(),
        children,
        expanded: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_tree_has_no_root() {
        let tree = WorkspaceTree::new();
        assert!(tree.root().is_none());
        assert!(matches!(tree.root_entry_ref(), WorkspaceEntry::None));
    }

    #[test]
    fn open_populates_root_entry() {
        let dir = std::env::temp_dir().join(format!("ocelot-ws-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.rs"), "fn main() {}").unwrap();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/lib.rs"), "").unwrap();

        let mut tree = WorkspaceTree::new();
        tree.open(&dir).unwrap();

        let root_name = tree.root_entry_ref().name().to_string();
        assert_eq!(tree.root(), Some(dir.as_path()));
        assert!(!root_name.is_empty());

        if let WorkspaceEntry::Directory { children, .. } = tree.root_entry_ref() {
            let names: Vec<_> = children.iter().map(|c| c.name().to_string()).collect();
            assert!(names.contains(&"main.rs".to_string()));
            assert!(names.contains(&"src".to_string()));
        } else {
            panic!("root should be a directory");
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_missing_dir_fails() {
        let mut tree = WorkspaceTree::new();
        let err = tree
            .open("/nonexistent/ocelot-workspace-xyz")
            .expect_err("should fail");
        assert!(matches!(err, WorkspaceError::InvalidRoot(_)));
    }
}
