use serde_json::{Value, json};

use zacor_package::io::fs;

use crate::parse::delta as delta_parse;
use crate::workspace::Workspace;

pub fn run(ws: &Workspace, change_name: &str) -> Result<Vec<Value>, String> {
    let change_dir = ws.change_dir(change_name);
    if !fs::is_dir(&change_dir) {
        return Err(format!("wf reconcile: change '{change_name}' not found"));
    }

    let delta_files = ws.list_delta_files(change_name)?;
    if delta_files.is_empty() {
        return Err(format!(
            "wf reconcile: no deltas in change '{change_name}'"
        ));
    }

    let mut records = Vec::new();

    for path in delta_files {
        let delta = ws.read_delta(&path)?;
        let topo_path = ws.topo_dir().join(format!("{}.md", delta.target));

        if !fs::is_file(&topo_path) {
            return Err(format!(
                "wf reconcile: target topo doc '{}' not found",
                delta.target
            ));
        }

        let topo_content =
            fs::read_string(&topo_path).map_err(|e| format!("wf reconcile: {e}"))?;

        let merged = apply_delta(&topo_content, &delta)?;
        fs::write(&topo_path, merged.as_bytes()).map_err(|e| format!("wf reconcile: {e}"))?;

        records.push(json!({
            "target": delta.target,
            "added": delta.added.len(),
            "modified": delta.modified.len(),
            "removed": delta.removed.len()
        }));
    }

    Ok(records)
}

/// Apply a delta to topo markdown content, returning the updated content.
pub fn apply_delta(
    topo_content: &str,
    delta: &delta_parse::DeltaFile,
) -> Result<String, String> {
    let mut lines: Vec<String> = topo_content.lines().map(String::from).collect();

    // Remove
    for removed in &delta.removed {
        lines.retain(|line| {
            if line.trim_start().starts_with("- **") {
                !line.contains(&format!("**{}**", removed.name))
            } else {
                true
            }
        });
    }

    // Modify
    for modified in &delta.modified {
        for line in &mut lines {
            if line.trim_start().starts_with("- **")
                && line.contains(&format!("**{}**", modified.name))
            {
                *line = format!("- **{}**: {}", modified.name, modified.statement);
                break;
            }
        }
    }

    // Add (insert before end of ## Invariants section)
    if !delta.added.is_empty() {
        let inv_section_end = find_invariants_section_end(&lines);
        let insert_pos = inv_section_end.unwrap_or(lines.len());
        for (i, added) in delta.added.iter().enumerate() {
            lines.insert(
                insert_pos + i,
                format!("- **{}**: {}", added.name, added.statement),
            );
        }
    }

    Ok(lines.join("\n"))
}

fn find_invariants_section_end(lines: &[String]) -> Option<usize> {
    let mut in_invariants = false;
    for (i, line) in lines.iter().enumerate() {
        if line.starts_with("## Invariants") {
            in_invariants = true;
            continue;
        }
        if in_invariants && line.starts_with("## ") {
            return Some(i);
        }
    }
    if in_invariants {
        return Some(lines.len());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn setup_with_topo(topo_content: &str) -> (TempDir, Workspace) {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        fs::write(tmp.path().join("topo/dispatch.md"), topo_content).unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        (tmp, ws)
    }

    #[test]
    fn reconcile_applies_deltas() {
        let (tmp, ws) = setup_with_topo(
            "# Dispatch\n\nPipeline.\n\n## Invariants\n\n- **old-inv**: MUST be old\n- **keep**: MUST stay\n",
        );

        let change = tmp.path().join("pending/changes/fix-it");
        fs::create_dir_all(change.join("deltas")).unwrap();
        fs::write(
            change.join("deltas/dispatch.md"),
            "---\ntarget: dispatch\n---\n- add new-inv: MUST be new\n- remove old-inv\n",
        )
        .unwrap();

        let result = run(&ws, "fix-it").unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0]["target"], "dispatch");
        assert_eq!(result[0]["added"], 1);
        assert_eq!(result[0]["removed"], 1);

        let updated = fs::read_to_string(tmp.path().join("topo/dispatch.md")).unwrap();
        assert!(updated.contains("new-inv"));
        assert!(!updated.contains("old-inv"));
        assert!(updated.contains("keep"));
    }

    #[test]
    fn reconcile_modifies_invariant() {
        let (tmp, ws) = setup_with_topo(
            "# Dispatch\n\nPipeline.\n\n## Invariants\n\n- **exit-codes**: MUST forward exit codes\n",
        );

        let change = tmp.path().join("pending/changes/fix-it");
        fs::create_dir_all(change.join("deltas")).unwrap();
        fs::write(
            change.join("deltas/dispatch.md"),
            "---\ntarget: dispatch\n---\n- modify exit-codes: MUST forward exit codes unchanged from child processes\n",
        )
        .unwrap();

        run(&ws, "fix-it").unwrap();

        let updated = fs::read_to_string(tmp.path().join("topo/dispatch.md")).unwrap();
        assert!(updated.contains("unchanged from child processes"));
    }

    #[test]
    fn reconcile_no_deltas_error() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let change = tmp.path().join("pending/changes/fix-it");
        fs::create_dir_all(&change).unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());

        let result = run(&ws, "fix-it");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("no deltas"));
    }

    #[test]
    fn reconcile_missing_target_error() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let change = tmp.path().join("pending/changes/fix-it");
        fs::create_dir_all(change.join("deltas")).unwrap();
        fs::write(
            change.join("deltas/missing.md"),
            "---\ntarget: nonexistent\n---\n- add test: MUST work\n",
        )
        .unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());

        let result = run(&ws, "fix-it");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("not found"));
    }

    #[test]
    fn reconcile_change_not_found() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        assert!(run(&ws, "nonexistent").is_err());
    }

    #[test]
    fn apply_delta_adds_before_next_section() {
        let topo = "# Test\n\nOverview.\n\n## Invariants\n\n- **existing**: MUST exist\n\n## Diagram\n";
        let delta = delta_parse::DeltaFile {
            target: "test".to_string(),
            frontmatter: Default::default(),
            added: vec![delta_parse::DeltaEntry {
                name: "new".to_string(),
                statement: "MUST be new".to_string(),
            }],
            modified: vec![],
            removed: vec![],
        };

        let result = apply_delta(topo, &delta).unwrap();
        assert!(result.contains("- **new**: MUST be new"));
        // New invariant should appear before ## Diagram
        let new_pos = result.find("**new**").unwrap();
        let diagram_pos = result.find("## Diagram").unwrap();
        assert!(new_pos < diagram_pos);
    }
}
