use zacor_package::io::fs;
#[cfg(test)]
use std::fs as std_fs;

use super::Diagnostic;
use crate::parse::delta as delta_parse;
use crate::parse::topo as topo_parse;
use crate::workspace::Workspace;

pub fn validate_all(ws: &Workspace) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    let changes = match ws.list_changes() {
        Ok(c) => c,
        Err(_) => return diagnostics,
    };

    for (name, _phase) in changes {
        diagnostics.extend(validate_change(&name, ws));
    }

    diagnostics
}

fn validate_change(name: &str, ws: &Workspace) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    // Validate delta files
    let delta_files = ws.list_delta_files(name).unwrap_or_default();
    let topo_dir = ws.topo_dir();

    for path in delta_files {
        let delta_name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let rel = format!("pending/changes/{name}/deltas/{delta_name}");

        let content = match fs::read_string(&path) {
            Ok(c) => c,
            Err(e) => {
                diagnostics.push(Diagnostic::error(&rel, format!("cannot read: {e}")));
                continue;
            }
        };

        match delta_parse::parse(&content) {
            Ok(delta) => {
                let target_path = topo_dir.join(format!("{}.md", delta.target));
                if !fs::is_file(&target_path) {
                    diagnostics.push(Diagnostic::error(
                        &rel,
                        format!(
                            "delta target '{}' does not match any topo doc",
                            delta.target
                        ),
                    ));
                } else {
                    let target_content = fs::read_string(&target_path).unwrap_or_default();
                    if let Ok(topo_doc) = topo_parse::parse(&target_content) {
                        let topo_names: std::collections::HashSet<&str> = topo_doc
                            .all_invariants()
                            .iter()
                            .map(|i| i.name.as_str())
                            .collect();
                        for modified in &delta.modified {
                            if !topo_names.contains(modified.name.as_str()) {
                                diagnostics.push(Diagnostic::error(
                                    &rel,
                                    format!(
                                        "modify target '{}' not found in topo doc",
                                        modified.name
                                    ),
                                ));
                            }
                        }
                        for removed in &delta.removed {
                            if !topo_names.contains(removed.name.as_str()) {
                                diagnostics.push(Diagnostic::error(
                                    &rel,
                                    format!(
                                        "remove target '{}' not found in topo doc",
                                        removed.name
                                    ),
                                ));
                            }
                        }
                    }
                }
            }
            Err(e) => {
                diagnostics.push(Diagnostic::error(&rel, format!("parse error: {e}")));
            }
        }
    }

    diagnostics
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
    fn no_changes_no_errors() {
        let (_tmp, ws) = setup();
        let diags = validate_all(&ws);
        assert!(diags.is_empty());
    }

    #[test]
    fn valid_delta_no_errors() {
        let (tmp, ws) = setup();
        // Create topo doc
        std_fs::write(
            tmp.path().join("topo/dispatch.md"),
            "# Dispatch\n\nPipeline.\n\n## Invariants\n\n- **exit-codes**: MUST forward\n",
        )
        .unwrap();
        // Create change with valid delta
        let change = tmp.path().join("pending/changes/fix-it");
        std_fs::create_dir_all(change.join("deltas")).unwrap();
        std_fs::write(
            change.join("deltas/dispatch.md"),
            "---\ntarget: dispatch\n---\n- add new: MUST work\n",
        )
        .unwrap();

        let diags = validate_all(&ws);
        let errors: Vec<_> = diags
            .iter()
            .filter(|d| d.severity == super::super::Severity::Error)
            .collect();
        assert!(errors.is_empty(), "unexpected errors: {errors:?}");
    }

    #[test]
    fn delta_target_nonexistent() {
        let (tmp, ws) = setup();
        let change = tmp.path().join("pending/changes/fix-it");
        std_fs::create_dir_all(change.join("deltas")).unwrap();
        std_fs::write(
            change.join("deltas/nonexistent.md"),
            "---\ntarget: nonexistent\n---\n- add new: MUST work\n",
        )
        .unwrap();

        let diags = validate_all(&ws);
        assert!(
            diags
                .iter()
                .any(|d| d.message.contains("does not match any topo doc"))
        );
    }

    #[test]
    fn delta_modify_nonexistent_invariant() {
        let (tmp, ws) = setup();
        std_fs::write(
            tmp.path().join("topo/dispatch.md"),
            "# Dispatch\n\nPipeline.\n\n## Invariants\n\n- **exit-codes**: MUST forward\n",
        )
        .unwrap();
        let change = tmp.path().join("pending/changes/fix-it");
        std_fs::create_dir_all(change.join("deltas")).unwrap();
        std_fs::write(
            change.join("deltas/dispatch.md"),
            "---\ntarget: dispatch\n---\n- modify nonexistent: MUST fail\n",
        )
        .unwrap();

        let diags = validate_all(&ws);
        assert!(
            diags
                .iter()
                .any(|d| d.message.contains("modify target 'nonexistent' not found"))
        );
    }

    #[test]
    fn delta_remove_nonexistent_invariant() {
        let (tmp, ws) = setup();
        std_fs::write(
            tmp.path().join("topo/dispatch.md"),
            "# Dispatch\n\nPipeline.\n\n## Invariants\n\n- **exit-codes**: MUST forward\n",
        )
        .unwrap();
        let change = tmp.path().join("pending/changes/fix-it");
        std_fs::create_dir_all(change.join("deltas")).unwrap();
        std_fs::write(
            change.join("deltas/dispatch.md"),
            "---\ntarget: dispatch\n---\n- remove nonexistent\n",
        )
        .unwrap();

        let diags = validate_all(&ws);
        assert!(
            diags
                .iter()
                .any(|d| d.message.contains("remove target 'nonexistent' not found"))
        );
    }
}
