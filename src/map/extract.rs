use std::path::Path;

use zacor_package::io::fs;
use zacor_package::parse;

/// A single declaration extracted from a source file.
///
/// Shape matches the `treesitter` helper package output so the parsed
/// record stream can be used directly.
pub use zacor_package::parse::Declaration;

/// Extract declarations from a single source file.
///
/// Routes source+ext through the installed `treesitter` helper package.
/// Returns `vec![]` on IO errors, unsupported extensions, or invocation
/// errors — matches the previous silent-failure behavior.
pub fn extract_file(path: &Path, rel_path: &str) -> Vec<Declaration> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let Ok(source) = fs::read_string(path) else {
        return vec![];
    };
    parse::tree_sitter(&source, ext, rel_path).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn extract_from_str(source: &str, ext: &str) -> Vec<Declaration> {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join(format!("test.{ext}"));
        std::fs::write(&path, source).unwrap();
        extract_file(&path, &format!("test.{ext}"))
    }

    // Tree-sitter extraction now routes through the installed `treesitter`
    // helper package, which is only available during protocol dispatch.
    // `cargo test` runs under `ExecMode::Local` where no package runtime is
    // available, so these tests would always fail. End-to-end coverage lives
    // in integration tests that dispatch `zr wf map` through the real CLI.
    #[test]
    #[ignore = "requires installed treesitter helper package"]
    fn extract_rust_function() {
        let decls = extract_from_str("fn hello(name: &str) -> String { name.to_string() }", "rs");
        assert!(
            decls
                .iter()
                .any(|d| d.kind == "function" && d.name == "hello")
        );
    }

    #[test]
    #[ignore = "requires installed treesitter helper package"]
    fn extract_rust_struct() {
        let decls = extract_from_str("pub struct Foo { bar: i32 }", "rs");
        assert!(decls.iter().any(|d| d.kind == "struct" && d.name == "Foo"));
    }

    #[test]
    #[ignore = "requires installed treesitter helper package"]
    fn extract_unsupported_returns_empty() {
        let decls = extract_from_str("just text", "txt");
        assert!(decls.is_empty());
    }
}
