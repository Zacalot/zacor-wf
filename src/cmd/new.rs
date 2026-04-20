use serde_json::{Value, json};

use zacor_package::io::fs;

use crate::workspace::Workspace;

pub fn run(ws: &Workspace, name: &str) -> Result<Vec<Value>, String> {
    if name.is_empty() {
        return Err("wf new: name is required".to_string());
    }

    let change_dir = ws.change_dir(name);

    if fs::exists(&change_dir).unwrap_or(false) {
        return Err(format!("wf new: change '{name}' already exists"));
    }

    fs::create_dir_all(change_dir.join("deltas"))
        .map_err(|e| format!("wf new: failed to create {}: {e}", change_dir.display()))?;

    Ok(vec![json!({
        "name": name,
        "path": zacor_package::path_str(&change_dir)
    })])
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn setup() -> (TempDir, Workspace) {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        (tmp, ws)
    }

    #[test]
    fn new_creates_directory_with_deltas() {
        let (tmp, ws) = setup();
        let result = run(&ws, "add-clipboard").unwrap();
        assert!(tmp.path().join("pending/changes/add-clipboard").is_dir());
        assert!(tmp.path().join("pending/changes/add-clipboard/deltas").is_dir());
        assert_eq!(result[0]["name"], "add-clipboard");
    }

    #[test]
    fn new_rejects_duplicate() {
        let (_tmp, ws) = setup();
        run(&ws, "add-clipboard").unwrap();
        let result = run(&ws, "add-clipboard");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("already exists"));
    }

    #[test]
    fn new_rejects_empty_name() {
        let (_tmp, ws) = setup();
        let result = run(&ws, "");
        assert!(result.is_err());
    }
}
