use zacor_package::io::fs;
#[cfg(test)]
use std::fs as std_fs;

use super::Diagnostic;
use crate::parse::topo as topo_parse;
use crate::workspace::Workspace;

pub fn validate_all(ws: &Workspace) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    let files = match ws.list_topo_files() {
        Ok(f) => f,
        Err(_) => return diagnostics,
    };

    for path in files {
        let filename = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let rel = format!("topo/{}.md", filename);

        let content = match fs::read_string(&path) {
            Ok(c) => c,
            Err(e) => {
                diagnostics.push(Diagnostic::warning(&rel, format!("cannot read: {e}")));
                continue;
            }
        };

        let doc = match topo_parse::parse(&content) {
            Ok(d) => d,
            Err(e) => {
                diagnostics.push(Diagnostic::warning(&rel, format!("parse error: {e}")));
                continue;
            }
        };

        for file_ref in &doc.files {
            if !fs::exists(ws.project_root().join(&file_ref.path)).unwrap_or(false) {
                diagnostics.push(Diagnostic::error(
                    &rel,
                    format!("file path does not exist: {}", file_ref.path),
                ));
            }
        }
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn valid_file_ref_no_error() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();

        std_fs::create_dir_all(tmp.path().join("src")).unwrap();
        std_fs::write(tmp.path().join("src/dispatch.rs"), "").unwrap();

        let topo = "# Dispatch\n\nRouting.\n\n## Files\n\n- `src/dispatch.rs` — main module\n";
        std_fs::write(tmp.path().join("topo/dispatch.md"), topo).unwrap();

        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        let diags = validate_all(&ws);
        assert!(diags.is_empty());
    }

    #[test]
    fn dead_file_ref_error() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();

        let topo = "# Dispatch\n\nRouting.\n\n## Files\n\n- `src/nonexistent.rs` — missing\n";
        std_fs::write(tmp.path().join("topo/dispatch.md"), topo).unwrap();

        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        let diags = validate_all(&ws);
        assert_eq!(diags.len(), 1);
        assert!(diags[0].message.contains("does not exist"));
    }

    #[test]
    fn index_doc_no_file_refs() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();

        let topo = "# Package\n\nOverview.\n\n## Glossary\n\n- **Receipt** — metadata\n\n## Relations\n\n- zacor-dispatch — consumes defs\n";
        std_fs::write(tmp.path().join("topo/package.md"), topo).unwrap();

        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        let diags = validate_all(&ws);
        assert!(diags.is_empty());
    }
}
