use serde_json::{Value, json};

use zacor_package::io::fs;

use crate::workspace::Workspace;

pub fn run(ws: &Workspace, change_name: &str, summary: &str) -> Result<Vec<Value>, String> {
    let change_dir = ws.change_dir(change_name);
    if !fs::is_dir(&change_dir) {
        return Err(format!("wf formalize: change '{change_name}' not found"));
    }

    // Ensure deltas/ subdir exists
    let deltas_dir = ws.deltas_dir(change_name);
    if !fs::is_dir(&deltas_dir) {
        fs::create_dir_all(&deltas_dir)
            .map_err(|e| format!("wf formalize: create deltas dir: {e}"))?;
    }

    // Write summary.md
    let summary_path = ws.summary_path(change_name);
    fs::write(&summary_path, summary.as_bytes())
        .map_err(|e| format!("wf formalize: write summary.md: {e}"))?;

    Ok(vec![json!({
        "name": change_name,
        "summary": zacor_package::path_str(&summary_path)
    })])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn setup_change(name: &str) -> (TempDir, Workspace) {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        crate::cmd::new::run(
            &Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf()),
            name,
        )
        .unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        (tmp, ws)
    }

    #[test]
    fn formalize_writes_summary() {
        let (tmp, ws) = setup_change("fix-it");
        let result = run(&ws, "fix-it", "# Summary\n\nFixed the thing.").unwrap();
        assert_eq!(result[0]["name"], "fix-it");

        let content =
            fs::read_to_string(tmp.path().join("pending/changes/fix-it/summary.md")).unwrap();
        assert!(content.contains("Fixed the thing"));
    }

    #[test]
    fn formalize_overwrites_existing_summary() {
        let (tmp, ws) = setup_change("fix-it");
        run(&ws, "fix-it", "First version.").unwrap();
        run(&ws, "fix-it", "Updated version.").unwrap();

        let content =
            fs::read_to_string(tmp.path().join("pending/changes/fix-it/summary.md")).unwrap();
        assert!(content.contains("Updated version"));
        assert!(!content.contains("First version"));
    }

    #[test]
    fn formalize_change_not_found() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        assert!(run(&ws, "nonexistent", "text").is_err());
    }
}
