//! Parser for topo documentation files.
//!
//! Topo files are markdown with a fixed section structure:
//! - H1 title + summary paragraph
//! - `## Design` (optional, may contain H3 subsections)
//! - `## Invariants` (bold kebab-name + RFC 2119 keyword)
//! - `## Diagram` (inline mermaid blocks)
//! - `## Files` (leaf topo: backtick paths with descriptions)
//! - `## Glossary` (index topo: bold terms with definitions)
//! - `## Relations` (index topo: links to peer topo files)
//!
//! No YAML frontmatter. Name is derived from the filename by the caller.

#[derive(Debug, Clone)]
pub struct TopoDoc {
    pub h1: String,
    pub summary: String,
    pub design: Option<DesignSection>,
    pub invariants: Vec<Invariant>,
    pub diagrams: Vec<String>,
    pub files: Vec<FileRef>,
    pub glossary: Vec<GlossaryEntry>,
    pub relations: Vec<Relation>,
}

#[derive(Debug, Clone)]
pub struct DesignSection {
    pub overview: String,
    pub subsections: Vec<DesignSubsection>,
}

#[derive(Debug, Clone)]
pub struct DesignSubsection {
    pub heading: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct Invariant {
    pub name: String,
    pub keyword: String,
    pub statement: String,
}

#[derive(Debug, Clone)]
pub struct FileRef {
    pub path: String,
    pub description: String,
}

#[derive(Debug, Clone)]
pub struct GlossaryEntry {
    pub term: String,
    pub definition: String,
}

#[derive(Debug, Clone)]
pub struct Relation {
    pub target: String,
    pub description: String,
}

impl TopoDoc {
    pub fn invariant_count(&self) -> usize {
        self.invariants.len()
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    pub fn all_invariants(&self) -> &[Invariant] {
        &self.invariants
    }

    pub fn all_file_paths(&self) -> Vec<&str> {
        self.files.iter().map(|f| f.path.as_str()).collect()
    }

    pub fn has_glossary(&self) -> bool {
        !self.glossary.is_empty()
    }

    pub fn has_relations(&self) -> bool {
        !self.relations.is_empty()
    }

    pub fn has_files(&self) -> bool {
        !self.files.is_empty()
    }

    pub fn is_index(&self) -> bool {
        self.has_glossary() || self.has_relations()
    }
}

pub fn parse(content: &str) -> Result<TopoDoc, String> {
    let mut h1 = String::new();
    let mut summary_lines: Vec<&str> = Vec::new();
    let mut sections: Vec<(String, String)> = Vec::new();

    let mut state = State::BeforeH1;
    let mut section_buf = String::new();

    for line in content.lines() {
        match &state {
            State::BeforeH1 => {
                if is_h1(line) {
                    h1 = line[2..].trim().to_string();
                    state = State::Summary;
                }
            }
            State::Summary => {
                if is_h2(line) {
                    let heading = line[3..].trim().to_string();
                    state = State::InSection(heading);
                    section_buf.clear();
                } else {
                    summary_lines.push(line);
                }
            }
            State::InSection(heading) => {
                if is_h2(line) {
                    sections.push((heading.clone(), section_buf.clone()));
                    let new_heading = line[3..].trim().to_string();
                    state = State::InSection(new_heading);
                    section_buf.clear();
                } else {
                    if !section_buf.is_empty() {
                        section_buf.push('\n');
                    }
                    section_buf.push_str(line);
                }
            }
        }
    }

    if let State::InSection(heading) = state {
        sections.push((heading, section_buf));
    }

    if h1.is_empty() {
        return Err("missing H1 heading".to_string());
    }

    let summary = summary_lines.join("\n").trim().to_string();

    let mut doc = TopoDoc {
        h1,
        summary,
        design: None,
        invariants: Vec::new(),
        diagrams: Vec::new(),
        files: Vec::new(),
        glossary: Vec::new(),
        relations: Vec::new(),
    };

    for (heading, body) in &sections {
        match heading.as_str() {
            "Design" => doc.design = Some(parse_design(body)),
            "Invariants" => doc.invariants = parse_invariants(body),
            "Diagram" => doc.diagrams = extract_mermaid_blocks(body),
            "Files" => doc.files = parse_files(body),
            "Glossary" => doc.glossary = parse_glossary(body),
            "Relations" => doc.relations = parse_relations(body),
            _ => {}
        }
    }

    Ok(doc)
}

enum State {
    BeforeH1,
    Summary,
    InSection(String),
}

fn is_h1(line: &str) -> bool {
    line.starts_with("# ") && !line.starts_with("## ")
}

fn is_h2(line: &str) -> bool {
    line.starts_with("## ") && !line.starts_with("### ")
}

// --- Section parsers ---

fn parse_design(body: &str) -> DesignSection {
    let mut overview_lines: Vec<&str> = Vec::new();
    let mut subsections = Vec::new();
    let mut current_h3: Option<String> = None;
    let mut h3_lines: Vec<&str> = Vec::new();

    for line in body.lines() {
        if line.starts_with("### ") {
            if let Some(heading) = current_h3.take() {
                subsections.push(DesignSubsection {
                    heading,
                    content: h3_lines.join("\n").trim().to_string(),
                });
                h3_lines.clear();
            }
            current_h3 = Some(line[4..].trim().to_string());
        } else if current_h3.is_some() {
            h3_lines.push(line);
        } else {
            overview_lines.push(line);
        }
    }

    if let Some(heading) = current_h3 {
        subsections.push(DesignSubsection {
            heading,
            content: h3_lines.join("\n").trim().to_string(),
        });
    }

    DesignSection {
        overview: overview_lines.join("\n").trim().to_string(),
        subsections,
    }
}

fn parse_invariants(body: &str) -> Vec<Invariant> {
    body.lines().filter_map(parse_invariant_line).collect()
}

pub fn parse_invariant_line(line: &str) -> Option<Invariant> {
    let (name, rest) = super::common::extract_bold_entry(line)?;
    if rest.is_empty() {
        return None;
    }
    let keyword = find_rfc2119_keyword(&rest)?;
    Some(Invariant {
        name,
        keyword: keyword.to_string(),
        statement: rest,
    })
}

fn extract_mermaid_blocks(body: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut in_mermaid = false;
    let mut buf = String::new();

    for line in body.lines() {
        if in_mermaid {
            if line.trim() == "```" {
                blocks.push(buf.clone());
                buf.clear();
                in_mermaid = false;
            } else {
                buf.push_str(line);
                buf.push('\n');
            }
        } else if line.trim().starts_with("```mermaid") {
            in_mermaid = true;
            buf.clear();
        }
    }

    blocks
}

fn parse_files(body: &str) -> Vec<FileRef> {
    let mut files = Vec::new();
    for line in body.lines() {
        if let Some((path, rest)) = super::common::extract_backtick_entry(line) {
            let desc = rest
                .trim_start_matches('—')
                .trim_start_matches("--")
                .trim();
            files.push(FileRef {
                path,
                description: desc.to_string(),
            });
        }
    }
    files
}

fn parse_glossary(body: &str) -> Vec<GlossaryEntry> {
    let mut entries = Vec::new();
    for line in body.lines() {
        if let Some((term, rest)) = super::common::extract_bold_entry(line) {
            entries.push(GlossaryEntry {
                term,
                definition: rest,
            });
        }
    }
    entries
}

fn parse_relations(body: &str) -> Vec<Relation> {
    let mut relations = Vec::new();
    for line in body.lines() {
        if let Some((target, description)) = super::common::extract_dash_entry(line) {
            relations.push(Relation {
                target,
                description,
            });
        }
    }
    relations
}

const RFC2119_KEYWORDS: &[&str] = &[
    "MUST NOT",
    "SHALL NOT",
    "SHOULD NOT",
    "MUST",
    "SHALL",
    "SHOULD",
    "MAY",
];

fn find_rfc2119_keyword(text: &str) -> Option<&'static str> {
    for kw in RFC2119_KEYWORDS {
        if text.contains(kw) {
            return Some(kw);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIMPLE_LEAF: &str = "\
# Echo Package

The simplest command package. Takes a text argument and emits it as a single record.

## Invariants

- **single-record-output**: echo MUST emit exactly one record per invocation
- **passthrough**: The output text field MUST equal the input text argument unchanged

## Diagram

```mermaid
flowchart LR
    A[text arg] --> B[echo] --> C[EchoRecord]
```

## Files

- `packages/echo/src/lib.rs` — echo function, EchoRecord struct
- `packages/echo/src/main.rs` — thin wrapper calling run_record
";

    const COMPLEX_LEAF: &str = "\
# Dispatch

Core execution pipeline of zr.

## Design

### Pipeline Phases

1. Resolve — load receipt from store
2. Parse — build clap command dynamically
3. Execute — inject env vars, route execution

### Execution Modes

- Protocol — spawn child, JSONL over stdio
- Service — connect TCP to daemon
- Legacy — env vars + raw stdout

## Invariants

- **receipt-required**: Dispatch MUST fail with an actionable hint if no receipt exists
- **mode-priority**: Mode resolution MUST follow: receipt mode > execution.default > command fallback
- **exit-code-passthrough**: Dispatch MUST return the child process exit code to the caller

## Diagram

```mermaid
flowchart TD
    entry[zr pkg args] --> resolve[Resolve]
    resolve --> parse[Parse via clap]
    parse --> mode{Mode?}
    mode --> proto[Protocol]
    mode --> svc[Service]
    mode --> leg[Legacy]
```

## Files

- `crates/zacor/src/dispatch/mod.rs` — resolve, execute, mode resolution
- `crates/zacor/src/dispatch/clap_builder.rs` — builds clap Command from PackageDefinition
- `crates/zacor/src/dispatch/session.rs` — protocol session loop
";

    const INDEX_DOC: &str = "\
# Package

The package system bridges Rust crate definitions and zacor's runtime registry.

## Design

The system has three main concerns: build-time codegen, the SDK types, and runtime installation.

## Invariants

- **workspace-deps**: All packages MUST use workspace dependencies for shared crates
- **lib-plus-bin**: Every package MUST have both lib.rs and main.rs

## Diagram

```mermaid
flowchart TD
    SDK --> BUILD --> YAML --> INSTALL --> REG
```

## Glossary

- **Receipt** — metadata record for an installed package
- **Store** — packages directory containing installed artifacts

## Relations

- zacor-dispatch — consumes package definitions for CLI building
- zacor-protocol — protocol packages communicate via the module protocol
";

    #[test]
    fn parse_simple_leaf() {
        let doc = parse(SIMPLE_LEAF).unwrap();
        assert_eq!(doc.h1, "Echo Package");
        assert!(doc.summary.contains("simplest command"));
        assert!(doc.design.is_none());
        assert_eq!(doc.invariants.len(), 2);
        assert_eq!(doc.diagrams.len(), 1);
        assert_eq!(doc.files.len(), 2);
        assert!(doc.glossary.is_empty());
        assert!(doc.relations.is_empty());
        assert!(!doc.is_index());
    }

    #[test]
    fn parse_complex_leaf_with_design() {
        let doc = parse(COMPLEX_LEAF).unwrap();
        assert_eq!(doc.h1, "Dispatch");
        let design = doc.design.as_ref().unwrap();
        assert_eq!(design.subsections.len(), 2);
        assert_eq!(design.subsections[0].heading, "Pipeline Phases");
        assert_eq!(design.subsections[1].heading, "Execution Modes");
        assert_eq!(doc.invariants.len(), 3);
        assert_eq!(doc.files.len(), 3);
    }

    #[test]
    fn parse_index_doc() {
        let doc = parse(INDEX_DOC).unwrap();
        assert_eq!(doc.h1, "Package");
        assert!(doc.is_index());
        assert_eq!(doc.invariants.len(), 2);
        assert_eq!(doc.glossary.len(), 2);
        assert_eq!(doc.glossary[0].term, "Receipt");
        assert!(doc.glossary[0].definition.contains("metadata record"));
        assert_eq!(doc.relations.len(), 2);
        assert_eq!(doc.relations[0].target, "zacor-dispatch");
        assert!(doc.files.is_empty());
    }

    #[test]
    fn parse_invariant_fields() {
        let doc = parse(SIMPLE_LEAF).unwrap();
        let inv = &doc.invariants[0];
        assert_eq!(inv.name, "single-record-output");
        assert_eq!(inv.keyword, "MUST");
        assert!(inv.statement.contains("MUST emit exactly one record"));
    }

    #[test]
    fn parse_file_ref_fields() {
        let doc = parse(SIMPLE_LEAF).unwrap();
        assert_eq!(doc.files[0].path, "packages/echo/src/lib.rs");
        assert!(doc.files[0].description.contains("echo function"));
    }

    #[test]
    fn parse_mermaid_block() {
        let doc = parse(SIMPLE_LEAF).unwrap();
        assert_eq!(doc.diagrams.len(), 1);
        assert!(doc.diagrams[0].contains("flowchart LR"));
    }

    #[test]
    fn parse_design_overview_only() {
        let doc = parse(INDEX_DOC).unwrap();
        let design = doc.design.as_ref().unwrap();
        assert!(design.overview.contains("three main concerns"));
        assert!(design.subsections.is_empty());
    }

    #[test]
    fn parse_missing_h1() {
        let input = "## Section\nContent.";
        assert!(parse(input).is_err());
    }

    #[test]
    fn parse_h1_only() {
        let doc = parse("# Minimal\n").unwrap();
        assert_eq!(doc.h1, "Minimal");
        assert!(doc.summary.is_empty());
        assert!(doc.invariants.is_empty());
    }

    #[test]
    fn parse_tolerates_frontmatter() {
        let input = "---\nsubsystem: old\n---\n# Title\n\nSummary.\n\n## Invariants\n\n- **test**: MUST work\n";
        let doc = parse(input).unwrap();
        assert_eq!(doc.h1, "Title");
        assert_eq!(doc.invariants.len(), 1);
    }

    #[test]
    fn parse_invariant_must_not() {
        let inv = parse_invariant_line("- **no-panic**: MUST NOT panic on invalid input").unwrap();
        assert_eq!(inv.name, "no-panic");
        assert_eq!(inv.keyword, "MUST NOT");
    }

    #[test]
    fn parse_invariant_should() {
        let inv = parse_invariant_line("- **prefer-cache**: SHOULD use cached results").unwrap();
        assert_eq!(inv.name, "prefer-cache");
        assert_eq!(inv.keyword, "SHOULD");
    }

    #[test]
    fn parse_invariant_may() {
        let inv = parse_invariant_line("- **optional-color**: output MAY include ANSI colors").unwrap();
        assert_eq!(inv.name, "optional-color");
        assert_eq!(inv.keyword, "MAY");
    }

    #[test]
    fn unknown_sections_ignored() {
        let input = "# Test\n\n## CustomSection\n\nSome content.\n\n## Invariants\n\n- **test**: MUST work\n";
        let doc = parse(input).unwrap();
        assert_eq!(doc.invariants.len(), 1);
    }
}
