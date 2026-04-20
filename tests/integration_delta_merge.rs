use std::fs;
use tempfile::TempDir;
use zr_wf::workspace::Workspace;

#[test]
fn delta_reconcile_then_archive() {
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

    // Create change
    zr_wf::cmd::new::run(&ws, "add-feature").unwrap();

    // Formalize
    zr_wf::cmd::formalize::run(&ws, "add-feature", "Added clipboard support.").unwrap();

    // Write delta
    fs::write(
        data_dir.join("pending/changes/add-feature/deltas/dispatch.md"),
        "---\ntarget: dispatch\n---\n- add clipboard-support: MUST support clipboard operations\n- remove single-binary\n",
    ).unwrap();

    // Diff shows impact
    let diff = zr_wf::cmd::diff::run(&ws, "add-feature").unwrap();
    assert!(
        diff.iter()
            .any(|r| r["action"] == "ADDED" && r["name"] == "clipboard-support")
    );
    assert!(
        diff.iter()
            .any(|r| r["action"] == "REMOVED" && r["name"] == "single-binary")
    );

    // Reconcile applies deltas
    let reconcile_result = zr_wf::cmd::reconcile::run(&ws, "add-feature").unwrap();
    assert_eq!(reconcile_result[0]["added"], 1);
    assert_eq!(reconcile_result[0]["removed"], 1);

    // Verify topo doc was updated
    let updated = fs::read_to_string(data_dir.join("topo/dispatch.md")).unwrap();
    assert!(updated.contains("clipboard-support"), "new invariant should be added");
    assert!(!updated.contains("single-binary"), "removed invariant should be gone");
    assert!(updated.contains("forward-exit-codes"), "untouched invariant should remain");

    // Archive moves to history
    let archive_result = zr_wf::cmd::archive::run(&ws, "add-feature").unwrap();
    assert!(archive_result[0]["archived_to"].as_str().unwrap().starts_with("archive/"));
    assert!(!data_dir.join("pending/changes/add-feature").exists());
}
