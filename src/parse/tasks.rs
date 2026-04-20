/// Parsed task file structure.
#[derive(Debug, Clone)]
pub struct TaskFile {
    pub must_haves: Vec<CheckboxItem>,
    pub tasks: Vec<Task>,
    pub verify: Vec<VerifyStep>,
}

#[derive(Debug, Clone)]
pub struct CheckboxItem {
    pub text: String,
    pub checked: bool,
}

#[derive(Debug, Clone)]
pub struct Task {
    pub text: String,
    pub checked: bool,
    pub verify: Option<String>,
    pub files: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct VerifyStep {
    pub text: String,
    pub checked: bool,
    pub command: Option<String>,
}

impl TaskFile {
    pub fn total_tasks(&self) -> usize {
        self.tasks.len()
    }

    pub fn checked_tasks(&self) -> usize {
        self.tasks.iter().filter(|t| t.checked).count()
    }

    pub fn all_checked(&self) -> bool {
        !self.tasks.is_empty() && self.tasks.iter().all(|t| t.checked)
    }
}

pub fn parse(content: &str) -> TaskFile {
    let mut must_haves = Vec::new();
    let mut tasks = Vec::new();
    let mut current_section = SectionKind::None;
    let mut current_task: Option<TaskBuilder> = None;
    let mut verify = Vec::new();
    let mut current_verify: Option<VerifyBuilder> = None;

    for line in content.lines() {
        // Detect section headings
        if line.starts_with("## ") {
            flush_task(&mut current_task, &mut tasks);
            flush_verify(&mut current_verify, &mut verify);
            let heading = line[3..].trim();
            current_section = if heading.contains("Must") || heading.contains("must") {
                SectionKind::MustHaves
            } else if heading == "Verify" || heading == "Validation" {
                SectionKind::Verify
            } else {
                SectionKind::Tasks
            };
            continue;
        }

        if matches!(current_section, SectionKind::Verify) {
            if let Some(cb) = parse_checkbox(line) {
                flush_verify(&mut current_verify, &mut verify);
                current_verify = Some(VerifyBuilder {
                    text: cb.text,
                    checked: cb.checked,
                    command: None,
                });
                continue;
            }

            if let Some(ref mut step) = current_verify {
                let trimmed = line.trim();
                if let Some(rest) = trimmed.strip_prefix("- command:") {
                    step.command = Some(rest.trim().trim_matches('`').to_string());
                }
            }
            continue;
        }

        // Top-level checkbox
        if let Some(cb) = parse_checkbox(line) {
            match current_section {
                SectionKind::MustHaves => {
                    must_haves.push(cb);
                }
                _ => {
                    flush_task(&mut current_task, &mut tasks);
                    current_task = Some(TaskBuilder {
                        text: cb.text,
                        checked: cb.checked,
                        verify: None,
                        files: Vec::new(),
                    });
                }
            }
            continue;
        }

        // Nested items under a task
        if let Some(ref mut task) = current_task {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("- verify:") {
                task.verify = Some(rest.trim().to_string());
            } else if let Some(rest) = trimmed.strip_prefix("- files:") {
                // Extract backtick-delimited paths
                for path in extract_backtick_paths(rest) {
                    task.files.push(path);
                }
            }
        }
    }

    flush_task(&mut current_task, &mut tasks);
    flush_verify(&mut current_verify, &mut verify);

    TaskFile {
        must_haves,
        tasks,
        verify,
    }
}

struct TaskBuilder {
    text: String,
    checked: bool,
    verify: Option<String>,
    files: Vec<String>,
}

struct VerifyBuilder {
    text: String,
    checked: bool,
    command: Option<String>,
}

fn flush_task(builder: &mut Option<TaskBuilder>, tasks: &mut Vec<Task>) {
    if let Some(tb) = builder.take() {
        tasks.push(Task {
            text: tb.text,
            checked: tb.checked,
            verify: tb.verify,
            files: tb.files,
        });
    }
}

fn flush_verify(builder: &mut Option<VerifyBuilder>, verify: &mut Vec<VerifyStep>) {
    if let Some(vb) = builder.take() {
        verify.push(VerifyStep {
            text: vb.text,
            checked: vb.checked,
            command: vb.command,
        });
    }
}

#[derive(Clone, Copy)]
enum SectionKind {
    None,
    MustHaves,
    Tasks,
    Verify,
}

fn parse_checkbox(line: &str) -> Option<CheckboxItem> {
    let trimmed = line.trim();
    if let Some(rest) = trimmed
        .strip_prefix("- [x] ")
        .or_else(|| trimmed.strip_prefix("- [X] "))
    {
        return Some(CheckboxItem {
            text: rest.to_string(),
            checked: true,
        });
    }
    if let Some(rest) = trimmed.strip_prefix("- [ ] ") {
        return Some(CheckboxItem {
            text: rest.to_string(),
            checked: false,
        });
    }
    None
}

fn extract_backtick_paths(s: &str) -> Vec<String> {
    let mut paths = Vec::new();
    let mut rest = s;
    while let Some(start) = rest.find('`') {
        let after = &rest[start + 1..];
        if let Some(end) = after.find('`') {
            paths.push(after[..end].to_string());
            rest = &after[end + 1..];
        } else {
            break;
        }
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_TASKS: &str = r#"## Must-haves

- [x] All tests pass
- [ ] Documentation updated

## Tasks

- [x] 1. Implement the parser
  - verify: cargo test parse
  - files: `src/parse.rs`, `src/parse/topo.rs`

- [ ] 2. Add validation
  - verify: cargo test validate
  - files: `src/validate.rs`

- [ ] 3. Wire CLI command
  - verify: cargo test cmd::validate

## Verify

- [ ] Run tests
  - command: cargo test

- [ ] Build package
  - command: cargo build --release
"#;

    #[test]
    fn parse_must_haves() {
        let tf = parse(SAMPLE_TASKS);
        assert_eq!(tf.must_haves.len(), 2);
        assert!(tf.must_haves[0].checked);
        assert!(!tf.must_haves[1].checked);
    }

    #[test]
    fn parse_tasks_with_verify() {
        let tf = parse(SAMPLE_TASKS);
        assert_eq!(tf.tasks.len(), 3);
        assert_eq!(tf.tasks[0].verify.as_deref(), Some("cargo test parse"));
        assert_eq!(tf.tasks[1].verify.as_deref(), Some("cargo test validate"));
    }

    #[test]
    fn parse_tasks_with_files() {
        let tf = parse(SAMPLE_TASKS);
        assert_eq!(tf.tasks[0].files, vec!["src/parse.rs", "src/parse/topo.rs"]);
        assert!(tf.tasks[2].files.is_empty());
    }

    #[test]
    fn parse_verify_section() {
        let tf = parse(SAMPLE_TASKS);
        assert_eq!(tf.verify.len(), 2);
        assert_eq!(tf.verify[0].text, "Run tests");
        assert_eq!(tf.verify[0].command.as_deref(), Some("cargo test"));
        assert_eq!(
            tf.verify[1].command.as_deref(),
            Some("cargo build --release")
        );
    }

    #[test]
    fn parse_task_checked_state() {
        let tf = parse(SAMPLE_TASKS);
        assert!(tf.tasks[0].checked);
        assert!(!tf.tasks[1].checked);
        assert!(!tf.tasks[2].checked);
    }

    #[test]
    fn total_and_checked() {
        let tf = parse(SAMPLE_TASKS);
        assert_eq!(tf.total_tasks(), 3);
        assert_eq!(tf.checked_tasks(), 1);
        assert!(!tf.all_checked());
    }

    #[test]
    fn all_checked_when_complete() {
        let input = "## Tasks\n- [x] Done\n  - verify: true\n- [x] Also done\n  - verify: true\n\n## Verify\n- [x] Run tests\n  - command: true\n";
        let tf = parse(input);
        assert!(tf.all_checked());
    }

    #[test]
    fn empty_file() {
        let tf = parse("");
        assert_eq!(tf.total_tasks(), 0);
        assert!(tf.must_haves.is_empty());
    }
}
