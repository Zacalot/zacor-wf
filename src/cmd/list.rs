use serde_json::{Value, json};

use crate::workspace::Workspace;

pub fn run(ws: &Workspace, topo: bool, changes: bool, drafts: bool) -> Result<Vec<Value>, String> {
    let mut records = Vec::new();

    let show_all = !topo && !changes && !drafts;

    if topo || show_all {
        for path in ws.list_topo_files()? {
            let name = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            records.push(json!({
                "name": name,
                "kind": "topo",
                "detail": ""
            }));
        }
    }

    if changes || show_all {
        for (name, phase) in ws.list_changes()? {
            records.push(json!({
                "name": name,
                "kind": "change",
                "detail": phase.as_str()
            }));
        }
    }

    if drafts || show_all {
        for name in ws.list_drafts()? {
            records.push(json!({
                "name": name,
                "kind": "draft",
                "detail": ""
            }));
        }
    }

    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn setup() -> (TempDir, Workspace) {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        (tmp, ws)
    }

    #[test]
    fn list_topo_filter() {
        let (tmp, ws) = setup();
        fs::write(
            tmp.path().join("topo/dispatch.md"),
            "---\nsubsystem: dispatch\n---\n# Dispatch\n",
        )
        .unwrap();

        let result = run(&ws, true, false, false).unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0]["kind"], "topo");
        assert_eq!(result[0]["name"], "dispatch");
    }

    #[test]
    fn list_changes_filter() {
        let (tmp, ws) = setup();
        let change_dir = tmp.path().join("pending/changes/fix-it");
        fs::create_dir_all(&change_dir).unwrap();

        let result = run(&ws, false, true, false).unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0]["kind"], "change");
        assert_eq!(result[0]["name"], "fix-it");
    }

    #[test]
    fn list_drafts_filter() {
        let (tmp, ws) = setup();
        fs::write(tmp.path().join("pending/drafts/idea.md"), "rough notes").unwrap();

        let result = run(&ws, false, false, true).unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0]["kind"], "draft");
    }

    #[test]
    fn list_all_when_no_filter() {
        let (tmp, ws) = setup();
        fs::write(
            tmp.path().join("topo/dispatch.md"),
            "---\nsubsystem: dispatch\n---\n# Dispatch\n",
        )
        .unwrap();
        fs::create_dir_all(tmp.path().join("pending/changes/fix-it")).unwrap();

        let result = run(&ws, false, false, false).unwrap();
        assert!(result.len() >= 2);
    }
}
