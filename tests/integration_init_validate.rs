use std::fs;
use tempfile::TempDir;
use zr_wf::workspace::Workspace;

#[test]
fn init_create_topo_validate_render_check() {
    let tmp = TempDir::new().unwrap();
    let data_dir = tmp.path();

    // 1. Init
    let result = zr_wf::cmd::init::run(data_dir, "auto").unwrap();
    assert_eq!(result[0]["status"], "initialized");

    // 2. Create topo doc (new format: no frontmatter, bold invariants, ## Diagram)
    let topo = "\
# Dispatch

The dispatch subsystem routes commands.

## Invariants

- **forward-exit-codes**: MUST forward exit codes unchanged
- **single-binary**: SHALL resolve to a single binary per command

## Diagram

```mermaid
graph LR
    A[User] --> B[Dispatcher]
```
";
    fs::write(data_dir.join("topo/dispatch.md"), topo).unwrap();

    let ws = Workspace::new(data_dir.to_path_buf(), data_dir.to_path_buf());

    // 3. Validate — should have warnings (no code links) but no errors
    let diags = zr_wf::cmd::validate::run(&ws).unwrap();
    let errors: Vec<_> = diags.iter().filter(|d| d["severity"] == "ERROR").collect();
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");

    // 4. Render (via topo render)
    let rendered = zr_wf::cmd::topo::render(&ws, None).unwrap();
    assert_eq!(rendered.len(), 1);
    assert!(
        data_dir
            .join("topo/dispatch-diagram.svg")
            .is_file()
    );

    // 5. Check passes (exit 0 or 2 for warnings)
    let (_check_result, exit_code) = zr_wf::cmd::check::run(&ws).unwrap();
    assert!(
        exit_code == 0 || exit_code == 2,
        "check should pass (code {exit_code})"
    );
}
