use std::collections::BTreeMap;

/// Extract YAML frontmatter from a markdown string.
/// Frontmatter is delimited by `---` on its own line at the start of the file.
/// Returns (frontmatter key-value pairs, remaining content after closing `---`).
pub fn extract(content: &str) -> Option<(BTreeMap<String, String>, &str)> {
    let trimmed = content.trim_start_matches('\u{feff}'); // strip BOM
    if !trimmed.starts_with("---") {
        return None;
    }
    let after_open = &trimmed[3..];
    let after_open = after_open
        .strip_prefix('\n')
        .or_else(|| after_open.strip_prefix("\r\n"))?;

    let close_pos = find_closing_fence(after_open)?;
    let yaml_str = &after_open[..close_pos];
    let rest_start = close_pos + 3; // skip "---"
    let rest = &after_open[rest_start..];
    let rest = rest
        .strip_prefix('\n')
        .or_else(|| rest.strip_prefix("\r\n"))
        .unwrap_or(rest);

    let map = parse_simple_yaml(yaml_str);
    Some((map, rest))
}

/// Find position of closing `---` that starts a line.
fn find_closing_fence(s: &str) -> Option<usize> {
    let mut pos = 0;
    for line in s.lines() {
        if line.trim() == "---" {
            return Some(pos);
        }
        pos += line.len() + 1; // +1 for newline
    }
    None
}

/// Parse simple YAML: single-level key: value or key: [list, items].
fn parse_simple_yaml(yaml: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in yaml.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            let key = key.trim().to_string();
            let value = value.trim();
            // Handle [list, items] → comma-separated string
            let value = if value.starts_with('[') && value.ends_with(']') {
                value[1..value.len() - 1]
                    .split(',')
                    .map(|s| s.trim())
                    .collect::<Vec<_>>()
                    .join(", ")
            } else {
                value.to_string()
            };
            map.insert(key, value);
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_simple_frontmatter() {
        let input = "---\nsubsystem: dispatch\n---\n# Dispatch\nBody text.";
        let (fm, rest) = extract(input).unwrap();
        assert_eq!(fm.get("subsystem").unwrap(), "dispatch");
        assert!(rest.starts_with("# Dispatch"));
    }

    #[test]
    fn extract_no_frontmatter() {
        let input = "# No Frontmatter\nJust content.";
        assert!(extract(input).is_none());
    }

    #[test]
    fn extract_list_value() {
        let input = "---\nchange: add-clipboard\naffects: [dispatch, execute]\n---\nBody.";
        let (fm, _) = extract(input).unwrap();
        assert_eq!(fm.get("change").unwrap(), "add-clipboard");
        assert_eq!(fm.get("affects").unwrap(), "dispatch, execute");
    }

    #[test]
    fn extract_with_bom() {
        let input = "\u{feff}---\nsubsystem: test\n---\nContent.";
        let (fm, _) = extract(input).unwrap();
        assert_eq!(fm.get("subsystem").unwrap(), "test");
    }

    #[test]
    fn extract_empty_frontmatter() {
        let input = "---\n---\nContent.";
        let (fm, rest) = extract(input).unwrap();
        assert!(fm.is_empty());
        assert_eq!(rest, "Content.");
    }

    #[test]
    fn no_closing_fence_returns_none() {
        let input = "---\nsubsystem: test\nNo closing fence.";
        assert!(extract(input).is_none());
    }
}
