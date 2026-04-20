#[cfg(test)]
use std::fs;

use zacor_package::io::fs as io_fs;
use zacor_package::io::fs::FileType;
use std::path::{Path, PathBuf};

use crate::change::phase::Phase;
use crate::map::grammars;
use crate::parse::{delta, topo};

pub struct Workspace {
    data_dir: PathBuf,
    project_root: PathBuf,
}

impl Workspace {
    pub fn new(data_dir: PathBuf, project_root: PathBuf) -> Self {
        Self {
            data_dir,
            project_root,
        }
    }

    /// Construct from env vars set by the dispatcher.
    ///
    /// `ZR_DATA` is always set for project-data packages.
    /// `ZR_PROJECT_ROOT` is set by the dispatcher; falls back to ZR_DATA/../../.
    pub fn from_env() -> Result<Self, String> {
        let data_dir = std::env::var("ZR_DATA").map(PathBuf::from).map_err(|_| {
            "wf: ZR_DATA not set (internal error — dispatcher should always set this)".to_string()
        })?;

        let project_root = std::env::var("ZR_PROJECT_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                data_dir
                    .parent()
                    .and_then(|p| p.parent())
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| PathBuf::from("."))
            });

        Ok(Self {
            data_dir,
            project_root,
        })
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn project_root(&self) -> &Path {
        &self.project_root
    }

    pub fn is_initialized(&self) -> bool {
        io_fs::is_dir(self.data_dir.join("topo"))
    }

    // --- Path accessors ---

    pub fn topo_dir(&self) -> PathBuf {
        self.data_dir.join("topo")
    }

    pub fn pending_dir(&self) -> PathBuf {
        self.data_dir.join("pending")
    }

    pub fn drafts_dir(&self) -> PathBuf {
        self.data_dir.join("pending/drafts")
    }

    pub fn archive_dir(&self) -> PathBuf {
        self.data_dir.join("archive")
    }

    pub fn changes_dir(&self) -> PathBuf {
        self.data_dir.join("pending/changes")
    }

    pub fn change_dir(&self, name: &str) -> PathBuf {
        self.data_dir.join("pending/changes").join(name)
    }

    pub fn deltas_dir(&self, change: &str) -> PathBuf {
        self.data_dir
            .join("pending/changes")
            .join(change)
            .join("deltas")
    }

    // --- Source file walking ---

    pub fn walk_source_files(&self) -> Result<Vec<(PathBuf, String)>, String> {
        let mut results = Vec::new();
        walk_dir(&self.project_root, &self.project_root, &mut results)?;
        Ok(results)
    }

    // --- File discovery ---

    pub fn list_topo_files(&self) -> Result<Vec<PathBuf>, String> {
        list_md_files(&self.topo_dir())
    }

    pub fn list_changes(&self) -> Result<Vec<(String, Phase)>, String> {
        let changes = self.changes_dir();
        if !io_fs::is_dir(&changes) {
            return Ok(vec![]);
        }
        let mut result = Vec::new();
        let entries = io_fs::read_dir(&changes).map_err(|e| format!("wf: read changes: {e}"))?;
        for entry in entries {
            if entry.file_type == FileType::Dir {
                let path = changes.join(&entry.name);
                let phase = crate::change::phase::derive(&path);
                result.push((entry.name, phase));
            }
        }
        Ok(result)
    }

    pub fn list_drafts(&self) -> Result<Vec<String>, String> {
        let drafts = self.drafts_dir();
        if !io_fs::is_dir(&drafts) {
            return Ok(vec![]);
        }
        let entries = io_fs::read_dir(&drafts).map_err(|e| format!("wf: read drafts: {e}"))?;
        Ok(entries.into_iter().map(|e| e.name).collect())
    }

    pub fn list_delta_files(&self, change: &str) -> Result<Vec<PathBuf>, String> {
        list_md_files(&self.deltas_dir(change))
    }

    // --- Document reading ---

    pub fn read_topo(&self, name: &str) -> Result<topo::TopoDoc, String> {
        let path = self.topo_dir().join(format!("{name}.md"));
        let content =
            io_fs::read_string(&path).map_err(|e| format!("wf: read topo '{name}': {e}"))?;
        topo::parse(&content)
    }

    pub fn read_delta(&self, path: &Path) -> Result<delta::DeltaFile, String> {
        let content = io_fs::read_string(path).map_err(|e| format!("wf: read delta: {e}"))?;
        delta::parse(&content)
    }

    // --- New change format (summary.md + deltas/) ---

    pub fn summary_path(&self, change: &str) -> PathBuf {
        self.change_dir(change).join("summary.md")
    }

    pub fn read_summary(&self, change: &str) -> Result<String, String> {
        let path = self.summary_path(change);
        io_fs::read_string(&path).map_err(|e| format!("wf: read summary '{change}': {e}"))
    }

    // --- Topo hierarchy ---

    pub fn list_topo_names(&self) -> Result<Vec<String>, String> {
        let mut names: Vec<String> = self
            .list_topo_files()?
            .iter()
            .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().to_string()))
            .collect();
        names.sort();
        Ok(names)
    }

    pub fn is_topo_index(&self, name: &str) -> Result<bool, String> {
        let names = self.list_topo_names()?;
        Ok(topo_is_index(name, &names))
    }

    pub fn topo_children(&self, name: &str) -> Result<Vec<String>, String> {
        let names = self.list_topo_names()?;
        Ok(topo_find_children(name, &names))
    }

    pub fn topo_parent(&self, name: &str) -> Result<Option<String>, String> {
        let names = self.list_topo_names()?;
        Ok(topo_find_parent(name, &names))
    }
}

// --- Topo hierarchy functions (pure, no filesystem) ---

/// A topo name is an index if other topo files have it as a prefix.
pub fn topo_is_index(name: &str, all_names: &[String]) -> bool {
    let prefix = format!("{name}-");
    all_names.iter().any(|n| n.starts_with(&prefix))
}

/// Find the parent of a topo name — the longest existing prefix.
pub fn topo_find_parent(name: &str, all_names: &[String]) -> Option<String> {
    let mut candidate = name.to_string();
    while let Some(pos) = candidate.rfind('-') {
        candidate.truncate(pos);
        if all_names.iter().any(|n| n == &candidate) {
            return Some(candidate);
        }
    }
    None
}

/// Find direct children of a topo name — names prefixed with `{name}-`
/// whose nearest parent is this name.
pub fn topo_find_children(name: &str, all_names: &[String]) -> Vec<String> {
    let prefix = format!("{name}-");
    all_names
        .iter()
        .filter(|n| n.starts_with(&prefix))
        .filter(|n| topo_find_parent(n, all_names).as_deref() == Some(name))
        .cloned()
        .collect()
}

fn walk_dir(dir: &Path, root: &Path, results: &mut Vec<(PathBuf, String)>) -> Result<(), String> {
    let entries = zacor_package::io::fs::walk(dir, &zacor_package::io::fs::WalkOptions::default())
        .map_err(|e| format!("wf: walk {}: {e}", dir.display()))?;
    for entry in entries {
        if entry.is_dir {
            continue;
        }
        // `entry.path` is relative to `dir`; the caller wants path relative
        // to `root` and the absolute path for later reads.
        let full = dir.join(&entry.path);
        let ext = full.extension().and_then(|e| e.to_str()).unwrap_or("");
        if grammars::is_source_file(ext)
            && let Ok(rel) = full.strip_prefix(root)
        {
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            results.push((full, rel_str));
        }
    }
    Ok(())
}

fn list_md_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = match zacor_package::io::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(vec![]),
    };
    let mut files = Vec::new();
    for entry in entries {
        if entry.name.ends_with(".md") {
            files.push(dir.join(&entry.name));
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, Workspace) {
        let tmp = tempfile::TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        (tmp, ws)
    }

    #[test]
    fn path_accessors() {
        let (_tmp, ws) = setup();
        assert!(ws.topo_dir().ends_with("topo"));
        assert!(
            ws.pending_dir().ends_with("pending")
                || ws.pending_dir().to_string_lossy().contains("pending")
        );
    }

    #[test]
    fn is_initialized_true() {
        let (_tmp, ws) = setup();
        assert!(ws.is_initialized());
    }

    #[test]
    fn is_initialized_false() {
        let tmp = tempfile::TempDir::new().unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        assert!(!ws.is_initialized());
    }

    #[test]
    fn list_topo_files_empty() {
        let (_tmp, ws) = setup();
        assert!(ws.list_topo_files().unwrap().is_empty());
    }

    #[test]
    fn list_topo_files_finds_md() {
        let (tmp, ws) = setup();
        fs::write(
            tmp.path().join("topo/dispatch.md"),
            "# Dispatch\n\nRouting.\n",
        )
        .unwrap();
        fs::write(tmp.path().join("topo/README"), "ignore").unwrap();
        let files = ws.list_topo_files().unwrap();
        assert_eq!(files.len(), 1);
    }

    #[test]
    fn list_topo_files_missing_dir() {
        let tmp = tempfile::TempDir::new().unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        assert!(ws.list_topo_files().unwrap().is_empty());
    }

    #[test]
    fn list_changes_empty() {
        let (_tmp, ws) = setup();
        assert!(ws.list_changes().unwrap().is_empty());
    }

    #[test]
    fn list_changes_with_phase() {
        let (tmp, ws) = setup();
        let change_dir = tmp.path().join("pending/changes/fix-it");
        fs::create_dir_all(change_dir.join("deltas")).unwrap();
        let changes = ws.list_changes().unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].0, "fix-it");
        assert_eq!(changes[0].1, Phase::New);
    }

    #[test]
    fn list_changes_excludes_drafts() {
        let (_tmp, ws) = setup();
        let changes = ws.list_changes().unwrap();
        assert!(changes.iter().all(|(name, _)| name != "drafts"));
    }

    #[test]
    fn list_drafts_empty() {
        let (_tmp, ws) = setup();
        assert!(ws.list_drafts().unwrap().is_empty());
    }

    #[test]
    fn list_delta_files_missing_dir() {
        let (_tmp, ws) = setup();
        assert!(ws.list_delta_files("nonexistent").unwrap().is_empty());
    }

    #[test]
    fn read_topo_success() {
        let (tmp, ws) = setup();
        fs::write(
            tmp.path().join("topo/dispatch.md"),
            "# Dispatch\n\nRouting.\n\n## Invariants\n\n- **exit-codes**: MUST forward\n",
        )
        .unwrap();
        let doc = ws.read_topo("dispatch").unwrap();
        assert_eq!(doc.h1, "Dispatch");
    }

    #[test]
    fn read_topo_not_found() {
        let (_tmp, ws) = setup();
        assert!(ws.read_topo("nonexistent").is_err());
    }

    #[test]
    fn list_topo_names_sorted() {
        let (tmp, ws) = setup();
        fs::write(tmp.path().join("topo/zacor-wf.md"), "# Zacor Wf\n").unwrap();
        fs::write(tmp.path().join("topo/zacor.md"), "# Zacor\n").unwrap();
        fs::write(
            tmp.path().join("topo/zacor-package.md"),
            "# Zacor Package\n",
        )
        .unwrap();
        let names = ws.list_topo_names().unwrap();
        assert_eq!(names, vec!["zacor", "zacor-package", "zacor-wf"]);
    }

    #[test]
    fn topo_hierarchy_index_detection() {
        let (tmp, ws) = setup();
        fs::write(tmp.path().join("topo/zacor.md"), "# Zacor\n").unwrap();
        fs::write(
            tmp.path().join("topo/zacor-package.md"),
            "# Zacor Package\n",
        )
        .unwrap();
        fs::write(
            tmp.path().join("topo/zacor-package-build.md"),
            "# Zacor Package Build\n",
        )
        .unwrap();
        fs::write(tmp.path().join("topo/zacor-wf.md"), "# Zacor Wf\n").unwrap();

        assert!(ws.is_topo_index("zacor").unwrap());
        assert!(ws.is_topo_index("zacor-package").unwrap());
        assert!(!ws.is_topo_index("zacor-package-build").unwrap());
        assert!(!ws.is_topo_index("zacor-wf").unwrap());
    }

    #[test]
    fn topo_hierarchy_children() {
        let (tmp, ws) = setup();
        fs::write(tmp.path().join("topo/zacor.md"), "# Zacor\n").unwrap();
        fs::write(
            tmp.path().join("topo/zacor-package.md"),
            "# Zacor Package\n",
        )
        .unwrap();
        fs::write(
            tmp.path().join("topo/zacor-package-build.md"),
            "# Zacor Package Build\n",
        )
        .unwrap();
        fs::write(tmp.path().join("topo/zacor-wf.md"), "# Zacor Wf\n").unwrap();

        // zacor's direct children: zacor-package and zacor-wf (NOT zacor-package-build)
        let children = ws.topo_children("zacor").unwrap();
        assert_eq!(children, vec!["zacor-package", "zacor-wf"]);

        // zacor-package's direct children: zacor-package-build
        let children = ws.topo_children("zacor-package").unwrap();
        assert_eq!(children, vec!["zacor-package-build"]);

        // leaf has no children
        let children = ws.topo_children("zacor-wf").unwrap();
        assert!(children.is_empty());
    }

    #[test]
    fn topo_hierarchy_parent() {
        let (tmp, ws) = setup();
        fs::write(tmp.path().join("topo/zacor.md"), "# Zacor\n").unwrap();
        fs::write(
            tmp.path().join("topo/zacor-package.md"),
            "# Zacor Package\n",
        )
        .unwrap();
        fs::write(
            tmp.path().join("topo/zacor-package-build.md"),
            "# Zacor Package Build\n",
        )
        .unwrap();

        assert_eq!(ws.topo_parent("zacor-package-build").unwrap(), Some("zacor-package".to_string()));
        assert_eq!(ws.topo_parent("zacor-package").unwrap(), Some("zacor".to_string()));
        assert_eq!(ws.topo_parent("zacor").unwrap(), None);
    }

    #[test]
    fn summary_path_accessor() {
        let (_tmp, ws) = setup();
        let path = ws.summary_path("my-change");
        let s = path.to_string_lossy().replace('\\', "/");
        assert!(s.ends_with("pending/changes/my-change/summary.md"));
    }

    #[test]
    fn read_summary_not_found() {
        let (_tmp, ws) = setup();
        assert!(ws.read_summary("nonexistent").is_err());
    }

    #[test]
    fn read_summary_success() {
        let (tmp, ws) = setup();
        let change_dir = tmp.path().join("pending/changes/my-change");
        fs::create_dir_all(&change_dir).unwrap();
        fs::write(change_dir.join("summary.md"), "# Summary\n\nWhat was done.").unwrap();
        let content = ws.read_summary("my-change").unwrap();
        assert!(content.contains("What was done"));
    }

}
