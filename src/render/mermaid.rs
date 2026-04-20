use std::path::Path;

use zacor_package::io::fs;
use zacor_package::render;

use crate::parse::topo as topo_parse;

#[derive(Debug)]
pub struct RenderedDiagram {
    pub source_file: String,
    pub section: String,
    pub output_path: String,
}

/// Render all mermaid blocks in a topo doc to SVGs.
pub fn render_file(topo_path: &Path, topo_dir: &Path) -> Result<Vec<RenderedDiagram>, String> {
    let content = fs::read_string(topo_path).map_err(|e| format!("render: {e}"))?;

    let doc = topo_parse::parse(&content).map_err(|e| format!("render: {e}"))?;

    let filename = topo_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();

    let mut results = Vec::new();

    for (i, block) in doc.diagrams.iter().enumerate() {
        let svg_name = if i == 0 {
            format!("{filename}.svg")
        } else {
            format!("{filename}-{}.svg", i + 1)
        };

        let svg_path = topo_dir.join(&svg_name);

        let svg = render::mermaid(block)
            .map_err(|e| format!("render: mermaid error in {filename}: {e}"))?;
        fs::write(&svg_path, svg.as_bytes())
            .map_err(|e| format!("render: write SVG: {e}"))?;
        results.push(RenderedDiagram {
            source_file: filename.clone(),
            section: "Diagram".to_string(),
            output_path: svg_name,
        });
    }

    Ok(results)
}

/// Render all topo docs in the given topo directory.
pub fn render_all(topo_dir: &Path) -> Result<Vec<RenderedDiagram>, String> {
    let entries = match fs::read_dir(topo_dir) {
        Ok(e) => e,
        Err(_) => return Ok(vec![]),
    };

    let mut all_results = Vec::new();

    for entry in entries {
        if entry.name.ends_with(".md") {
            let path = topo_dir.join(&entry.name);
            let results = render_file(&path, topo_dir)?;
            all_results.extend(results);
        }
    }

    Ok(all_results)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs as std_fs;
    use tempfile::TempDir;

    fn setup_with_mermaid() -> TempDir {
        let tmp = TempDir::new().unwrap();
        crate::cmd::init::run(tmp.path(), "auto").unwrap();

        let topo = "# Dispatch\n\nRouting.\n\n## Diagram\n\n```mermaid\ngraph LR\n    A[User] --> B[Dispatcher]\n```\n";
        std_fs::write(tmp.path().join("topo/dispatch.md"), topo).unwrap();
        tmp
    }

    // The render functions call `render::mermaid` which routes through the
    // host's `render.mermaid` capability. Under `cargo test` the package runs
    // in `ExecMode::Local` with no capability peer, so the call errors. These
    // tests are verified via end-to-end `zr wf topo render` dispatch.
    #[allow(dead_code)]
    fn _suppress_unused() {
        let _ = setup_with_mermaid;
    }
}
