use std::collections::{HashMap, HashSet};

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

    let mut topo_invariants: HashSet<String> = HashSet::new();

    for path in &files {
        let subsystem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();

        let content = match fs::read_string(path) {
            Ok(c) => c,
            Err(e) => {
                let rel = format!("topo/{subsystem}.md");
                diagnostics.push(Diagnostic::warning(&rel, format!("cannot read: {e}")));
                continue;
            }
        };

        let doc = match topo_parse::parse(&content) {
            Ok(d) => d,
            Err(e) => {
                let rel = format!("topo/{subsystem}.md");
                diagnostics.push(Diagnostic::warning(&rel, format!("parse error: {e}")));
                continue;
            }
        };

        for inv in doc.all_invariants() {
            topo_invariants.insert(format!("{}/{}", subsystem, inv.name));
        }
    }

    let code_invariants = scan_source_invariants(ws);

    for topo_id in &topo_invariants {
        if !code_invariants.contains_key(topo_id) {
            let parts: Vec<&str> = topo_id.splitn(2, '/').collect();
            let file = format!("topo/{}.md", parts.first().unwrap_or(&""));
            diagnostics.push(Diagnostic::warning(
                file,
                format!("invariant '{topo_id}' has no wf:invariant link in source code"),
            ));
        }
    }

    for (code_id, source_file) in &code_invariants {
        if !topo_invariants.contains(code_id) {
            diagnostics.push(Diagnostic::warning(
                source_file,
                format!("wf:invariant '{code_id}' not found in any topo doc"),
            ));
        }
    }

    diagnostics
}

fn scan_source_invariants(ws: &Workspace) -> HashMap<String, String> {
    let mut found = HashMap::new();
    let files = match ws.walk_source_files() {
        Ok(f) => f,
        Err(_) => return found,
    };
    for (abs_path, rel_path) in files {
        let content = match fs::read_string(&abs_path) {
            Ok(c) => c,
            Err(_) => continue,
        };
        for line in content.lines() {
            if let Some(id) = extract_invariant_comment(line) {
                found.insert(id, rel_path.clone());
            }
        }
    }
    found
}

fn extract_invariant_comment(line: &str) -> Option<String> {
    let trimmed = line.trim();
    let prefix = "// wf:invariant ";
    if let Some(rest) = trimmed.strip_prefix(prefix) {
        let id = rest.trim();
        if id.contains('/') && !id.is_empty() {
            return Some(id.to_string());
        }
    }
    let hash_prefix = "# wf:invariant ";
    if let Some(rest) = trimmed.strip_prefix(hash_prefix) {
        let id = rest.trim();
        if id.contains('/') && !id.is_empty() {
            return Some(id.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn extract_comment_rust() {
        assert_eq!(
            extract_invariant_comment("// wf:invariant dispatch/exit-codes"),
            Some("dispatch/exit-codes".to_string())
        );
    }

    #[test]
    fn extract_comment_python() {
        assert_eq!(
            extract_invariant_comment("# wf:invariant dispatch/exit-codes"),
            Some("dispatch/exit-codes".to_string())
        );
    }

    #[test]
    fn extract_comment_no_slash() {
        assert_eq!(extract_invariant_comment("// wf:invariant no-slash"), None);
    }

    #[test]
    fn unlinked_invariant_warning() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();

        let topo = "# Dispatch\n\nRouting.\n\n## Invariants\n\n- **exit-codes**: MUST forward\n";
        std_fs::write(tmp.path().join("topo/dispatch.md"), topo).unwrap();

        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        let diags = validate_all(&ws);
        assert!(
            diags
                .iter()
                .any(|d| d.message.contains("no wf:invariant link"))
        );
    }

    #[test]
    fn dangling_code_link_warning() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();

        let topo = "# Dispatch\n\nNothing.\n";
        std_fs::write(tmp.path().join("topo/dispatch.md"), topo).unwrap();

        std_fs::create_dir_all(tmp.path().join("src")).unwrap();
        std_fs::write(
            tmp.path().join("src/test.rs"),
            "// wf:invariant dispatch/old-thing\nfn test() {}\n",
        )
        .unwrap();

        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        let diags = validate_all(&ws);
        assert!(
            diags
                .iter()
                .any(|d| d.message.contains("not found in any topo doc"))
        );
    }
}
