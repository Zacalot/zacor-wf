use std::path::Path;

use zacor_package::io::fs;
#[cfg(test)]
use std::fs as std_fs;

use super::Diagnostic;
use crate::workspace::Workspace;

pub fn validate_all(ws: &Workspace) -> Vec<Diagnostic> {
    let prompts_dir = ws.project_root().join("src/skills/prompts");
    let templates_dir = ws.project_root().join("src/templates");

    if !fs::is_dir(&prompts_dir) {
        return Vec::new();
    }

    let mut diagnostics = Vec::new();
    let entries = match fs::read_dir(&prompts_dir) {
        Ok(entries) => entries,
        Err(err) => {
            diagnostics.push(Diagnostic::warning(
                "src/skills/prompts",
                format!("cannot read: {err}"),
            ));
            return diagnostics;
        }
    };

    for entry in entries {
        if !entry.name.ends_with(".md") {
            continue;
        }
        let path = prompts_dir.join(&entry.name);
        diagnostics.extend(validate_prompt(&path, &templates_dir, ws.project_root()));
    }

    diagnostics
}

fn validate_prompt(path: &Path, templates_dir: &Path, project_root: &Path) -> Vec<Diagnostic> {
    let rel = relative_path(path, project_root);
    let content = match fs::read_string(path) {
        Ok(content) => content,
        Err(err) => {
            return vec![Diagnostic::warning(rel, format!("cannot read: {err}"))];
        }
    };

    let (_frontmatter, body) = parse_frontmatter(&content);
    let resolved = match resolve_templates(&body, templates_dir) {
        Ok(resolved) => resolved,
        Err(err) => {
            return vec![Diagnostic::error(rel, err)];
        }
    };

    zacor_package::skills::validate_skill_prompt_body(rel.clone(), &resolved)
        .into_iter()
        .map(|diag| {
            let message = diag.message();
            Diagnostic::error(diag.prompt_file, message)
        })
        .collect()
}

fn parse_frontmatter(content: &str) -> (String, String) {
    if !content.starts_with("---") {
        return (String::new(), content.to_string());
    }

    let after_open = &content[3..];
    let Some(close_pos) = after_open.find("\n---") else {
        return (String::new(), content.to_string());
    };

    let frontmatter = after_open[..close_pos].to_string();
    let body = after_open[close_pos + 4..]
        .trim_start_matches('\n')
        .to_string();
    (frontmatter, body)
}

fn resolve_templates(body: &str, templates_dir: &Path) -> Result<String, String> {
    let mut result = body.to_string();

    loop {
        let Some(start) = result.find("{{") else {
            break;
        };
        let Some(rel_end) = result[start..].find("}}") else {
            return Err(format!("unclosed template marker at byte {start}"));
        };
        let end = start + rel_end + 2;
        let name = result[start + 2..end - 2].trim();

        if name.contains('.') {
            let marker = &result[start..end].to_string();
            let placeholder = format!("\x00XPKG{}\x00", &marker[2..marker.len() - 2]);
            result.replace_range(start..end, &placeholder);
            continue;
        }

        let template_path = templates_dir.join(format!("{name}.md"));
        if !fs::is_file(&template_path) {
            return Err(format!(
                "references template '{name}' but {} does not exist",
                template_path.display()
            ));
        }

        let template_body = fs::read_string(&template_path)
            .map_err(|err| format!("cannot read template '{}': {err}", template_path.display()))?;
        result.replace_range(start..end, &template_body);
    }

    while let Some(pos) = result.find("\x00XPKG") {
        if let Some(end) = result[pos + 5..].find('\x00').map(|index| pos + 5 + index) {
            let name = &result[pos + 5..end].to_string();
            result.replace_range(pos..end + 1, &format!("{{{{{name}}}}}"));
        } else {
            break;
        }
    }

    Ok(result)
}

fn relative_path(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn setup() -> (TempDir, Workspace) {
        let tmp = TempDir::new().unwrap();
        std_fs::create_dir_all(tmp.path().join("src/skills/prompts")).unwrap();
        std_fs::create_dir_all(tmp.path().join("src/templates")).unwrap();
        let ws = Workspace::new(tmp.path().to_path_buf(), tmp.path().to_path_buf());
        (tmp, ws)
    }

    #[test]
    fn valid_prompt_with_template_passes() {
        let (tmp, ws) = setup();
        std_fs::write(
            tmp.path().join("src/templates/mode-thinking.md"),
            "<mode>Read only</mode>\n",
        )
        .unwrap();
        std_fs::write(
            tmp.path().join("src/skills/prompts/test.md"),
            "---\nname: test\n---\n<identity>Test</identity>\n<input>$ARGUMENTS</input>\n{{mode-thinking}}\n<strategy>Think</strategy>\n<constraints>None</constraints>\n",
        )
        .unwrap();

        let diags = validate_all(&ws);
        assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
    }

    #[test]
    fn disallowed_tag_reports_error() {
        let (tmp, ws) = setup();
        std_fs::write(
            tmp.path().join("src/skills/prompts/test.md"),
            "---\nname: test\n---\n<identity>Test</identity>\n<input>$ARGUMENTS</input>\n<topic>bad</topic>\n",
        )
        .unwrap();

        let diags = validate_all(&ws);
        assert!(
            diags
                .iter()
                .any(|diag| diag.message.contains("disallowed tag '<topic>'"))
        );
    }

    #[test]
    fn missing_required_tags_report_errors() {
        let (tmp, ws) = setup();
        std_fs::write(
            tmp.path().join("src/skills/prompts/test.md"),
            "---\nname: test\n---\n<strategy>Only strategy</strategy>\n",
        )
        .unwrap();

        let diags = validate_all(&ws);
        assert!(diags.iter().any(|diag| diag.message.contains("<identity>")));
        assert!(diags.iter().any(|diag| diag.message.contains("<input>")));
    }

    #[test]
    fn disallowed_tag_inside_template_reports_error() {
        let (tmp, ws) = setup();
        std_fs::write(
            tmp.path().join("src/templates/bad.md"),
            "<topic>bad</topic>\n",
        )
        .unwrap();
        std_fs::write(
            tmp.path().join("src/skills/prompts/test.md"),
            "---\nname: test\n---\n<identity>Test</identity>\n<input>$ARGUMENTS</input>\n{{bad}}\n",
        )
        .unwrap();

        let diags = validate_all(&ws);
        assert!(
            diags
                .iter()
                .any(|diag| diag.message.contains("disallowed tag '<topic>'"))
        );
    }

    #[test]
    fn cross_package_template_markers_are_preserved() {
        let (_tmp, _ws) = setup();
        let templates_dir = Path::new(".");
        let resolved = resolve_templates(
            "<identity>Test</identity>\n<input>$ARGUMENTS</input>\n{{otherpkg.shared}}\n",
            templates_dir,
        )
        .unwrap();
        assert!(resolved.contains("{{otherpkg.shared}}"));
    }
}
