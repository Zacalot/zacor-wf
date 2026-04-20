use std::collections::BTreeMap;

use super::frontmatter;

#[derive(Debug, Clone)]
pub struct DecisionDoc {
    pub change: String,
    pub affects: Vec<String>,
    pub frontmatter: BTreeMap<String, String>,
    pub sections: DecisionSections,
}

#[derive(Debug, Clone)]
pub struct DecisionSections {
    pub context: Option<String>,
    pub decision: Option<String>,
    pub consequences: Option<String>,
    pub acceptance: Option<String>,
}

impl DecisionSections {
    pub fn missing_sections(&self) -> Vec<&'static str> {
        let mut missing = Vec::new();
        if self.context.is_none() {
            missing.push("Context");
        }
        if self.decision.is_none() {
            missing.push("Decision");
        }
        if self.consequences.is_none() {
            missing.push("Consequences");
        }
        if self.acceptance.is_none() {
            missing.push("Acceptance");
        }
        missing
    }
}

pub fn parse(content: &str) -> Result<DecisionDoc, String> {
    let (fm, body) = frontmatter::extract(content).ok_or("missing YAML frontmatter")?;

    let change = fm
        .get("change")
        .ok_or("frontmatter missing 'change' field")?
        .clone();

    let affects = fm
        .get("affects")
        .map(|a| {
            a.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let sections = parse_adr_sections(body);

    Ok(DecisionDoc {
        change,
        affects,
        frontmatter: fm,
        sections,
    })
}

fn parse_adr_sections(body: &str) -> DecisionSections {
    let mut context = None;
    let mut decision = None;
    let mut consequences = None;
    let mut acceptance = None;
    let mut current_section: Option<&str> = None;
    let mut current_buf = String::new();

    for line in body.lines() {
        if line.starts_with("## ") {
            // Flush previous section
            if let Some(sec) = current_section {
                let content = current_buf.trim().to_string();
                if !content.is_empty() {
                    match sec {
                        "Context" => context = Some(content),
                        "Decision" => decision = Some(content),
                        "Consequences" => consequences = Some(content),
                        "Acceptance" => acceptance = Some(content),
                        _ => {}
                    }
                }
            }
            current_buf.clear();
            let heading = line[3..].trim();
            current_section = match heading {
                "Context" => Some("Context"),
                "Decision" => Some("Decision"),
                "Consequences" => Some("Consequences"),
                "Acceptance" => Some("Acceptance"),
                _ => None,
            };
            continue;
        }
        if current_section.is_some() {
            current_buf.push_str(line);
            current_buf.push('\n');
        }
    }

    // Flush last section
    if let Some(sec) = current_section {
        let content = current_buf.trim().to_string();
        if !content.is_empty() {
            match sec {
                "Context" => context = Some(content),
                "Decision" => decision = Some(content),
                "Consequences" => consequences = Some(content),
                "Acceptance" => acceptance = Some(content),
                _ => {}
            }
        }
    }

    DecisionSections {
        context,
        decision,
        consequences,
        acceptance,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_DECISION: &str = r#"---
change: add-clipboard
affects: dispatch, execute
---

## Context

The system needs clipboard support.

## Decision

Add clipboard operations via the dispatch subsystem.

## Consequences

- Dispatch must handle clipboard commands
- New dependency on platform clipboard APIs

## Acceptance

- Clipboard read/write works on all platforms
- Existing dispatch tests still pass
"#;

    #[test]
    fn parse_decision_frontmatter() {
        let doc = parse(SAMPLE_DECISION).unwrap();
        assert_eq!(doc.change, "add-clipboard");
        assert_eq!(doc.affects, vec!["dispatch", "execute"]);
    }

    #[test]
    fn parse_decision_sections() {
        let doc = parse(SAMPLE_DECISION).unwrap();
        assert!(doc.sections.context.is_some());
        assert!(doc.sections.decision.is_some());
        assert!(doc.sections.consequences.is_some());
        assert!(doc.sections.acceptance.is_some());
        assert!(doc.sections.missing_sections().is_empty());
    }

    #[test]
    fn parse_decision_section_content() {
        let doc = parse(SAMPLE_DECISION).unwrap();
        assert!(
            doc.sections
                .context
                .as_ref()
                .unwrap()
                .contains("clipboard support")
        );
    }

    #[test]
    fn parse_decision_missing_section() {
        let input = "---\nchange: test\n---\n## Context\nSome context.\n## Decision\nDo it.\n";
        let doc = parse(input).unwrap();
        let missing = doc.sections.missing_sections();
        assert!(missing.contains(&"Consequences"));
        assert!(missing.contains(&"Acceptance"));
    }

    #[test]
    fn parse_decision_no_affects() {
        let input = "---\nchange: test\n---\n## Context\nCtx.\n";
        let doc = parse(input).unwrap();
        assert!(doc.affects.is_empty());
    }

    #[test]
    fn parse_decision_missing_change() {
        let input = "---\naffects: dispatch\n---\n## Context\nCtx.\n";
        assert!(parse(input).is_err());
    }
}
