//! Parser for delta files.
//!
//! Delta files describe changes to topo invariants. Format:
//! ```text
//! ---
//! target: <topo-name>
//! ---
//! - add <name>: <statement>
//! - modify <name>: <new-statement>
//! - remove <name>
//! ```

use std::collections::BTreeMap;

use super::frontmatter;

#[derive(Debug, Clone)]
pub struct DeltaFile {
    pub target: String,
    pub frontmatter: BTreeMap<String, String>,
    pub added: Vec<DeltaEntry>,
    pub modified: Vec<DeltaEntry>,
    pub removed: Vec<DeltaEntry>,
}

#[derive(Debug, Clone)]
pub struct DeltaEntry {
    pub name: String,
    pub statement: String,
}

pub fn parse(content: &str) -> Result<DeltaFile, String> {
    let (fm, body) = frontmatter::extract(content).ok_or("missing YAML frontmatter")?;

    let target = fm
        .get("target")
        .ok_or("frontmatter missing 'target' field")?
        .clone();

    let mut added = Vec::new();
    let mut modified = Vec::new();
    let mut removed = Vec::new();

    for line in body.lines() {
        let trimmed = line.trim();
        let Some(after_dash) = trimmed.strip_prefix("- ") else {
            continue;
        };

        if let Some(rest) = after_dash.strip_prefix("add ") {
            let (name, statement) = split_name_statement(rest);
            added.push(DeltaEntry { name, statement });
        } else if let Some(rest) = after_dash.strip_prefix("modify ") {
            let (name, statement) = split_name_statement(rest);
            modified.push(DeltaEntry { name, statement });
        } else if let Some(rest) = after_dash.strip_prefix("remove ") {
            let (name, statement) = split_name_statement(rest);
            removed.push(DeltaEntry { name, statement });
        }
    }

    Ok(DeltaFile {
        target,
        frontmatter: fm,
        added,
        modified,
        removed,
    })
}

/// Split "name: statement" or "name" into (name, statement).
fn split_name_statement(s: &str) -> (String, String) {
    if let Some((name, statement)) = s.split_once(':') {
        (name.trim().to_string(), statement.trim().to_string())
    } else {
        (s.trim().to_string(), String::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_DELTA: &str = "\
---
target: dispatch
---
- add clipboard-support: MUST support clipboard operations
- modify forward-exit-codes: MUST forward exit codes unchanged from child processes
- remove legacy-fallback
";

    #[test]
    fn parse_delta_target() {
        let delta = parse(SAMPLE_DELTA).unwrap();
        assert_eq!(delta.target, "dispatch");
    }

    #[test]
    fn parse_delta_added() {
        let delta = parse(SAMPLE_DELTA).unwrap();
        assert_eq!(delta.added.len(), 1);
        assert_eq!(delta.added[0].name, "clipboard-support");
        assert!(delta.added[0].statement.contains("MUST"));
    }

    #[test]
    fn parse_delta_modified() {
        let delta = parse(SAMPLE_DELTA).unwrap();
        assert_eq!(delta.modified.len(), 1);
        assert_eq!(delta.modified[0].name, "forward-exit-codes");
    }

    #[test]
    fn parse_delta_removed() {
        let delta = parse(SAMPLE_DELTA).unwrap();
        assert_eq!(delta.removed.len(), 1);
        assert_eq!(delta.removed[0].name, "legacy-fallback");
        assert!(delta.removed[0].statement.is_empty());
    }

    #[test]
    fn parse_delta_remove_with_reason() {
        let input = "---\ntarget: test\n---\n- remove old-thing: no longer needed\n";
        let delta = parse(input).unwrap();
        assert_eq!(delta.removed[0].name, "old-thing");
        assert_eq!(delta.removed[0].statement, "no longer needed");
    }

    #[test]
    fn parse_delta_missing_target() {
        let input = "---\nother: value\n---\n- add test: MUST work\n";
        assert!(parse(input).is_err());
    }

    #[test]
    fn parse_delta_missing_frontmatter() {
        let input = "- add test: MUST work\n";
        assert!(parse(input).is_err());
    }

    #[test]
    fn parse_delta_ignores_non_action_lines() {
        let input = "---\ntarget: test\n---\nSome explanation.\n\n- add new: MUST work\n- not an action\n";
        let delta = parse(input).unwrap();
        assert_eq!(delta.added.len(), 1);
    }
}
