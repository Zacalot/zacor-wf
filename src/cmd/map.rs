use serde_json::{Value, json};

use zacor_package::io::fs;

use crate::map::extract;
use crate::workspace::Workspace;

pub fn run(
    ws: &Workspace,
    path: Option<&str>,
    topo: Option<&str>,
) -> Result<Vec<Value>, String> {
    let mut paths: Vec<String> = Vec::new();

    if let Some(topo_ref) = topo {
        let doc = ws
            .read_topo(topo_ref)
            .map_err(|_| format!("wf map: topo doc '{topo_ref}' not found"))?;

        for file_ref in &doc.files {
            if fs::exists(ws.project_root().join(&file_ref.path)).unwrap_or(false) {
                paths.push(file_ref.path.clone());
            }
        }
    } else {
        let target = path.unwrap_or("");
        let target_path = if target.is_empty() {
            ws.project_root().to_path_buf()
        } else {
            ws.project_root().join(target)
        };

        if fs::is_file(&target_path) {
            let rel = if target.is_empty() {
                target_path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string()
            } else {
                target.to_string()
            };
            paths.push(rel);
        } else if fs::is_dir(&target_path) {
            let walked = ws.walk_source_files()?;
            if target.is_empty() {
                for (_abs, rel) in walked {
                    paths.push(rel);
                }
            } else {
                let prefix = format!("{}/", target.trim_end_matches('/'));
                for (_abs, rel) in walked {
                    if rel.starts_with(&prefix) || rel == target {
                        paths.push(rel);
                    }
                }
            }
        } else {
            return Err(format!("wf map: path '{target}' not found"));
        }
    }

    let mut records = Vec::new();
    for rel_path in &paths {
        let full = ws.project_root().join(rel_path);
        if !fs::is_file(&full) {
            continue;
        }
        for decl in extract::extract_file(&full, rel_path) {
            records.push(json!({
                "file": decl.file,
                "kind": decl.kind,
                "name": decl.name,
                "signature": decl.signature,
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

    fn setup_with_source() -> (TempDir, Workspace) {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();

        fs::create_dir_all(tmp.path().join("src")).unwrap();
        fs::write(
            tmp.path().join("src/lib.rs"),
            "pub fn hello() -> &'static str { \"hello\" }\npub struct Config { pub name: String }\n",
        ).unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        (tmp, ws)
    }

    #[test]
    #[ignore = "requires capability peer (host's parse.tree-sitter)"]
    fn map_file_path() {
        let (_tmp, ws) = setup_with_source();
        let result = run(&ws, Some("src/lib.rs"), None).unwrap();
        assert!(!result.is_empty());
        assert!(result.iter().any(|r| r["name"] == "hello"));
    }

    #[test]
    #[ignore = "requires capability peer (host's parse.tree-sitter + fs.walk)"]
    fn map_directory_path() {
        let (_tmp, ws) = setup_with_source();
        let result = run(&ws, Some("src"), None).unwrap();
        assert!(!result.is_empty());
    }

    #[test]
    #[ignore = "requires capability peer (host's parse.tree-sitter + fs.walk)"]
    fn map_no_args_walks_project() {
        let (_tmp, ws) = setup_with_source();
        let result = run(&ws, None, None).unwrap();
        assert!(!result.is_empty());
    }

    #[test]
    #[ignore = "requires capability peer (host's parse.tree-sitter)"]
    fn map_topo_mode() {
        let (tmp, ws) = setup_with_source();

        let topo = "# App\n\nApplication.\n\n## Files\n\n- `src/lib.rs` — main lib\n";
        fs::write(tmp.path().join("topo/app.md"), topo).unwrap();

        let result = run(&ws, None, Some("app")).unwrap();
        assert!(!result.is_empty());
    }
}
