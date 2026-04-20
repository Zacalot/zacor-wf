use serde_json::{Value, json};

use crate::workspace::Workspace;

pub fn run(ws: &Workspace) -> Result<(Vec<Value>, i32), String> {
    let diags_json = crate::cmd::validate::run(ws)?;

    let mut errors = 0;
    let mut warnings = 0;

    for diag in &diags_json {
        match diag["severity"].as_str() {
            Some("ERROR") => errors += 1,
            Some("WARNING") => warnings += 1,
            _ => {}
        }
    }

    let exit_code = if errors > 0 {
        1
    } else if warnings > 0 {
        2
    } else {
        0
    };

    let status = match exit_code {
        0 => "clean",
        1 => "errors",
        2 => "warnings",
        _ => "unknown",
    };

    let record = json!({
        "errors": errors,
        "warnings": warnings,
        "status": status
    });

    Ok((vec![record], exit_code))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn check_clean_exit_0() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());

        let (result, code) = run(&ws).unwrap();
        assert_eq!(code, 0);
        assert_eq!(result[0]["status"], "clean");
    }

    #[test]
    fn check_errors_exit_1() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();

        let topo = "# Wrong\n\nSummary.\n\n## Invariants\n\n- **t**: MUST work\n";
        fs::write(tmp.path().join("topo/dispatch.md"), topo).unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());

        let (result, code) = run(&ws).unwrap();
        assert_eq!(code, 1);
        assert_eq!(result[0]["status"], "errors");
    }

    #[test]
    fn check_warnings_exit_2() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();

        let topo =
            "# Dispatch\n\nRouting.\n\n## Invariants\n\n- **test**: MUST work\n\n## Diagram\n\n```mermaid\ngraph LR\n    A --> B\n```\n";
        fs::write(tmp.path().join("topo/dispatch.md"), topo).unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());

        let (result, code) = run(&ws).unwrap();
        assert_eq!(code, 2);
        assert_eq!(result[0]["status"], "warnings");
    }
}
