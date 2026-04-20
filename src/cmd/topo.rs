use serde_json::{Value, json};
use zacor_package::io::fs;

use crate::parse::topo as topo_parse;
use crate::render::mermaid;
use crate::workspace::{self, Workspace};

pub fn list(ws: &Workspace) -> Result<Vec<Value>, String> {
    let mut records = Vec::new();

    for path in ws.list_topo_files()? {
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();

        let content = fs::read_string(&path).map_err(|e| format!("wf topo list: {e}"))?;

        match topo_parse::parse(&content) {
            Ok(doc) => {
                records.push(json!({
                    "name": name,
                    "invariants": doc.invariant_count(),
                    "files": doc.file_count(),
                    "diagrams": doc.diagrams.len(),
                    "kind": if doc.is_index() { "index" } else { "leaf" }
                }));
            }
            Err(_) => {
                records.push(json!({
                    "name": name,
                    "invariants": 0,
                    "files": 0,
                    "diagrams": 0,
                    "kind": "unknown"
                }));
            }
        }
    }

    Ok(records)
}

pub fn show(ws: &Workspace, name: &str) -> Result<Vec<Value>, String> {
    let doc = ws.read_topo(name)?;
    let path = ws.topo_dir().join(format!("{name}.md"));
    let content = fs::read_string(&path).map_err(|e| format!("wf topo show: {e}"))?;

    Ok(vec![json!({
        "name": name,
        "content": content,
        "invariants": doc.invariant_count(),
        "files": doc.file_count(),
        "diagrams": doc.diagrams.len(),
        "kind": if doc.is_index() { "index" } else { "leaf" }
    })])
}

pub fn tree(ws: &Workspace, root: Option<&str>) -> Result<Vec<Value>, String> {
    let names = ws.list_topo_names()?;

    // Validate root exists before anything else
    if let Some(r) = root {
        if !names.iter().any(|n| n == r) {
            return Err(format!("wf topo tree: '{r}' not found"));
        }
    }

    if names.is_empty() {
        return Ok(vec![]);
    }

    let mut lines = Vec::new();

    let roots: Vec<&str> = if let Some(r) = root {
        vec![r]
    } else {
        names
            .iter()
            .filter(|n| workspace::topo_find_parent(n, &names).is_none())
            .map(|n| n.as_str())
            .collect()
    };

    for root_name in roots {
        walk_tree(ws, root_name, &names, 0, &mut lines)?;
    }

    Ok(lines.into_iter().map(|line| json!({"line": line})).collect())
}

fn walk_tree(
    ws: &Workspace,
    name: &str,
    all_names: &[String],
    depth: usize,
    lines: &mut Vec<String>,
) -> Result<(), String> {
    let indent = "  ".repeat(depth);
    lines.push(format!("{indent}{name}"));

    // List invariants under this node
    let invariants = ws
        .read_topo(name)
        .map(|doc| doc.all_invariants().into_iter().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    let child_indent = "  ".repeat(depth + 1);
    for inv in &invariants {
        lines.push(format!("{child_indent}{name}/{}", inv.name));
    }

    let children = workspace::topo_find_children(name, all_names);
    for child in children {
        walk_tree(ws, &child, all_names, depth + 1, lines)?;
    }

    Ok(())
}

pub fn dump(ws: &Workspace, names: &[String]) -> Result<Vec<Value>, String> {
    if names.is_empty() {
        return Err("wf topo dump: at least one topo name required".to_string());
    }

    let project_root = ws.project_root();
    let mut output = String::new();
    let mut seen_files = std::collections::BTreeSet::new();
    let mut all_file_refs: Vec<(String, String)> = Vec::new();

    for name in names {
        let topo_path = ws.topo_dir().join(format!("{name}.md"));
        if !fs::is_file(&topo_path) {
            return Err(format!("wf topo dump: topo doc '{name}' not found"));
        }
        let content =
            fs::read_string(&topo_path).map_err(|e| format!("wf topo dump: {e}"))?;

        output.push_str(&format!("=== topo: {name} ===\n"));
        output.push_str(&content);
        if !content.ends_with('\n') {
            output.push('\n');
        }
        output.push('\n');

        if let Ok(doc) = topo_parse::parse(&content) {
            for file_ref in &doc.files {
                let path = file_ref.path.trim();
                if seen_files.insert(path.to_string()) {
                    all_file_refs.push((path.to_string(), name.clone()));
                }
            }
        }
    }

    for (path, owner) in &all_file_refs {
        let full_path = project_root.join(path);
        output.push_str(&format!("=== file: {path} (from {owner}) ===\n"));
        match fs::read_string(&full_path) {
            Ok(file_content) => {
                output.push_str(&file_content);
                if !file_content.ends_with('\n') {
                    output.push('\n');
                }
            }
            Err(e) => {
                output.push_str(&format!("<error reading file: {e}>\n"));
            }
        }
        output.push('\n');
    }

    Ok(vec![json!({ "body": output })])
}

pub fn render(ws: &Workspace, name: Option<&str>) -> Result<Vec<Value>, String> {
    let to_json = |results: Vec<mermaid::RenderedDiagram>| -> Vec<Value> {
        results
            .iter()
            .map(|r| {
                json!({
                    "source": r.source_file,
                    "output": r.output_path,
                    "section": r.section,
                })
            })
            .collect()
    };

    if let Some(topo_name) = name {
        let topo_path = ws.topo_dir().join(format!("{topo_name}.md"));
        if !fs::is_file(&topo_path) {
            return Err(format!("wf topo render: topo doc '{topo_name}' not found"));
        }
        let results = mermaid::render_file(&topo_path, &ws.topo_dir())?;
        Ok(to_json(results))
    } else {
        let results = mermaid::render_all(&ws.topo_dir())?;
        Ok(to_json(results))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn setup_with_topo() -> (TempDir, Workspace) {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let content = "# Dispatch\n\nRouting.\n\n## Invariants\n\n- **exit-codes**: MUST forward exit codes\n\n## Files\n\n- `src/dispatch.rs` — main dispatch module\n";
        fs::write(tmp.path().join("topo/dispatch.md"), content).unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        (tmp, ws)
    }

    #[test]
    fn topo_list_returns_metadata() {
        let (_tmp, ws) = setup_with_topo();
        let result = list(&ws).unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0]["name"], "dispatch");
        assert_eq!(result[0]["invariants"], 1);
        assert_eq!(result[0]["files"], 1);
        assert_eq!(result[0]["kind"], "leaf");
    }

    #[test]
    fn topo_show_returns_content() {
        let (_tmp, ws) = setup_with_topo();
        let result = show(&ws, "dispatch").unwrap();
        assert_eq!(result[0]["name"], "dispatch");
        assert!(result[0]["content"].as_str().unwrap().contains("Dispatch"));
        assert_eq!(result[0]["invariants"], 1);
    }

    #[test]
    fn topo_show_not_found() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        let result = show(&ws, "nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn topo_tree_hierarchy() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        fs::write(
            tmp.path().join("topo/zacor.md"),
            "# Zacor\n\nRoot.\n\n## Invariants\n\n- **workspace-deps**: MUST use workspace deps\n",
        )
        .unwrap();
        fs::write(
            tmp.path().join("topo/zacor-package.md"),
            "# Zacor Package\n\nPackages.\n\n## Invariants\n\n- **lib-plus-bin**: MUST have lib+bin\n- **thin-main**: MUST be thin\n",
        )
        .unwrap();
        fs::write(
            tmp.path().join("topo/zacor-package-build.md"),
            "# Zacor Package Build\n\nBuild system.\n",
        )
        .unwrap();
        fs::write(
            tmp.path().join("topo/zacor-wf.md"),
            "# Zacor Wf\n\nWorkflow.\n",
        )
        .unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());

        let result = tree(&ws, None).unwrap();
        let lines: Vec<&str> = result.iter().map(|r| r["line"].as_str().unwrap()).collect();
        // Pre-order: zacor, its invariant, children...
        assert_eq!(lines[0], "zacor");
        assert_eq!(lines[1], "  zacor/workspace-deps");
        assert_eq!(lines[2], "  zacor-package");
        assert_eq!(lines[3], "    zacor-package/lib-plus-bin");
        assert_eq!(lines[4], "    zacor-package/thin-main");
        assert_eq!(lines[5], "    zacor-package-build");
        assert_eq!(lines[6], "  zacor-wf");
    }

    #[test]
    fn topo_tree_with_root() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        fs::write(tmp.path().join("topo/zacor.md"), "# Zacor\n\nRoot.\n").unwrap();
        fs::write(
            tmp.path().join("topo/zacor-package.md"),
            "# Zacor Package\n\nPkgs.\n",
        )
        .unwrap();
        fs::write(
            tmp.path().join("topo/zacor-package-build.md"),
            "# Zacor Package Build\n\nBuild.\n",
        )
        .unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());

        let result = tree(&ws, Some("zacor-package")).unwrap();
        let lines: Vec<&str> = result.iter().map(|r| r["line"].as_str().unwrap()).collect();
        assert_eq!(lines[0], "zacor-package");
        assert_eq!(lines[1], "  zacor-package-build");
    }

    #[test]
    fn topo_tree_not_found() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());

        let result = tree(&ws, Some("nonexistent"));
        assert!(result.is_err());
    }

    #[test]
    fn topo_tree_empty() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());

        let result = tree(&ws, None).unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn topo_list_empty() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        let result = list(&ws).unwrap();
        assert!(result.is_empty());
    }

    #[test]
    #[ignore = "requires capability peer (host's render.mermaid)"]
    fn topo_render_all() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let topo = "# Dispatch\n\nRouting.\n\n## Diagram\n\n```mermaid\ngraph LR\n    A --> B\n```\n";
        fs::write(tmp.path().join("topo/dispatch.md"), topo).unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());

        let result = render(&ws, None).unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0]["source"], "dispatch");
    }

    #[test]
    #[ignore = "requires capability peer (host's render.mermaid)"]
    fn topo_render_by_name() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let topo = "# Dispatch\n\nRouting.\n\n## Diagram\n\n```mermaid\ngraph LR\n    A --> B\n```\n";
        fs::write(tmp.path().join("topo/dispatch.md"), topo).unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());

        let result = render(&ws, Some("dispatch")).unwrap();
        assert_eq!(result.len(), 1);
        assert!(tmp.path().join("topo/dispatch.svg").is_file());
    }

    #[test]
    fn topo_dump_includes_doc_and_files() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();

        let src_path = tmp.path().join("src/foo.rs");
        fs::create_dir_all(src_path.parent().unwrap()).unwrap();
        fs::write(&src_path, "fn foo() {}\n").unwrap();

        let topo = "# Dispatch\n\nRouting.\n\n## Invariants\n\n- **test**: MUST work\n\n## Diagram\n\n```mermaid\ngraph LR\n    A --> B\n```\n\n## Files\n\n- `src/foo.rs` — the foo function\n";
        fs::write(tmp.path().join("topo/dispatch.md"), topo).unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());

        let result = dump(&ws, &["dispatch".to_string()]).unwrap();
        let body = result[0]["body"].as_str().unwrap();
        assert!(body.contains("=== topo: dispatch ==="));
        assert!(body.contains("# Dispatch"));
        assert!(body.contains("=== file: src/foo.rs (from dispatch) ==="));
        assert!(body.contains("fn foo() {}"));
    }

    #[test]
    fn topo_dump_deduplicates_files() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();

        let src_path = tmp.path().join("src/shared.rs");
        fs::create_dir_all(src_path.parent().unwrap()).unwrap();
        fs::write(&src_path, "shared code\n").unwrap();

        let topo_a = "# A\n\nA.\n\n## Diagram\n\n```mermaid\ngraph LR\n    X --> Y\n```\n\n## Files\n\n- `src/shared.rs` — shared module\n";
        let topo_b = "# B\n\nB.\n\n## Diagram\n\n```mermaid\ngraph LR\n    X --> Y\n```\n\n## Files\n\n- `src/shared.rs` — shared module\n";
        fs::write(tmp.path().join("topo/a.md"), topo_a).unwrap();
        fs::write(tmp.path().join("topo/b.md"), topo_b).unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());

        let result = dump(&ws, &["a".to_string(), "b".to_string()]).unwrap();
        let body = result[0]["body"].as_str().unwrap();
        let file_section_count = body.matches("=== file: src/shared.rs").count();
        assert_eq!(file_section_count, 1, "file should appear only once");
        assert!(body.contains("(from a)"), "first occurrence should mark 'a' as owner");
    }

    #[test]
    fn topo_dump_empty_names_errors() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        assert!(dump(&ws, &[]).is_err());
    }

    #[test]
    fn topo_dump_not_found() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        assert!(dump(&ws, &["nonexistent".to_string()]).is_err());
    }

    #[test]
    fn topo_render_not_found() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        assert!(render(&ws, Some("nonexistent")).is_err());
    }
}
