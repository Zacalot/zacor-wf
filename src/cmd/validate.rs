use serde_json::Value;

use crate::validate;
use crate::workspace::Workspace;

pub fn run(ws: &Workspace) -> Result<Vec<Value>, String> {
    let mut all_diags = Vec::new();

    all_diags.extend(validate::topo::validate_all(ws));
    all_diags.extend(validate::refs::validate_all(ws));
    all_diags.extend(validate::crosslinks::validate_all(ws));
    all_diags.extend(validate::mermaid::validate_all(ws));
    all_diags.extend(validate::change::validate_all(ws));

    all_diags.extend(validate::skills::validate_all(ws));

    Ok(all_diags.iter().map(|d| d.to_json()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn validate_clean_project() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());

        let result = run(&ws).unwrap();
        assert!(result.iter().all(|r| r["severity"] != "ERROR"));
    }

    #[test]
    fn validate_reports_errors() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();

        let topo = "# Dispatch\n\nRouting.\n\n## Files\n\n- `src/missing.rs` — does not exist\n";
        fs::write(tmp.path().join("topo/dispatch.md"), topo).unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());

        let result = run(&ws).unwrap();
        assert!(result.iter().any(|r| r["severity"] == "ERROR"));
    }
}
