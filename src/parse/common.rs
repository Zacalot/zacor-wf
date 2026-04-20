/// Extract a backtick-delimited entry from a markdown list item.
///
/// Parses lines like `- \`id\`: rest of text` and returns `(id, rest)`.
/// The colon after the closing backtick is optional; `rest` is trimmed.
pub fn extract_backtick_entry(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    let after_dash = trimmed.strip_prefix("- ")?;
    if !after_dash.starts_with('`') {
        return None;
    }
    let end_tick = after_dash[1..].find('`')?;
    let id = after_dash[1..1 + end_tick].to_string();
    let rest = &after_dash[2 + end_tick..];
    let rest = rest.strip_prefix(':').unwrap_or(rest);
    Some((id, rest.trim().to_string()))
}

/// Extract a bold-delimited entry from a markdown list item.
///
/// Parses lines like `- **name**: rest` or `- **name** — rest`.
/// Strips leading `:` or `—` separator from rest.
pub fn extract_bold_entry(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    let after_dash = trimmed.strip_prefix("- ")?;
    if !after_dash.starts_with("**") {
        return None;
    }
    let end_bold = after_dash[2..].find("**")?;
    let name = after_dash[2..2 + end_bold].to_string();
    let rest = &after_dash[4 + end_bold..];
    let rest = rest.trim_start();
    let rest = if let Some(r) = rest.strip_prefix(':') {
        r
    } else if let Some(r) = rest.strip_prefix('—') {
        r
    } else if let Some(r) = rest.strip_prefix("--") {
        r
    } else {
        rest
    };
    Some((name, rest.trim().to_string()))
}

/// Extract a plain list entry split by em-dash or double-dash.
///
/// Parses `- target — description` into `(target, description)`.
pub fn extract_dash_entry(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    let after_dash = trimmed.strip_prefix("- ")?;
    if let Some((left, right)) = after_dash.split_once(" — ") {
        Some((left.trim().to_string(), right.trim().to_string()))
    } else if let Some((left, right)) = after_dash.split_once(" -- ") {
        Some((left.trim().to_string(), right.trim().to_string()))
    } else {
        None
    }
}

pub fn slugify(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_backtick_with_colon() {
        let (id, rest) = extract_backtick_entry("- `my-id`: MUST do something").unwrap();
        assert_eq!(id, "my-id");
        assert_eq!(rest, "MUST do something");
    }

    #[test]
    fn extract_backtick_without_colon() {
        let (id, rest) = extract_backtick_entry("- `my-id` some text").unwrap();
        assert_eq!(id, "my-id");
        assert_eq!(rest, "some text");
    }

    #[test]
    fn extract_backtick_indented() {
        let (id, _) = extract_backtick_entry("  - `indented`: text").unwrap();
        assert_eq!(id, "indented");
    }

    #[test]
    fn extract_backtick_not_a_list_item() {
        assert!(extract_backtick_entry("not a list").is_none());
    }

    #[test]
    fn extract_backtick_no_backtick() {
        assert!(extract_backtick_entry("- plain text").is_none());
    }

    #[test]
    fn bold_with_colon() {
        let (name, rest) = extract_bold_entry("- **my-name**: MUST do something").unwrap();
        assert_eq!(name, "my-name");
        assert_eq!(rest, "MUST do something");
    }

    #[test]
    fn bold_with_em_dash() {
        let (name, rest) = extract_bold_entry("- **Receipt** — metadata record").unwrap();
        assert_eq!(name, "Receipt");
        assert_eq!(rest, "metadata record");
    }

    #[test]
    fn bold_not_a_list_item() {
        assert!(extract_bold_entry("not a list").is_none());
    }

    #[test]
    fn bold_no_bold() {
        assert!(extract_bold_entry("- plain text").is_none());
    }

    #[test]
    fn dash_entry_em_dash() {
        let (target, desc) = extract_dash_entry("- zacor-dispatch — consumes definitions").unwrap();
        assert_eq!(target, "zacor-dispatch");
        assert_eq!(desc, "consumes definitions");
    }

    #[test]
    fn dash_entry_double_dash() {
        let (target, desc) = extract_dash_entry("- zacor-dispatch -- consumes definitions").unwrap();
        assert_eq!(target, "zacor-dispatch");
        assert_eq!(desc, "consumes definitions");
    }

    #[test]
    fn dash_entry_no_separator() {
        assert!(extract_dash_entry("- just plain text").is_none());
    }

    #[test]
    fn slugify_basic() {
        assert_eq!(slugify("Hello World"), "hello-world");
    }

    #[test]
    fn slugify_special_chars() {
        assert_eq!(slugify("Foo/Bar & Baz"), "foo-bar-baz");
    }

    #[test]
    fn slugify_consecutive_separators() {
        assert_eq!(slugify("a -- b"), "a-b");
    }
}
