//! A line diff for the editor's compare view.
//!
//! Classic LCS dynamic programming over lines, capped so a pathological
//! document cannot blow up memory: past the cap the two sides are reported
//! as one deletion block and one addition block, which is less pretty but
//! always available.

/// What happened to a line between the two versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind {
    Equal,
    Added,
    Removed,
}

/// One line of the comparison, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct DiffLine {
    pub kind: DiffKind,
    pub text: String,
}

/// Lines past which the pairwise table is abandoned for the block fallback.
const LCS_CAP: usize = 1500;

/// Compare two documents line by line, in document order.
pub fn diff_lines(old: &str, new: &str) -> Vec<DiffLine> {
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    if old_lines.len() > LCS_CAP || new_lines.len() > LCS_CAP {
        let mut out = Vec::with_capacity(old_lines.len() + new_lines.len());
        for line in old_lines {
            out.push(DiffLine {
                kind: DiffKind::Removed,
                text: line.to_string(),
            });
        }
        for line in new_lines {
            out.push(DiffLine {
                kind: DiffKind::Added,
                text: line.to_string(),
            });
        }
        return out;
    }
    let n = old_lines.len();
    let m = new_lines.len();
    // table[i][j] = LCS length of old[i..] and new[j..]
    let mut table = vec![0u32; (n + 1) * (m + 1)];
    for i in (0..=n).rev() {
        for j in (0..=m).rev() {
            let value = if i == n || j == m {
                0
            } else if old_lines[i] == new_lines[j] {
                table[(i + 1) * (m + 1) + (j + 1)] + 1
            } else {
                table[(i + 1) * (m + 1) + j].max(table[i * (m + 1) + (j + 1)])
            };
            table[i * (m + 1) + j] = value;
        }
    }
    let mut out: Vec<DiffLine> = Vec::with_capacity(n + m);
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if old_lines[i] == new_lines[j] {
            out.push(DiffLine {
                kind: DiffKind::Equal,
                text: old_lines[i].to_string(),
            });
            i += 1;
            j += 1;
        } else if table[(i + 1) * (m + 1) + j] >= table[i * (m + 1) + (j + 1)] {
            out.push(DiffLine {
                kind: DiffKind::Removed,
                text: old_lines[i].to_string(),
            });
            i += 1;
        } else {
            out.push(DiffLine {
                kind: DiffKind::Added,
                text: new_lines[j].to_string(),
            });
            j += 1;
        }
    }
    for line in &old_lines[i..] {
        out.push(DiffLine {
            kind: DiffKind::Removed,
            text: (*line).to_string(),
        });
    }
    for line in &new_lines[j..] {
        out.push(DiffLine {
            kind: DiffKind::Added,
            text: (*line).to_string(),
        });
    }
    out
}

/// Align a line diff into rows for a side-by-side view: one row per line of
/// each version, with a missing side as None. Change runs pair positionally
/// so old and new sit across from each other.
pub fn pair_side_by_side(lines: &[DiffLine]) -> Vec<(Option<String>, Option<String>)> {
    let mut rows: Vec<(Option<String>, Option<String>)> = Vec::new();
    let mut removed: Vec<String> = Vec::new();
    let mut added: Vec<String> = Vec::new();
    for line in lines {
        match line.kind {
            DiffKind::Equal => {
                flush_pairs(&mut removed, &mut added, &mut rows);
                rows.push((Some(line.text.clone()), Some(line.text.clone())));
            }
            DiffKind::Removed => removed.push(line.text.clone()),
            DiffKind::Added => added.push(line.text.clone()),
        }
    }
    flush_pairs(&mut removed, &mut added, &mut rows);
    rows
}

fn flush_pairs(
    removed: &mut Vec<String>,
    added: &mut Vec<String>,
    rows: &mut Vec<(Option<String>, Option<String>)>,
) {
    let count = removed.len().max(added.len());
    for i in 0..count {
        rows.push((removed.get(i).cloned(), added.get(i).cloned()));
    }
    removed.clear();
    added.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unchanged_documents_are_all_equal() {
        let text = "a\nb\nc\n";
        let diff = diff_lines(text, text);
        assert!(diff.iter().all(|l| l.kind == DiffKind::Equal));
        assert_eq!(diff.len(), 3);
    }

    #[test]
    fn an_insertion_shows_as_one_added_line_in_place() {
        let diff = diff_lines("a\nc\n", "a\nb\nc\n");
        let kinds: Vec<DiffKind> = diff.iter().map(|l| l.kind).collect();
        assert_eq!(
            kinds,
            vec![DiffKind::Equal, DiffKind::Added, DiffKind::Equal]
        );
        assert_eq!(diff[1].text, "b");
    }

    #[test]
    fn a_deletion_and_a_change_read_correctly() {
        let diff = diff_lines("one\ntwo\nthree\n", "one\nthree\nfour\n");
        let kinds: Vec<DiffKind> = diff.iter().map(|l| l.kind).collect();
        assert_eq!(
            kinds,
            vec![
                DiffKind::Equal,
                DiffKind::Removed,
                DiffKind::Equal,
                DiffKind::Added
            ]
        );
    }

    #[test]
    fn side_by_side_pairs_changed_lines_across_the_sides() {
        let diff = diff_lines("a\nb\nc\n", "a\nx\nc\n");
        let rows = pair_side_by_side(&diff);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1], (Some("b".to_string()), Some("x".to_string())));
    }

    #[test]
    fn side_by_side_leaves_the_missing_side_empty() {
        let diff = diff_lines("a\nc\n", "a\nb\nc\n");
        let rows = pair_side_by_side(&diff);
        assert_eq!(rows[1], (None, Some("b".to_string())));
    }

    #[test]
    fn past_the_cap_the_block_fallback_keeps_every_line() {
        let old: String = (0..LCS_CAP + 10).map(|i| format!("old {i}\n")).collect();
        let new: String = (0..LCS_CAP + 10).map(|i| format!("new {i}\n")).collect();
        let diff = diff_lines(&old, &new);
        assert_eq!(diff.len(), 2 * (LCS_CAP + 10));
        assert!(diff.iter().all(|l| l.kind != DiffKind::Equal));
    }
}
