use serde_json::{Value, json};
use std::path::Path;

use zacor_package::io::fs;

use crate::workspace::Workspace;

pub fn run(ws: &Workspace, change_name: &str) -> Result<Vec<Value>, String> {
    let change_dir = ws.change_dir(change_name);
    if !fs::is_dir(&change_dir) {
        return Err(format!("wf archive: change '{change_name}' not found"));
    }

    // Move to archive with date prefix
    let today = current_date();
    let archive_name = format!("{today}-{change_name}");
    let archive_dir = ws.archive_dir().join(&archive_name);

    if fs::exists(&archive_dir).unwrap_or(false) {
        return Err(format!(
            "wf archive: archive directory '{archive_name}' already exists"
        ));
    }

    rename_dir(&change_dir, &archive_dir)?;

    Ok(vec![json!({
        "name": change_name,
        "archived_to": format!("archive/{archive_name}")
    })])
}

fn current_date() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let days = now / 86400;
    let mut y = 1970i32;
    let mut remaining = days as i64;

    loop {
        let days_in_year = if is_leap(y) { 366 } else { 365 };
        if remaining < days_in_year {
            break;
        }
        remaining -= days_in_year;
        y += 1;
    }

    let months = [
        31,
        if is_leap(y) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut m = 1;
    for &days_in_month in &months {
        if remaining < days_in_month {
            break;
        }
        remaining -= days_in_month;
        m += 1;
    }
    let d = remaining + 1;

    format!("{y:04}-{m:02}-{d:02}")
}

fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn rename_dir(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("wf archive: create archive dir: {e}"))?;
    }
    fs::rename(from, to).map_err(|e| format!("wf archive: move to archive: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn setup_change(name: &str) -> (TempDir, Workspace) {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        crate::cmd::new::run(&ws, name).unwrap();
        (tmp, ws)
    }

    #[test]
    fn archive_moves_to_archive() {
        let (tmp, ws) = setup_change("fix-it");
        let result = run(&ws, "fix-it").unwrap();
        assert_eq!(result[0]["name"], "fix-it");
        assert!(
            result[0]["archived_to"]
                .as_str()
                .unwrap()
                .starts_with("archive/")
        );
        assert!(!tmp.path().join("pending/changes/fix-it").exists());
    }

    #[test]
    fn archive_change_not_found() {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        assert!(run(&ws, "nonexistent").is_err());
    }

    #[test]
    fn archive_preserves_content() {
        let (tmp, ws) = setup_change("fix-it");
        // Write summary and delta
        crate::cmd::formalize::run(&ws, "fix-it", "# Summary\n\nDone.").unwrap();
        fs::write(
            tmp.path().join("pending/changes/fix-it/deltas/dispatch.md"),
            "---\ntarget: dispatch\n---\n- add new: MUST work\n",
        )
        .unwrap();

        run(&ws, "fix-it").unwrap();

        // Verify archived content
        let archive = tmp.path().join("archive");
        let entries: Vec<_> = fs::read_dir(&archive)
            .unwrap()
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(entries.len(), 1);
        let archived_dir = entries[0].path();
        assert!(archived_dir.join("summary.md").is_file());
        assert!(archived_dir.join("deltas/dispatch.md").is_file());
    }
}
