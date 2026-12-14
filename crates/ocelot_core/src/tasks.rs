//! Workspace build/test tasks, the Eclipse and Visual Studio idea of a "build
//! configuration" in a file instead of a dialog.
//!
//! Ocelot reads `<workspace>/.ocelot/tasks.json`, and falls back to
//! `<workspace>/.vscode/tasks.json` so a project that already carries VS Code's
//! task file gets its build task without rewriting it. Both shapes are parsed;
//! the VS Code shape is normalised into [`TaskSpec`].

use std::path::{Path, PathBuf};

use serde::Deserialize;

/// What a task is for, which decides which menu and palette entry runs it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TaskGroup {
    #[default]
    Run,
    Build,
    Test,
}

/// One runnable task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskSpec {
    /// Human label, shown in menus and the palette.
    pub label: String,
    /// The command line to run, split the way a shell would word-split it.
    pub command: String,
    /// Extra arguments appended to the command.
    pub args: Vec<String>,
    /// Working directory, defaulting to the workspace root.
    pub cwd: Option<PathBuf>,
    /// Which group the task belongs to.
    pub group: TaskGroup,
}

/// The parsed task file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TasksFile {
    pub tasks: Vec<TaskSpec>,
}

impl TasksFile {
    /// The tasks of one group, in file order.
    pub fn of_group(&self, group: TaskGroup) -> Vec<&TaskSpec> {
        self.tasks.iter().filter(|t| t.group == group).collect()
    }
}

/// Load the task file for `root`: `.ocelot/tasks.json` first, then
/// `.vscode/tasks.json`. `Ok(None)` when neither exists, which is the normal
/// state of a fresh project and not an error.
pub fn load(root: &Path) -> Result<Option<TasksFile>, String> {
    let primary = root.join(".ocelot").join("tasks.json");
    if primary.is_file() {
        let text = std::fs::read_to_string(&primary).map_err(|e| e.to_string())?;
        return parse(&text, root).map(Some);
    }
    let vscode = root.join(".vscode").join("tasks.json");
    if vscode.is_file() {
        let text = std::fs::read_to_string(&vscode).map_err(|e| e.to_string())?;
        return parse(&text, root).map(Some);
    }
    Ok(None)
}

/// Wire format of a task file: either Ocelot's own list shape or VS Code's
/// `{version, tasks: [...]}` object.
#[derive(Debug, Deserialize)]
struct Wire {
    #[serde(default)]
    tasks: Vec<WireTask>,
}

#[derive(Debug, Deserialize)]
struct WireTask {
    #[serde(default)]
    label: String,
    /// VS Code's `command` is the program; Ocelot's is the whole line.
    /// (VS Code's `type` field is ignored on purpose: every task runs through a
    /// shell here, so whether VS Code called it "shell" or "process" changes nothing.)
    #[serde(default)]
    command: String,
    #[serde(default)]
    args: Vec<serde_json::Value>,
    #[serde(default)]
    options: WireOptions,
    #[serde(default)]
    group: WireGroup,
}

#[derive(Debug, Default, Deserialize)]
struct WireOptions {
    #[serde(default)]
    cwd: Option<String>,
}

/// `group` is a bare string in Ocelot's shape and an object in VS Code's.
#[derive(Debug, Default, Deserialize)]
#[serde(untagged)]
enum WireGroup {
    Kind(String),
    Object {
        #[serde(default)]
        kind: Option<String>,
        /// VS Code spells the test/build hints as booleans on `group`.
        #[serde(default, rename = "isDefault")]
        is_default: Option<bool>,
    },
    #[default]
    Absent,
}

/// Parse a task document, normalising whichever shape it is.
pub fn parse(text: &str, root: &Path) -> Result<TasksFile, String> {
    let wire: Wire = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut tasks = Vec::new();
    for task in wire.tasks {
        let label = if task.label.is_empty() {
            task.command.clone()
        } else {
            task.label.clone()
        };
        let args = task
            .args
            .iter()
            .map(|a| match a {
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            })
            .collect();
        let cwd_wire = task.options.cwd.clone();
        let cwd = cwd_wire
            .map(|c| {
                let path = PathBuf::from(c);
                if path.is_absolute() {
                    path
                } else {
                    root.join(path)
                }
            })
            .or_else(|| Some(root.to_path_buf()));
        tasks.push(TaskSpec {
            label,
            command: task.command.clone(),
            args,
            cwd,
            group: group_of(&task),
        });
    }
    Ok(TasksFile { tasks })
}

/// Which group a wire task belongs to: VS Code's `group.kind`, then its
/// `isDefault` hints, else `Run`.
fn group_of(task: &WireTask) -> TaskGroup {
    match &task.group {
        WireGroup::Kind(kind) => match kind.as_str() {
            "build" => TaskGroup::Build,
            "test" => TaskGroup::Test,
            _ => TaskGroup::Run,
        },
        WireGroup::Object { kind, is_default } => match kind.as_deref() {
            Some("build") => TaskGroup::Build,
            Some("test") => TaskGroup::Test,
            // VS Code marks the default build task without a kind; "test" is
            // never a default in VS Code, so a bare default means build.
            _ if *is_default == Some(true) => TaskGroup::Build,
            _ => TaskGroup::Run,
        },
        WireGroup::Absent => TaskGroup::Run,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ocelot's own shape: a plain list under `tasks`.
    #[test]
    fn parses_the_ocelot_shape() {
        let body = r#"{
            "tasks": [
                {"label": "build", "command": "cargo", "args": ["build"], "group": "build"},
                {"label": "test", "command": "cargo", "args": ["test"], "group": "test"},
                {"label": "serve", "command": "cargo", "args": ["run"], "group": "run"}
            ]
        }"#;
        let file = parse(body, Path::new("/ws")).expect("parse");
        assert_eq!(file.tasks.len(), 3);
        assert_eq!(file.of_group(TaskGroup::Build).len(), 1);
        assert_eq!(file.of_group(TaskGroup::Test).len(), 1);
        assert_eq!(file.of_group(TaskGroup::Run).len(), 1);
        let build = &file.tasks[0];
        assert_eq!(build.command, "cargo");
        assert_eq!(build.args, vec!["build".to_string()]);
        assert_eq!(build.cwd.as_deref(), Some(Path::new("/ws")));
    }

    /// VS Code's shape normalises: `type: shell`, string-or-value args,
    /// `options.cwd` relative to the workspace, `group: build`.
    #[test]
    fn parses_the_vscode_shape() {
        let body = r#"{
            "version": "2.0.0",
            "tasks": [
                {
                    "label": "compile",
                    "type": "shell",
                    "command": "cargo build --release",
                    "args": ["--features", "cli"],
                    "options": {"cwd": "${workspaceFolder}"},
                    "group": {"kind": "build", "isDefault": true}
                },
                {
                    "label": "unit",
                    "type": "process",
                    "command": "cargo",
                    "args": ["test"],
                    "group": {"kind": "test"}
                }
            ]
        }"#;
        let file = parse(body, Path::new("/ws")).expect("parse");
        assert_eq!(file.tasks.len(), 2);
        assert_eq!(file.of_group(TaskGroup::Build)[0].label, "compile");
        assert_eq!(file.of_group(TaskGroup::Test)[0].label, "unit");
    }

    /// A bare VS Code default group means build; nothing means run.
    #[test]
    fn group_falls_back_sensibly() {
        let body = r#"{
            "tasks": [
                {"label": "a", "command": "true", "group": {"isDefault": true}},
                {"label": "b", "command": "true"}
            ]
        }"#;
        let file = parse(body, Path::new("/ws")).expect("parse");
        assert_eq!(file.tasks[0].group, TaskGroup::Build);
        assert_eq!(file.tasks[1].group, TaskGroup::Run);
    }

    /// A missing task file is a normal empty state, not an error.
    #[test]
    fn a_missing_file_is_none() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert!(load(dir.path()).expect("load").is_none());
    }

    /// `.ocelot/tasks.json` wins over `.vscode/tasks.json` when both exist.
    #[test]
    fn the_ocelot_file_wins_when_both_exist() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir_all(dir.path().join(".ocelot")).unwrap();
        std::fs::create_dir_all(dir.path().join(".vscode")).unwrap();
        std::fs::write(
            dir.path().join(".ocelot").join("tasks.json"),
            r#"{"tasks":[{"label":"mine","command":"true","group":"build"}]}"#,
        )
        .unwrap();
        std::fs::write(
            dir.path().join(".vscode").join("tasks.json"),
            r#"{"tasks":[{"label":"theirs","command":"true","group":"build"}]}"#,
        )
        .unwrap();
        let file = load(dir.path()).expect("load").expect("some file");
        assert_eq!(file.tasks[0].label, "mine");
    }
}
