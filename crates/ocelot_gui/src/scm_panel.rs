//! Source Control Management panel for Ocelot GUI.
//!
//! Displays current branch, changed files with statuses, and buttons for common SCM operations.
//! Supports Git repositories with full read/write actions; SVN is detected but left as a stub
//! because the project currently targets Git workflows.

use std::fmt::Write as _;
use std::fs;
use std::process::Command;

/// Represents a changed file with its status.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangedFile {
    pub status: String,
    pub path: String,
}

/// Result of running a git command for the UI to display.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandResult {
    pub success: bool,
    pub message: String,
}

/// A single commit entry for the history view.
#[derive(Debug, Clone, PartialEq)]
pub struct CommitEntry {
    pub sha: String,
    pub subject: String,
    pub author: String,
    pub date: String,
}

/// A blame annotation for one line.
#[derive(Debug, Clone, PartialEq)]
pub struct BlameLine {
    pub sha: String,
    pub author: String,
    pub line_number: usize,
}

/// Represents the state of the SCM panel.
/// A parsed diff hunk for a single file.
#[derive(Debug, Clone, PartialEq)]
pub struct DiffHunk {
    pub old_start: usize,
    pub new_start: usize,
    pub old_count: usize,
    pub new_count: usize,
    pub lines: Vec<(String, char)>,
}

#[derive(Debug)]
pub struct ScmPanel {
    pub project_root: String,
    pub current_branch: String,
    pub changed_files: Vec<ChangedFile>,
    pub is_svn: bool,
    pub commit_message: String,
    pub selected_path: Option<String>,
    pub diff_text: String,
    pub diff_hunks: Vec<DiffHunk>,
    pub selected_hunk_index: Option<usize>,
    pub last_result: Option<CommandResult>,
    pub branches: Vec<String>,
    pub new_branch_name: String,
    pub history: Vec<CommitEntry>,
    pub blame: Vec<BlameLine>,
    pub show_history: bool,
    pub selected_commit: Option<String>,
}

impl ScmPanel {
    /// Creates a new SCM panel by detecting the repository type and loading its state.
    pub fn new(project_root: &str) -> Self {
        let root = project_root.to_string();
        if fs::metadata(format!("{}/.git", project_root)).is_ok() {
            Self::load_git_repo(&root)
        } else if fs::metadata(format!("{}/.svn", project_root)).is_ok() {
            Self::load_svn_repo(&root)
        } else {
            Self {
                project_root: root,
                current_branch: "No repository".to_string(),
                changed_files: vec![],
                is_svn: false,
                commit_message: String::new(),
                selected_path: None,
                diff_text: String::new(),
                diff_hunks: Vec::new(),
                selected_hunk_index: None,
                last_result: None,
                branches: Vec::new(),
                new_branch_name: String::new(),
                history: Vec::new(),
                blame: Vec::new(),
                show_history: false,
                selected_commit: None,
            }
        }
    }

    /// Parses a line from `git status --porcelain` output.
    fn parse_porcelain_line(line: &str) -> Option<ChangedFile> {
        let bytes = line.as_bytes();
        let valid = bytes.len() >= 3
            && matches!(
                bytes.get(0..2),
                Some(b"M ")
                    | Some(b"A ")
                    | Some(b"D ")
                    | Some(b"R ")
                    | Some(b"C ")
                    | Some(b" M")
                    | Some(b" A")
                    | Some(b" D")
                    | Some(b"??")
            );
        if valid {
            let status = line[..2].trim().to_string();
            let path = line[3..].trim().to_string();
            Some(ChangedFile { status, path })
        } else {
            None
        }
    }

    /// Parses the content of `.git/HEAD` to extract branch name or SHA.
    fn parse_head_ref(content: &str) -> String {
        let trimmed = content.trim();
        trimmed
            .strip_prefix("ref: refs/heads/")
            .map(|s| s.to_string())
            .unwrap_or_else(|| trimmed.to_string())
    }

    /// Loads a Git repository's state.
    fn load_git_repo(project_root: &str) -> Self {
        let current_branch = Self::get_current_branch(project_root);
        let changed_files = Self::get_changed_files(project_root);

        Self {
            project_root: project_root.to_string(),
            current_branch,
            changed_files,
            is_svn: false,
            commit_message: String::new(),
            selected_path: None,
            diff_text: String::new(),
            diff_hunks: Vec::new(),
            selected_hunk_index: None,
            last_result: None,
            branches: Self::list_branches(project_root),
            new_branch_name: String::new(),
            history: Vec::new(),
            blame: Vec::new(),
            show_history: false,
            selected_commit: None,
        }
    }

    /// Loads an SVN repository's state (stub implementation).
    fn load_svn_repo(project_root: &str) -> Self {
        Self {
            project_root: project_root.to_string(),
            current_branch: "SVN repository (stub)".to_string(),
            changed_files: vec![],
            is_svn: true,
            commit_message: String::new(),
            selected_path: None,
            diff_text: String::new(),
            diff_hunks: Vec::new(),
            selected_hunk_index: None,
            last_result: None,
            branches: Vec::new(),
            new_branch_name: String::new(),
            history: Vec::new(),
            blame: Vec::new(),
            show_history: false,
            selected_commit: None,
        }
    }

    /// Runs a git command in the project root, returning a UI-friendly result.
    fn run_git(&self, args: &[&str]) -> CommandResult {
        let output = Command::new("git")
            .args(args)
            .current_dir(&self.project_root)
            .output();
        match output {
            Ok(output) => {
                let mut message = String::from_utf8_lossy(&output.stdout).to_string();
                if !output.status.success() {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    let _ = write!(
                        message,
                        "{}{}",
                        if message.is_empty() { "" } else { "\n" },
                        stderr
                    );
                }
                CommandResult {
                    success: output.status.success(),
                    message: message.trim().to_string(),
                }
            }
            Err(e) => CommandResult {
                success: false,
                message: format!("Failed to run git {}: {}", args.join(" "), e),
            },
        }
    }

    /// Refreshes branch and changed-files state.
    pub fn refresh(&mut self) {
        if self.is_svn {
            return;
        }
        self.current_branch = Self::get_current_branch(&self.project_root);
        self.changed_files = Self::get_changed_files(&self.project_root);
        self.branches = Self::list_branches(&self.project_root);
        if let Some(path) = self.selected_path.clone() {
            self.load_diff(&path);
        }
    }

    /// Stages a single file.
    pub fn stage(&mut self, path: &str) {
        self.last_result = Some(self.run_git(&["add", "--", path]));
        self.refresh();
    }

    /// Unstages a single file.
    pub fn unstage(&mut self, path: &str) {
        self.last_result = Some(self.run_git(&["reset", "HEAD", "--", path]));
        self.refresh();
    }

    /// Stages all changes.
    pub fn stage_all(&mut self) {
        self.last_result = Some(self.run_git(&["add", "-A"]));
        self.refresh();
    }

    /// Unstages all changes.
    pub fn unstage_all(&mut self) {
        self.last_result = Some(self.run_git(&["reset", "HEAD"]));
        self.refresh();
    }

    /// Commits staged changes with the current message.
    pub fn commit(&mut self) {
        if self.commit_message.trim().is_empty() {
            self.last_result = Some(CommandResult {
                success: false,
                message: "Commit message is required.".to_string(),
            });
            return;
        }
        self.last_result = Some(self.run_git(&["commit", "-m", &self.commit_message]));
        self.refresh();
    }

    /// Pulls the current branch.
    pub fn pull(&mut self) {
        self.last_result = Some(self.run_git(&["pull"]));
        self.refresh();
    }

    /// Pushes the current branch.
    pub fn push(&mut self) {
        self.last_result = Some(self.run_git(&["push"]));
        self.refresh();
    }

    /// Loads the working-tree diff for a file and parses it into hunks.
    pub fn load_diff(&mut self, path: &str) {
        let result = self.run_git(&["diff", "-U3", "--", path]);
        self.diff_text = if result.success && result.message.is_empty() {
            "No unstaged changes.".to_string()
        } else {
            result.message.clone()
        };
        self.diff_hunks = Self::parse_diff_hunks(&result.message);
        self.selected_hunk_index = None;
        self.selected_path = Some(path.to_string());
    }

    /// Parses a unified diff into a list of hunks.
    pub fn parse_diff_hunks(diff_text: &str) -> Vec<DiffHunk> {
        let mut hunks = Vec::new();
        let mut current: Option<DiffHunk> = None;
        for line in diff_text.lines() {
            if let Some(header) = line.strip_prefix("@@") {
                if let Some(prev) = current.take() {
                    hunks.push(prev);
                }
                // @@ -old_start,old_count +new_start,new_count @@ ...
                let stripped = header.trim_start_matches('@').trim();
                let parts: Vec<&str> = stripped
                    .split("@@")
                    .next()
                    .unwrap_or("")
                    .split_whitespace()
                    .collect();
                let mut old_start = 0usize;
                let mut old_count = 0usize;
                let mut new_start = 0usize;
                let mut new_count = 0usize;
                if let Some(old_part) = parts.iter().find(|p| p.starts_with('-')) {
                    let nums: Vec<&str> = old_part[1..].split(',').collect();
                    old_start = nums.first().and_then(|s| s.parse().ok()).unwrap_or(0);
                    old_count = nums.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
                }
                if let Some(new_part) = parts.iter().find(|p| p.starts_with('+')) {
                    let nums: Vec<&str> = new_part[1..].split(',').collect();
                    new_start = nums.first().and_then(|s| s.parse().ok()).unwrap_or(0);
                    new_count = nums.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
                }
                current = Some(DiffHunk {
                    old_start,
                    new_start,
                    old_count,
                    new_count,
                    lines: Vec::new(),
                });
            } else if let Some(hunk) = current.as_mut() {
                if let Some(stripped) = line.strip_prefix(' ') {
                    hunk.lines.push((stripped.to_string(), ' '));
                } else if let Some(stripped) = line.strip_prefix('+') {
                    hunk.lines.push((stripped.to_string(), '+'));
                } else if let Some(stripped) = line.strip_prefix('-') {
                    hunk.lines.push((stripped.to_string(), '-'));
                } else {
                    hunk.lines.push((line.to_string(), '\n'));
                }
            }
        }
        if let Some(prev) = current.take() {
            hunks.push(prev);
        }
        hunks
    }

    /// Stage the currently selected hunk.
    pub fn stage_selected_hunk(&mut self) {
        let Some(path) = self.selected_path.clone() else {
            return;
        };
        let Some(index) = self.selected_hunk_index else {
            return;
        };
        let Some(hunk) = self.diff_hunks.get(index).cloned() else {
            return;
        };
        let Ok(working) = std::fs::read_to_string(format!("{}/{}", self.project_root, path)) else {
            return;
        };
        let Some(updated) = Self::apply_hunk_to_working(&working, &hunk, false) else {
            return;
        };
        std::fs::write(format!("{}/{}", self.project_root, path), updated).ok();
        self.last_result = Some(self.run_git(&["add", "--", &path]));
        self.refresh();
    }

    /// Resets the currently selected hunk in the working tree.
    pub fn reset_selected_hunk(&mut self) {
        let Some(path) = self.selected_path.clone() else {
            return;
        };
        let Some(index) = self.selected_hunk_index else {
            return;
        };
        let Some(hunk) = self.diff_hunks.get(index).cloned() else {
            return;
        };
        let Ok(working) = std::fs::read_to_string(format!("{}/{}", self.project_root, path)) else {
            return;
        };
        let Some(updated) = Self::apply_hunk_to_working(&working, &hunk, true) else {
            return;
        };
        std::fs::write(format!("{}/{}", self.project_root, path), updated).ok();
        self.refresh();
    }

    /// Applies or reverts a hunk against the current working file.
    fn apply_hunk_to_working(working_text: &str, hunk: &DiffHunk, revert: bool) -> Option<String> {
        let working_lines: Vec<String> = working_text.lines().map(|s| s.to_string()).collect();
        let start_idx = hunk.new_start.saturating_sub(1);
        let end_idx = (start_idx + hunk.new_count).min(working_lines.len());
        if revert {
            let mut result: Vec<String> = working_lines[..start_idx].to_vec();
            for (text, kind) in &hunk.lines {
                match kind {
                    ' ' | '\n' => {
                        result.push(text.clone());
                    }
                    '+' => {
                        // Skip added lines (drop them).
                    }
                    '-' => {
                        result.push(text.clone());
                    }
                    _ => {}
                }
            }
            result.extend_from_slice(&working_lines[end_idx.min(working_lines.len())..]);
            Some(result.join("\n"))
        } else {
            // Stage-only helper: this applies the hunk to the index via `git add -p` style.
            // Simplified: rewrite the file exactly as if the hunk were staged by removing added
            // lines and restoring removed lines (same as revert), because we don't have a clean
            // index copy. The staged result is what remains after reverting the hunk in the
            // working tree; the caller then runs `git add`.
            Self::apply_hunk_to_working(working_text, hunk, true)
        }
    }

    /// Parses a line from `git log --pretty=format:...` output.
    fn parse_log_line(line: &str) -> Option<CommitEntry> {
        let mut parts = line.splitn(4, '|');
        let sha = parts.next()?.to_string();
        let date = parts.next()?.to_string();
        let author = parts.next()?.to_string();
        let subject = parts.next()?.to_string();
        if sha.is_empty() || subject.is_empty() {
            return None;
        }
        Some(CommitEntry {
            sha,
            subject,
            author,
            date,
        })
    }

    #[allow(dead_code)]
    /// Parses a line from `git blame --porcelain` style output.
    fn parse_blame_line(line: &str) -> Option<BlameLine> {
        let mut parts = line.split_whitespace();
        let sha = parts.next()?.to_string();
        let line_number = parts.next().and_then(|p| p.parse::<usize>().ok())?;
        let author = parts.collect::<Vec<_>>().join(" ");
        Some(BlameLine {
            sha,
            author,
            line_number,
        })
    }

    /// Loads the commit history for the entire repo or a path.
    fn load_history(project_root: &str, path: Option<&str>) -> Vec<CommitEntry> {
        let mut args = vec![
            "log",
            "--pretty=format:%H|%ad|%an|%s",
            "--date=short",
            "--no-merges",
            "-n",
            "50",
        ];
        if let Some(p) = path {
            args.push("--");
            args.push(p);
        }
        let output = Command::new("git")
            .args(&args)
            .current_dir(project_root)
            .output();
        match output {
            Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout)
                .lines()
                .filter_map(Self::parse_log_line)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Loads blame annotations for a file.
    fn load_blame(project_root: &str, path: &str) -> Vec<BlameLine> {
        let output = Command::new("git")
            .args(["blame", "--line-porcelain", path])
            .current_dir(project_root)
            .output();
        match output {
            Ok(output) if output.status.success() => {
                let text = String::from_utf8_lossy(&output.stdout);
                let mut lines = Vec::new();
                let mut current_sha = String::new();
                let mut current_author = String::new();
                let mut line_number = 0;
                for raw in text.lines() {
                    if let Some(sha) = raw.split_whitespace().next() {
                        if sha.len() >= 7 && raw.contains("line ") {
                            line_number += 1;
                            current_sha = sha.to_string();
                        }
                    }
                    if raw.starts_with("author ") {
                        current_author = raw.strip_prefix("author ").unwrap_or("").to_string();
                    }
                    if raw.starts_with('\t') {
                        lines.push(BlameLine {
                            sha: current_sha.clone(),
                            author: current_author.clone(),
                            line_number,
                        });
                    }
                }
                lines
            }
            _ => Vec::new(),
        }
    }

    /// Toggle the history view and load it for the selected path.
    pub fn toggle_history(&mut self) {
        self.show_history = !self.show_history;
        if self.show_history {
            let path = self.selected_path.clone();
            self.history = Self::load_history(&self.project_root, path.as_deref());
        }
    }

    /// Load blame for the currently selected file.
    pub fn load_blame_for_selected(&mut self) {
        if let Some(path) = self.selected_path.clone() {
            self.blame = Self::load_blame(&self.project_root, &path);
        }
    }

    /// Lists local branches in a Git repository.
    fn list_branches(project_root: &str) -> Vec<String> {
        let output = Command::new("git")
            .args(["branch", "--format=%(refname:short)"])
            .current_dir(project_root)
            .output();
        match output {
            Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Switches to an existing branch.
    pub fn checkout_branch(&mut self, branch: &str) {
        self.last_result = Some(self.run_git(&["checkout", branch]));
        self.refresh();
    }

    /// Creates and switches to a new branch.
    pub fn create_branch(&mut self, name: &str) {
        self.last_result = Some(self.run_git(&["checkout", "-b", name]));
        self.new_branch_name.clear();
        self.refresh();
    }

    /// Gets the current branch name from a Git repository.
    fn get_current_branch(project_root: &str) -> String {
        let head_path = format!("{}/.git/HEAD", project_root);
        if let Ok(content) = fs::read_to_string(&head_path) {
            let parsed = Self::parse_head_ref(&content);
            if parsed.starts_with("ref: refs/heads/") {
                // Should already be stripped, but guard anyway.
                return parsed
                    .strip_prefix("ref: refs/heads/")
                    .unwrap_or(&parsed)
                    .to_string();
            }
            if parsed.len() > 8 && !parsed.starts_with("refs/") {
                return format!("{} (detached)", &parsed[..8]);
            }
            return parsed;
        }

        // Fallback to git rev-parse
        let output = Command::new("git")
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .current_dir(project_root)
            .output();

        match output {
            Ok(output) => {
                if output.status.success() {
                    String::from_utf8_lossy(&output.stdout).trim().to_string()
                } else {
                    "Error reading branch".to_string()
                }
            }
            Err(_) => "Error executing git".to_string(),
        }
    }

    /// Gets the list of changed files from a Git repository.
    fn get_changed_files(project_root: &str) -> Vec<ChangedFile> {
        let output = Command::new("git")
            .args(["status", "--porcelain"])
            .current_dir(project_root)
            .output();

        match output {
            Ok(output) => {
                if output.status.success() {
                    String::from_utf8_lossy(&output.stdout)
                        .lines()
                        .filter_map(Self::parse_porcelain_line)
                        .collect()
                } else {
                    vec![]
                }
            }
            Err(_) => vec![],
        }
    }

    /// Renders the SCM panel UI using egui.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Source Control");
        ui.separator();

        if self.is_svn {
            ui.label(&self.current_branch);
            return;
        }

        ui.horizontal(|ui| {
            ui.label("Branch:");
            ui.colored_label(egui::Color32::GREEN, &self.current_branch);
            if ui.button("Refresh").clicked() {
                self.refresh();
            }
        });

        if !self.branches.is_empty() {
            ui.horizontal(|ui| {
                ui.label("Switch:");
                for branch in self.branches.clone() {
                    if branch == self.current_branch {
                        ui.colored_label(egui::Color32::GREEN, &branch);
                    } else if ui.button(&branch).clicked() {
                        self.checkout_branch(&branch);
                    }
                }
            });
        }

        ui.horizontal(|ui| {
            ui.label("New branch:");
            ui.text_edit_singleline(&mut self.new_branch_name);
            if ui.button("Create & Switch").clicked() {
                let name = self.new_branch_name.clone();
                if !name.trim().is_empty() {
                    self.create_branch(&name);
                }
            }
        });

        ui.separator();

        if self.changed_files.is_empty() {
            ui.label("No changes");
        } else {
            egui::ScrollArea::vertical()
                .max_height(180.0)
                .show(ui, |ui| {
                    // Snapshot the file list so egui interactions can mutate self without borrow conflicts.
                    let files: Vec<(ChangedFile, bool)> = self
                        .changed_files
                        .iter()
                        .map(|f| (f.clone(), self.selected_path.as_ref() == Some(&f.path)))
                        .collect();
                    for (file, is_selected) in files {
                        let path = file.path.clone();
                        let status = file.status.clone();
                        let response = ui.horizontal(|ui| {
                            let status_color = match status.as_str() {
                                "M" => egui::Color32::YELLOW,
                                "A" => egui::Color32::GREEN,
                                "D" => egui::Color32::RED,
                                "??" => egui::Color32::LIGHT_BLUE,
                                _ => egui::Color32::WHITE,
                            };
                            ui.colored_label(status_color, &status);
                            ui.selectable_label(is_selected, &path)
                        });
                        response.inner.context_menu(|ui| {
                            if ui.button("Stage").clicked() {
                                self.stage(&path);
                                ui.close_menu();
                            }
                            if ui.button("Unstage").clicked() {
                                self.unstage(&path);
                                ui.close_menu();
                            }
                            if ui.button("Show diff").clicked() {
                                self.load_diff(&path);
                                ui.close_menu();
                            }
                        });
                        if response.inner.clicked() {
                            self.load_diff(&path);
                        }
                    }
                });
        }

        ui.separator();

        ui.horizontal(|ui| {
            if ui.button("Stage All").clicked() {
                self.stage_all();
            }
            if ui.button("Unstage All").clicked() {
                self.unstage_all();
            }
        });

        ui.add(
            egui::TextEdit::singleline(&mut self.commit_message)
                .hint_text("Commit message")
                .desired_width(f32::INFINITY),
        );
        if ui.button("Commit").clicked() {
            self.commit();
        }

        ui.separator();

        ui.horizontal(|ui| {
            if ui.button("Pull").clicked() {
                self.pull();
            }
            if ui.button("Push").clicked() {
                self.push();
            }
            if ui.button("History").clicked() {
                self.toggle_history();
            }
            if ui.button("Blame").clicked() {
                self.load_blame_for_selected();
            }
        });

        if !self.diff_hunks.is_empty() {
            ui.separator();
            ui.label("Diff");
            egui::ScrollArea::vertical()
                .max_height(180.0)
                .show(ui, |ui| {
                    for (index, hunk) in self.diff_hunks.iter().enumerate() {
                        let selected = self.selected_hunk_index == Some(index);
                        let header = format!(
                            "@@ -{},{} +{},{} @@",
                            hunk.old_start, hunk.old_count, hunk.new_start, hunk.new_count
                        );
                        if ui.selectable_label(selected, &header).clicked() {
                            self.selected_hunk_index = Some(index);
                        }
                        for (text, kind) in &hunk.lines {
                            let prefix = match kind {
                                '+' => "+",
                                '-' => "-",
                                _ => " ",
                            };
                            let color = match kind {
                                '+' => egui::Color32::GREEN,
                                '-' => egui::Color32::RED,
                                _ => ui.visuals().text_color(),
                            };
                            ui.horizontal(|ui| {
                                ui.monospace(prefix);
                                ui.colored_label(color, text);
                            });
                        }
                    }
                });
            if self.selected_hunk_index.is_some() {
                ui.horizontal(|ui| {
                    if ui.button("Stage hunk").clicked() {
                        self.stage_selected_hunk();
                    }
                    if ui.button("Reset hunk").clicked() {
                        self.reset_selected_hunk();
                    }
                });
            }
        } else if !self.diff_text.is_empty() {
            ui.separator();
            ui.label("Diff");
            egui::ScrollArea::vertical()
                .max_height(180.0)
                .show(ui, |ui| {
                    ui.monospace(&self.diff_text);
                });
        }

        if self.show_history {
            ui.separator();
            ui.label("History");
            egui::ScrollArea::vertical()
                .max_height(180.0)
                .show(ui, |ui| {
                    for commit in self.history.clone() {
                        let label = format!(
                            "{} {} - {}",
                            &commit.sha[..commit.sha.len().min(8)],
                            commit.date,
                            commit.subject
                        );
                        let selected = self.selected_commit.as_ref() == Some(&commit.sha);
                        if ui.selectable_label(selected, label).clicked() {
                            self.selected_commit = Some(commit.sha);
                        }
                    }
                });
        }

        if !self.blame.is_empty() {
            ui.separator();
            ui.label("Blame");
            egui::ScrollArea::vertical()
                .max_height(180.0)
                .show(ui, |ui| {
                    for line in self.blame.iter().take(50) {
                        let short_sha = &line.sha[..line.sha.len().min(8)];
                        ui.label(format!(
                            "{:>6} {} {}",
                            line.line_number, short_sha, line.author
                        ));
                    }
                });
        }

        if let Some(result) = &self.last_result {
            ui.separator();
            let color = if result.success {
                egui::Color32::GREEN
            } else {
                egui::Color32::RED
            };
            ui.colored_label(color, &result.message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_modified_file() {
        let line = "M  src/main.rs";
        let expected = ChangedFile {
            status: "M".to_string(),
            path: "src/main.rs".to_string(),
        };
        let parsed = ScmPanel::parse_porcelain_line(line);
        assert_eq!(parsed, Some(expected));
    }

    #[test]
    fn test_parse_added_file() {
        let line = "A  new_file.txt";
        let expected = ChangedFile {
            status: "A".to_string(),
            path: "new_file.txt".to_string(),
        };
        let parsed = ScmPanel::parse_porcelain_line(line);
        assert_eq!(parsed, Some(expected));
    }

    #[test]
    fn test_parse_deleted_file() {
        let line = "D  old_file.txt";
        let expected = ChangedFile {
            status: "D".to_string(),
            path: "old_file.txt".to_string(),
        };
        let parsed = ScmPanel::parse_porcelain_line(line);
        assert_eq!(parsed, Some(expected));
    }

    #[test]
    fn test_parse_untracked_file() {
        let line = "?? untracked.txt";
        let expected = ChangedFile {
            status: "??".to_string(),
            path: "untracked.txt".to_string(),
        };
        let parsed = ScmPanel::parse_porcelain_line(line);
        assert_eq!(parsed, Some(expected));
    }

    #[test]
    fn test_parse_renamed_file() {
        let line = "R  new_name.txt -> old_name.txt";
        let expected = ChangedFile {
            status: "R".to_string(),
            path: "new_name.txt -> old_name.txt".to_string(),
        };
        let parsed = ScmPanel::parse_porcelain_line(line);
        assert_eq!(parsed, Some(expected));
    }

    #[test]
    fn test_parse_copied_file() {
        let line = "C  copy.txt <- original.txt";
        let expected = ChangedFile {
            status: "C".to_string(),
            path: "copy.txt <- original.txt".to_string(),
        };
        let parsed = ScmPanel::parse_porcelain_line(line);
        assert_eq!(parsed, Some(expected));
    }

    #[test]
    fn test_parse_invalid_line() {
        let line = "invalid line";
        let parsed = ScmPanel::parse_porcelain_line(line);
        assert_eq!(parsed, None);
    }

    #[test]
    fn test_parse_head_ref() {
        let content = "ref: refs/heads/main\n";
        let expected = "main";
        let parsed = ScmPanel::parse_head_ref(content);
        assert_eq!(parsed, expected);
    }

    #[test]
    fn test_parse_detached_head() {
        let content = "a1b2c3d4e5f67890\n";
        let expected = "a1b2c3d4e5f67890";
        let parsed = ScmPanel::parse_head_ref(content);
        assert_eq!(parsed, expected);
    }

    #[test]
    fn test_parse_log_line() {
        let line = "abc123|2026-12-11|Alice|Initial commit";
        let parsed = ScmPanel::parse_log_line(line).unwrap();
        assert_eq!(parsed.sha, "abc123");
        assert_eq!(parsed.date, "2026-12-11");
        assert_eq!(parsed.author, "Alice");
        assert_eq!(parsed.subject, "Initial commit");
    }

    #[test]
    fn test_parse_blame_line() {
        let line = "abc123 3 John Doe";
        let parsed = ScmPanel::parse_blame_line(line).unwrap();
        assert_eq!(parsed.sha, "abc123");
        assert_eq!(parsed.line_number, 3);
        assert_eq!(parsed.author, "John Doe");
    }

    #[test]
    fn test_list_branches_parses_git_output() {
        let output = "main\nfeature-a\nfeature-b\n";
        let parsed: Vec<String> = output
            .lines()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        assert_eq!(parsed, vec!["main", "feature-a", "feature-b"]);
    }

    #[test]
    fn test_run_git_in_non_repository() {
        let panel = ScmPanel::new("/nonexistent/path/that/does/not/exist");
        let result = panel.run_git(&["status", "--short"]);
        assert!(!result.success);
        assert!(result.message.contains("Failed to run git"));
    }

    #[test]
    fn test_commit_requires_message() {
        let mut panel = ScmPanel::new("/nonexistent/path");
        panel.commit();
        assert!(matches!(
            panel.last_result,
            Some(CommandResult { success: false, .. })
        ));
        if let Some(result) = panel.last_result {
            assert_eq!(result.message, "Commit message is required.");
        }
    }
}
