use serde_json::{Value, json};
use zacor_package::io::fs;

#[cfg(test)]
use std::fs as std_fs;

use crate::workspace::Workspace;

pub fn run(ws: &Workspace) -> Result<Vec<Value>, String> {
    if !ws.is_initialized() {
        return Ok(vec![json!({
            "initialized": "false",
            "topo_docs": 0,
            "invariants": 0,
            "drafts": 0,
            "changes": [],
            "archived": 0
        })]);
    }

    let mut topo_count = 0;
    let mut invariant_count = 0;
    for path in ws.list_topo_files()? {
        topo_count += 1;
        if let Ok(content) = fs::read_string(&path) {
            if let Ok(doc) = crate::parse::topo::parse(&content) {
                invariant_count += doc.invariant_count();
            }
        }
    }

    let draft_count = ws.list_drafts()?.len();

    let changes: Vec<Value> = ws
        .list_changes()?
        .into_iter()
        .map(|(name, phase)| json!({ "name": name, "phase": phase.as_str() }))
        .collect();

    let archived_count = count_entries(&ws.archive_dir());

    Ok(vec![json!({
        "initialized": "true",
        "topo_docs": topo_count,
        "invariants": invariant_count,
        "drafts": draft_count,
        "changes": changes,
        "archived": archived_count
    })])
}

fn count_entries(dir: &std::path::Path) -> usize {
    if !fs::is_dir(dir) {
        return 0;
    }
    fs::read_dir(dir).map(|entries| entries.len()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn setup_initialized() -> (TempDir, Workspace) {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        (tmp, ws)
    }

    #[test]
    fn status_uninitialized() {
        let tmp = TempDir::new().unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        let result = run(&ws).unwrap();
        assert_eq!(result[0]["initialized"], "false");
    }

    #[test]
    fn status_initialized_empty() {
        let (_tmp, ws) = setup_initialized();
        let result = run(&ws).unwrap();
        assert_eq!(result[0]["initialized"], "true");
        assert_eq!(result[0]["topo_docs"], 0);
    }

    #[test]
    fn status_with_topo_doc() {
        let (tmp, ws) = setup_initialized();
        let topo_content =
            "# Dispatch\n\nRouting.\n\n## Invariants\n\n- **test**: MUST work\n";
        std_fs::write(tmp.path().join("topo/dispatch.md"), topo_content).unwrap();

        let result = run(&ws).unwrap();
        assert_eq!(result[0]["topo_docs"], 1);
        assert_eq!(result[0]["invariants"], 1);
    }

    #[test]
    fn status_with_pending_change() {
        let (tmp, ws) = setup_initialized();
        let change_dir = tmp.path().join("pending/changes/add-clipboard");
        std_fs::create_dir_all(change_dir.join("deltas")).unwrap();

        let result = run(&ws).unwrap();
        let changes = result[0]["changes"].as_array().unwrap();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0]["name"], "add-clipboard");
        assert_eq!(changes[0]["phase"], "new");
    }
}
