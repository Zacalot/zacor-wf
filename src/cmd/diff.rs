use serde_json::{Value, json};

use zacor_package::io::fs;

use crate::workspace::Workspace;

pub fn run(ws: &Workspace, change_name: &str) -> Result<Vec<Value>, String> {
    let change_dir = ws.change_dir(change_name);
    if !fs::is_dir(&change_dir) {
        return Err(format!("wf diff: change '{change_name}' not found"));
    }

    let delta_files = ws.list_delta_files(change_name)?;
    if delta_files.is_empty() {
        return Ok(vec![json!({
            "target": "",
            "action": "info",
            "name": "",
            "detail": "no deltas in this change"
        })]);
    }

    let mut records = Vec::new();

    for path in delta_files {
        let delta = ws.read_delta(&path)?;

        for added in &delta.added {
            records.push(json!({
                "target": delta.target,
                "action": "ADDED",
                "name": added.name,
                "detail": added.statement
            }));
        }

        for modified in &delta.modified {
            records.push(json!({
                "target": delta.target,
                "action": "MODIFIED",
                "name": modified.name,
                "detail": modified.statement
            }));
        }

        for removed in &delta.removed {
            records.push(json!({
                "target": delta.target,
                "action": "REMOVED",
                "name": removed.name,
                "detail": removed.statement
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

    #[test]
    fn diff_no_deltas() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        fs::create_dir_all(tmp.path().join("pending/changes/fix-it")).unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());

        let result = run(&ws, "fix-it").unwrap();
        assert_eq!(result[0]["action"], "info");
    }

    #[test]
    fn diff_with_deltas() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let change = tmp.path().join("pending/changes/fix-it");
        fs::create_dir_all(change.join("deltas")).unwrap();
        fs::write(
            change.join("deltas/dispatch.md"),
            "---\ntarget: dispatch\n---\n- add new: MUST work\n- remove old\n",
        ).unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());

        let result = run(&ws, "fix-it").unwrap();
        assert_eq!(result.len(), 2);
        assert!(result.iter().any(|r| r["action"] == "ADDED"));
        assert!(result.iter().any(|r| r["action"] == "REMOVED"));
    }

    #[test]
    fn diff_change_not_found() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        assert!(run(&ws, "nonexistent").is_err());
    }
}
