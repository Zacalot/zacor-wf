use std::collections::HashSet;

use zacor_package::io::fs;
#[cfg(test)]
use std::fs as std_fs;

use super::Diagnostic;
use crate::parse::topo as topo_parse;
use crate::workspace::{self, Workspace};

pub fn validate_all(ws: &Workspace) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    let files = match ws.list_topo_files() {
        Ok(f) => f,
        Err(_) => return diagnostics,
    };

    let all_names = ws.list_topo_names().unwrap_or_default();

    // Root topo index requirement: topo.md should exist
    if !all_names.is_empty() && !all_names.iter().any(|n| n == "topo") {
        diagnostics.push(Diagnostic::warning(
            "topo/",
            "missing root topo.md — every project should have a topo.md root index",
        ));
    }

    for path in files {
        let filename = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let rel = format!("topo/{}.md", filename);

        // Naming convention: must be "topo" or start with "topo-"
        if filename != "topo" && !filename.starts_with("topo-") {
            diagnostics.push(Diagnostic::warning(
                &rel,
                format!(
                    "topo filename '{filename}' should be 'topo' or have 'topo-' prefix"
                ),
            ));
        }

        let content = match fs::read_string(&path) {
            Ok(c) => c,
            Err(e) => {
                diagnostics.push(Diagnostic::error(&rel, format!("cannot read: {e}")));
                continue;
            }
        };

        diagnostics.extend(validate_one(&rel, &filename, &content, &all_names));
    }

    diagnostics
}

pub(crate) fn validate_one(
    rel_path: &str,
    filename: &str,
    content: &str,
    all_names: &[String],
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    let doc = match topo_parse::parse(content) {
        Ok(d) => d,
        Err(e) => {
            diagnostics.push(Diagnostic::error(rel_path, e));
            return diagnostics;
        }
    };

    // H1 must match filename (strip topo- prefix for comparison)
    let h1_slug = slugify(&doc.h1);
    let name_for_h1 = if filename == "topo" {
        filename.to_string()
    } else {
        filename.strip_prefix("topo-").unwrap_or(filename).to_string()
    };
    if h1_slug != name_for_h1 {
        diagnostics.push(Diagnostic::error(
            rel_path,
            format!(
                "H1 '{}' does not match filename '{}' (slugified: '{}', expected: '{}')",
                doc.h1, filename, h1_slug, name_for_h1
            ),
        ));
    }

    // Summary should not be empty
    if doc.summary.is_empty() {
        diagnostics.push(Diagnostic::warning(
            rel_path,
            "missing summary paragraph after H1",
        ));
    }

    // Invariant checks
    let mut seen_names = HashSet::new();
    for inv in doc.all_invariants() {
        if inv.keyword.is_empty() {
            diagnostics.push(Diagnostic::error(
                rel_path,
                format!("invariant '{}' missing RFC 2119 keyword", inv.name),
            ));
        }
        if !seen_names.insert(&inv.name) {
            diagnostics.push(Diagnostic::error(
                rel_path,
                format!("duplicate invariant name '{}'", inv.name),
            ));
        }
        if !is_kebab_case(&inv.name) {
            diagnostics.push(Diagnostic::warning(
                rel_path,
                format!(
                    "invariant '{}' is not kebab-case (expected lowercase with hyphens)",
                    inv.name
                ),
            ));
        }
    }

    // Diagram required
    if doc.diagrams.is_empty() {
        diagnostics.push(Diagnostic::error(
            rel_path,
            "topo doc has no ## Diagram section with a mermaid block",
        ));
    }

    // Index/leaf consistency
    let is_index_by_hierarchy = workspace::topo_is_index(filename, all_names);
    let is_index_by_content = doc.is_index();

    if is_index_by_hierarchy && doc.has_files() {
        diagnostics.push(Diagnostic::warning(
            rel_path,
            "index topo doc has ## Files section (expected ## Glossary / ## Relations instead)",
        ));
    }

    if is_index_by_hierarchy && !is_index_by_content && !doc.has_files() {
        diagnostics.push(Diagnostic::info(
            rel_path,
            "index topo doc has no ## Glossary or ## Relations section",
        ));
    }

    diagnostics
}

fn slugify(s: &str) -> String {
    crate::parse::common::slugify(s)
}

fn is_kebab_case(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !s.starts_with('-')
        && !s.ends_with('-')
        && !s.contains("--")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn setup_topo(content: &str) -> (TempDir, Workspace) {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        std_fs::write(tmp.path().join("topo/dispatch.md"), content).unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        (tmp, ws)
    }

    #[test]
    fn valid_topo_no_errors() {
        let (_tmp, ws) = setup_topo(
            "# Dispatch\n\nRouting.\n\n## Invariants\n\n- **exit-codes**: MUST forward\n\n## Diagram\n\n```mermaid\ngraph LR\n    A --> B\n```\n",
        );
        let diags = validate_all(&ws);
        assert!(
            diags
                .iter()
                .all(|d| d.severity != super::super::Severity::Error)
        );
    }

    #[test]
    fn h1_mismatch_error() {
        let (_tmp, ws) = setup_topo(
            "# Wrong Name\n\nSummary.\n\n## Invariants\n\n- **test**: MUST work\n",
        );
        let diags = validate_all(&ws);
        assert!(
            diags
                .iter()
                .any(|d| d.message.contains("does not match filename"))
        );
    }

    #[test]
    fn duplicate_name_error() {
        let (_tmp, ws) = setup_topo(
            "# Dispatch\n\nSummary.\n\n## Invariants\n\n- **dup**: MUST a\n- **dup**: MUST b\n",
        );
        let diags = validate_all(&ws);
        assert!(diags.iter().any(|d| d.message.contains("duplicate")));
    }

    #[test]
    fn missing_summary_warning() {
        let (_tmp, ws) = setup_topo(
            "# Dispatch\n\n## Invariants\n\n- **test**: MUST work\n",
        );
        let diags = validate_all(&ws);
        assert!(diags.iter().any(|d| d.message.contains("missing summary")));
    }

    #[test]
    fn non_kebab_invariant_warning() {
        let (_tmp, ws) = setup_topo(
            "# Dispatch\n\nRouting.\n\n## Invariants\n\n- **Not_Kebab**: MUST work\n",
        );
        let diags = validate_all(&ws);
        assert!(diags.iter().any(|d| d.message.contains("not kebab-case")));
    }

    #[test]
    fn kebab_case_validation() {
        assert!(is_kebab_case("exit-codes"));
        assert!(is_kebab_case("simple"));
        assert!(is_kebab_case("a-b-c"));
        assert!(is_kebab_case("v2-support"));
        assert!(!is_kebab_case("CamelCase"));
        assert!(!is_kebab_case("snake_case"));
        assert!(!is_kebab_case("-leading"));
        assert!(!is_kebab_case("trailing-"));
        assert!(!is_kebab_case("double--dash"));
        assert!(!is_kebab_case(""));
    }

    #[test]
    fn missing_diagram_error() {
        let (_tmp, ws) = setup_topo(
            "# Dispatch\n\nRouting.\n\n## Invariants\n\n- **exit-codes**: MUST forward\n",
        );
        let diags = validate_all(&ws);
        assert!(diags.iter().any(|d| d.message.contains("no ## Diagram")));
    }

    #[test]
    fn missing_root_topo_warning() {
        let (_tmp, ws) = setup_topo(
            "# Dispatch\n\nRouting.\n\n## Invariants\n\n- **exit-codes**: MUST forward\n",
        );
        let diags = validate_all(&ws);
        assert!(diags.iter().any(|d| d.message.contains("missing root topo.md")));
    }

    #[test]
    fn non_prefixed_filename_warning() {
        let (_tmp, ws) = setup_topo(
            "# Dispatch\n\nRouting.\n\n## Invariants\n\n- **exit-codes**: MUST forward\n",
        );
        let diags = validate_all(&ws);
        assert!(diags.iter().any(|d| d.message.contains("should be 'topo' or have 'topo-' prefix")));
    }

    #[test]
    fn properly_named_topo_no_naming_warnings() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        std_fs::write(
            tmp.path().join("topo/topo.md"),
            "# Topo\n\nProject root.\n",
        )
        .unwrap();
        std_fs::write(
            tmp.path().join("topo/topo-echo.md"),
            "# Echo\n\nEcho.\n\n## Invariants\n\n- **passthrough**: MUST pass\n",
        )
        .unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        let diags = validate_all(&ws);
        assert!(!diags.iter().any(|d| d.message.contains("topo-' prefix")));
        assert!(!diags.iter().any(|d| d.message.contains("missing root topo.md")));
    }

    #[test]
    fn index_with_files_warning() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        // zacor is an index because zacor-wf exists
        std_fs::write(
            tmp.path().join("topo/zacor.md"),
            "# Zacor\n\nOverview.\n\n## Files\n\n- `src/main.rs` — entry\n",
        )
        .unwrap();
        std_fs::write(
            tmp.path().join("topo/zacor-wf.md"),
            "# Zacor Wf\n\nWorkflow.\n",
        )
        .unwrap();

        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        let diags = validate_all(&ws);
        assert!(diags.iter().any(|d| {
            d.file.contains("zacor.md") && d.message.contains("index topo doc has ## Files")
        }));
    }
}
