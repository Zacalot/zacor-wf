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

        for (i, block) in doc.diagrams.iter().enumerate() {
            if let Some(err) = check_mermaid_syntax(block) {
                diagnostics.push(Diagnostic::error(
                    &rel,
                    format!("mermaid block {}: {err}", i + 1),
                ));
            }
        }
    }

    diagnostics
}

fn check_mermaid_syntax(block: &str) -> Option<String> {
    let trimmed = block.trim();
    if trimmed.is_empty() {
        return Some("empty mermaid block".to_string());
    }

    let first_line = trimmed.lines().next().unwrap_or("").trim();
    let first_word = first_line.split_whitespace().next().unwrap_or("");

    let known_types = [
        "graph",
        "flowchart",
        "sequenceDiagram",
        "classDiagram",
        "stateDiagram",
        "stateDiagram-v2",
        "erDiagram",
        "journey",
        "gantt",
        "pie",
        "gitgraph",
        "mindmap",
        "timeline",
        "quadrantChart",
        "C4Context",
        "C4Container",
        "C4Component",
        "C4Deployment",
        "sankey-beta",
        "xychart-beta",
        "block-beta",
    ];

    if !known_types.iter().any(|t| first_word == *t) {
        return Some(format!("unrecognized diagram type: '{first_word}'"));
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn valid_mermaid_passes() {
        assert!(check_mermaid_syntax("graph LR\n    A --> B\n").is_none());
    }

    #[test]
    fn empty_block_fails() {
        assert!(check_mermaid_syntax("").is_some());
    }

    #[test]
    fn unknown_type_fails() {
        let err = check_mermaid_syntax("badtype\n    A --> B\n").unwrap();
        assert!(err.contains("unrecognized"));
    }

    #[test]
    fn sequence_diagram_passes() {
        assert!(check_mermaid_syntax("sequenceDiagram\n    A->>B: msg\n").is_none());
    }

    #[test]
    fn validate_all_with_valid_mermaid() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();

        let topo = "# Dispatch\n\nRouting.\n\n## Diagram\n\n```mermaid\ngraph LR\n    A --> B\n```\n";
        std_fs::write(tmp.path().join("topo/dispatch.md"), topo).unwrap();

        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        let diags = validate_all(&ws);
        assert!(diags.is_empty());
    }
}
