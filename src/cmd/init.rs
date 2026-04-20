use serde_json::{Value, json};
use std::path::Path;

use zacor_package::io::fs;
#[cfg(test)]
use std::fs as std_fs;

pub fn run(data_dir: &Path, _features: &str) -> Result<Vec<Value>, String> {
    let dirs = [
        "topo",
        "pending/changes",
        "pending/drafts",
        "archive",
    ];

    for dir in &dirs {
        let path = data_dir.join(dir);
        if !fs::exists(&path).unwrap_or(false) {
            fs::create_dir_all(&path)
                .map_err(|e| format!("wf init: failed to create {dir}: {e}"))?;
        }
    }

    Ok(vec![json!({
        "status": "initialized",
        "features": "none"
    })])
}

/// Full init with skill generation.
///
/// `project_root` is where to create the project. For production use, the caller
/// passes cwd so init always creates "right here" regardless of dispatcher discovery.
pub fn run_with_skills(project_root: &Path, features_arg: &str) -> Result<Vec<Value>, String> {
    let data_dir = project_root.join(".zr").join("wf");
    zacor_package::ensure_data_dir_at(&data_dir).map_err(|e| format!("wf init: {e}"))?;
    run(&data_dir, features_arg)?;

    let feature_names = resolve_features(features_arg, project_root)?;

    let features_str = if feature_names.is_empty() {
        "none".to_string()
    } else {
        let skills = crate::skill_templates::all();
        let agents = crate::agent_templates::all();
        zacor_package::skills::generate(project_root, &feature_names, "wf", &skills, &agents)?;
        feature_names.join(", ")
    };

    Ok(vec![json!({
        "status": "initialized",
        "features": features_str
    })])
}

fn resolve_features(arg: &str, root: &Path) -> Result<Vec<String>, String> {
    if arg == "auto" {
        Ok(zacor_package::skills::FEATURES
            .iter()
            .filter(|feature| fs::is_dir(root.join(feature.dir)))
            .map(|feature| feature.name.to_string())
            .collect())
    } else {
        let features = arg
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        zacor_package::skills::validate_features(&features)?;
        Ok(features)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn init_creates_structure() {
        let tmp = TempDir::new().unwrap();
        let data_dir = tmp.path();

        let result = run(data_dir, "auto");
        assert!(result.is_ok());

        assert!(data_dir.join("topo").is_dir());
        assert!(data_dir.join("pending/changes").is_dir());
        assert!(data_dir.join("pending/drafts").is_dir());
        assert!(data_dir.join("archive").is_dir());
    }

    #[test]
    fn init_idempotent() {
        let tmp = TempDir::new().unwrap();
        let data_dir = tmp.path();

        run(data_dir, "auto").unwrap();
        run(data_dir, "auto").unwrap();

        assert!(data_dir.join("topo").is_dir());
    }

    #[test]
    fn init_returns_status() {
        let tmp = TempDir::new().unwrap();
        let result = run(tmp.path(), "auto").unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0]["status"], "initialized");
    }

    #[test]
    fn init_with_skills_auto_detect() {
        let tmp = TempDir::new().unwrap();
        std_fs::create_dir_all(tmp.path().join(".claude")).unwrap();

        let result = run_with_skills(tmp.path(), "auto").unwrap();
        assert_eq!(result[0]["features"], "claude-code");
        assert!(tmp.path().join(".claude/skills").is_dir());
        assert!(tmp.path().join(".zr/wf").is_dir());
    }

    #[test]
    fn init_with_skills_explicit() {
        let tmp = TempDir::new().unwrap();

        let result = run_with_skills(tmp.path(), "claude-code,gemini").unwrap();
        assert!(
            result[0]["features"]
                .as_str()
                .unwrap()
                .contains("claude-code")
        );
        assert!(tmp.path().join(".claude/skills").is_dir());
        assert!(tmp.path().join(".gemini/skills").is_dir());
    }

    #[test]
    fn init_with_skills_no_features() {
        let tmp = TempDir::new().unwrap();

        let result = run_with_skills(tmp.path(), "auto").unwrap();
        assert_eq!(result[0]["features"], "none");
    }

    #[test]
    fn init_succeeds_without_zr_dir() {
        let tmp = TempDir::new().unwrap();
        // No .zr/ exists — run_with_skills creates it via ensure_data_dir_at

        let result = run_with_skills(tmp.path(), "auto");
        assert!(result.is_ok());

        let data_dir = tmp.path().join(".zr/wf");
        assert!(data_dir.is_dir());
        assert!(data_dir.join(".local").is_dir());
        assert!(tmp.path().join(".gitignore").is_file());
    }

    #[test]
    fn init_with_skills_rejects_invalid_feature() {
        let tmp = TempDir::new().unwrap();
        let err = run_with_skills(tmp.path(), "claude-code,vscode").unwrap_err();
        assert!(err.contains("Unknown feature 'vscode'"));
    }

    #[test]
    fn resolve_features_auto_detects_multiple_supported_dirs() {
        let tmp = TempDir::new().unwrap();
        std_fs::create_dir_all(tmp.path().join(".claude")).unwrap();
        std_fs::create_dir_all(tmp.path().join(".gemini")).unwrap();

        let features = resolve_features("auto", tmp.path()).unwrap();
        assert_eq!(features, vec!["claude-code", "gemini"]);
    }
}
