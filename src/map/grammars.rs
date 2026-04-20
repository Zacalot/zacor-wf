/// Source extensions whose AST the host's `parse.tree-sitter` capability
/// can extract declarations from. Keep in sync with the host-side
/// `parse_language_for_extension`.
pub fn is_supported(ext: &str) -> bool {
    matches!(
        ext,
        "rs" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "py"
    )
}

/// Returns true for extensions where `//` or `#` comment markers may contain
/// `wf:invariant` annotations — broader than `is_supported` (AST extraction).
pub fn is_source_file(ext: &str) -> bool {
    matches!(
        ext,
        "rs" | "ts"
            | "tsx"
            | "js"
            | "jsx"
            | "mjs"
            | "cjs"
            | "py"
            | "cs"
            | "dart"
            | "go"
            | "java"
            | "kt"
            | "c"
            | "cpp"
            | "h"
            | "hpp"
            | "swift"
            | "rb"
            | "sh"
            | "bash"
            | "zsh"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_supported_covers_core_languages() {
        assert!(is_supported("rs"));
        assert!(is_supported("ts"));
        assert!(is_supported("tsx"));
        assert!(is_supported("py"));
        assert!(is_supported("js"));
        assert!(is_supported("jsx"));
    }

    #[test]
    fn unsupported_returns_false() {
        assert!(!is_supported("txt"));
        assert!(!is_supported("md"));
        assert!(!is_supported("yaml"));
    }

    #[test]
    fn is_source_file_extractable() {
        assert!(is_source_file("rs"));
        assert!(is_source_file("ts"));
        assert!(is_source_file("py"));
    }

    #[test]
    fn is_source_file_scannable_only() {
        assert!(is_source_file("cs"));
        assert!(is_source_file("dart"));
        assert!(is_source_file("go"));
        assert!(is_source_file("rb"));
    }

    #[test]
    fn is_source_file_non_source() {
        assert!(!is_source_file("md"));
        assert!(!is_source_file("yaml"));
        assert!(!is_source_file("txt"));
    }
}
