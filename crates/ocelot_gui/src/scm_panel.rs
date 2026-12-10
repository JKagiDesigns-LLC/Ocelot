//! Source Control Management panel for Ocelot GUI.
//!
//! Displays current branch, changed files with statuses, and buttons for common SCM operations.
//! Supports Git and SVN repositories.

use std::fs;
use std::process::Command;

/// Represents a changed file with its status.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangedFile {
    pub status: String,
    pub path: String,
}

/// Represents the state of the SCM panel.
#[derive(Debug)]
pub struct ScmPanel {
    pub current_branch: String,
    pub changed_files: Vec<ChangedFile>,
    pub is_svn: bool,
}

impl ScmPanel {
    /// Creates a new SCM panel by detecting the repository type and loading its state.
    pub fn new(project_root: &str) -> Self {
        if fs::metadata(format!("{}/.git", project_root)).is_ok() {
            Self::load_git_repo(project_root)
        } else if fs::metadata(format!("{}/.svn", project_root)).is_ok() {
            Self::load_svn_repo(project_root)
        } else {
            Self {
                current_branch: "No repository".to_string(),
                changed_files: vec![],
                is_svn: false,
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
            current_branch,
            changed_files,
            is_svn: false,
        }
    }

    /// Loads an SVN repository's state (stub implementation).
    fn load_svn_repo(_project_root: &str) -> Self {
        Self {
            current_branch: "SVN repository (stub)".to_string(),
            changed_files: vec![],
            is_svn: true,
        }
    }

    /// Gets the current branch name from a Git repository.
    fn get_current_branch(project_root: &str) -> String {
        let head_path = format!("{}/.git/HEAD", project_root);
        if let Ok(content) = fs::read_to_string(&head_path) {
            let parsed = Self::parse_head_ref(&content);
            if parsed.len() > 8 {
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
        });

        ui.separator();

        if self.changed_files.is_empty() {
            ui.label("No changes");
        } else {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for file in &self.changed_files {
                    ui.horizontal(|ui| {
                        let status_color = match file.status.as_str() {
                            "M" => egui::Color32::YELLOW,
                            "A" => egui::Color32::GREEN,
                            "D" => egui::Color32::RED,
                            "??" => egui::Color32::LIGHT_BLUE,
                            _ => egui::Color32::WHITE,
                        };
                        ui.colored_label(status_color, &file.status);
                        ui.label(&file.path);
                    });
                }
            });
        }

        ui.separator();

        ui.horizontal(|ui| {
            if ui.button("Stage All").clicked() {
                // Implementation would go here
            }
            if ui.button("Unstage All").clicked() {
                // Implementation would go here
            }
        });

        ui.add(egui::TextEdit::singleline(&mut String::new()).hint_text("Commit message"));
        if ui.button("Commit").clicked() {
            // Implementation would go here
        }

        ui.separator();

        ui.horizontal(|ui| {
            if ui.button("Pull").clicked() {
                // Implementation would go here
            }
            if ui.button("Push").clicked() {
                // Implementation would go here
            }
        });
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
}
