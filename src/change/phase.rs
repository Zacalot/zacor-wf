use std::path::Path;

use zacor_package::io::fs;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    New,
    Formalized,
}

impl Phase {
    pub fn as_str(&self) -> &'static str {
        match self {
            Phase::New => "new",
            Phase::Formalized => "formalized",
        }
    }
}

/// Derive the phase of a change from file presence in its directory.
pub fn derive(change_dir: &Path) -> Phase {
    let has_summary = fs::is_file(change_dir.join("summary.md"));
    let deltas_dir = change_dir.join("deltas");
    let has_deltas = fs::is_dir(&deltas_dir)
        && fs::read_dir(&deltas_dir)
            .map(|entries| entries.iter().any(|e| e.name.ends_with(".md")))
            .unwrap_or(false);

    if has_summary || has_deltas {
        Phase::Formalized
    } else {
        Phase::New
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn new_empty_dir() {
        let tmp = TempDir::new().unwrap();
        fs::create_dir_all(tmp.path().join("deltas")).unwrap();
        assert_eq!(derive(tmp.path()), Phase::New);
    }

    #[test]
    fn formalized_with_summary() {
        let tmp = TempDir::new().unwrap();
        fs::write(tmp.path().join("summary.md"), "# Summary").unwrap();
        assert_eq!(derive(tmp.path()), Phase::Formalized);
    }

    #[test]
    fn formalized_with_deltas() {
        let tmp = TempDir::new().unwrap();
        fs::create_dir_all(tmp.path().join("deltas")).unwrap();
        fs::write(
            tmp.path().join("deltas/dispatch.md"),
            "---\ntarget: dispatch\n---\n- add test: MUST work\n",
        )
        .unwrap();
        assert_eq!(derive(tmp.path()), Phase::Formalized);
    }

    #[test]
    fn new_with_empty_deltas_dir() {
        let tmp = TempDir::new().unwrap();
        fs::create_dir_all(tmp.path().join("deltas")).unwrap();
        assert_eq!(derive(tmp.path()), Phase::New);
    }
}
