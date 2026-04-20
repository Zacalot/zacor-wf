use std::fs;
use tempfile::TempDir;
use zr_wf::workspace::Workspace;

#[test]
fn change_lifecycle_new_formalize_reconcile_archive() {
    let tmp = TempDir::new().unwrap();
    let data_dir = tmp.path();

    // Init
    zr_wf::cmd::init::run(data_dir, "auto").unwrap();

    let ws = Workspace::new(data_dir.to_path_buf(), data_dir.to_path_buf());

    // Create initial topo doc
    let topo = "\
# Dispatch

Core execution pipeline.

## Invariants

- **forward-exit-codes**: MUST forward exit codes unchanged
- **single-binary**: SHALL resolve to a single binary per command
";
    fs::write(data_dir.join("topo/dispatch.md"), topo).unwrap();

    // 1. New — create change
    zr_wf::cmd::new::run(&ws, "add-clipboard").unwrap();
    assert!(data_dir.join("pending/changes/add-clipboard").is_dir());
    assert!(data_dir.join("pending/changes/add-clipboard/deltas").is_dir());

    // Status: new phase
    let status = zr_wf::cmd::status::run(&ws).unwrap();
    let changes = status[0]["changes"].as_array().unwrap();
    assert_eq!(changes[0]["phase"], "new");

    // 2. Formalize — write summary
    zr_wf::cmd::formalize::run(&ws, "add-clipboard", "# Summary\n\nAdded clipboard support.").unwrap();
    assert!(data_dir.join("pending/changes/add-clipboard/summary.md").is_file());

    // Write delta (normally the LLM writes this directly)
    fs::write(
        data_dir.join("pending/changes/add-clipboard/deltas/dispatch.md"),
        "---\ntarget: dispatch\n---\n- add clipboard-support: MUST support clipboard operations\n- remove single-binary\n",
    ).unwrap();

    // Status: formalized phase
    let status = zr_wf::cmd::status::run(&ws).unwrap();
    let changes = status[0]["changes"].as_array().unwrap();
    assert_eq!(changes[0]["phase"], "formalized");

    // 3. Reconcile — apply deltas to topo
    let reconcile_result = zr_wf::cmd::reconcile::run(&ws, "add-clipboard").unwrap();
    assert_eq!(reconcile_result[0]["target"], "dispatch");
    assert_eq!(reconcile_result[0]["added"], 1);
    assert_eq!(reconcile_result[0]["removed"], 1);

    // Verify topo was updated
    let updated = fs::read_to_string(data_dir.join("topo/dispatch.md")).unwrap();
    assert!(updated.contains("clipboard-support"));
    assert!(!updated.contains("single-binary"));
    assert!(updated.contains("forward-exit-codes"));

    // 4. Archive — move to archive
    let archive_result = zr_wf::cmd::archive::run(&ws, "add-clipboard").unwrap();
    assert_eq!(archive_result[0]["name"], "add-clipboard");
    assert!(archive_result[0]["archived_to"].as_str().unwrap().starts_with("archive/"));

    // Change no longer in pending
    assert!(!data_dir.join("pending/changes/add-clipboard").exists());

    // Archive directory exists with content
    let archive_dir = data_dir.join("archive");
    let entries: Vec<_> = fs::read_dir(&archive_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .collect();
    assert_eq!(entries.len(), 1);
    let archived = entries[0].path();
    assert!(archived.join("summary.md").is_file());
    assert!(archived.join("deltas/dispatch.md").is_file());
}
