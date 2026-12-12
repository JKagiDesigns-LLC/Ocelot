//! Fold state for a document.
//!
//! Kept separate from [`crate::syntax`], which computes *what can* be folded: this tracks
//! *what is* folded, and answers the questions the renderer actually asks -- which lines to
//! draw, and what replaces a collapsed run.
//!
//! Deliberately not a display-buffer implementation. A collapsed region is presented as a
//! placeholder row, and editing continues to operate on the real document text, so folding
//! can never desynchronise the buffer from what the user edits.

use std::collections::BTreeSet;

use crate::syntax::FoldRegion;

/// What a collapsed region is replaced by in the document view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoldSummary {
    /// The line the region starts on; this line stays visible.
    pub start_line: usize,
    /// The last line hidden by this fold.
    pub end_line: usize,
    /// How many lines are hidden.
    pub hidden_lines: usize,
    /// The text shown in place of the hidden lines.
    pub placeholder: String,
}

/// The set of currently collapsed regions for one document.
#[derive(Clone, Debug, Default)]
pub struct FoldState {
    /// Collapsed regions keyed by start line.
    ///
    /// A `BTreeSet` because the renderer walks it in line order and needs no duplicates; one
    /// start line can only carry one toggle.
    collapsed: BTreeSet<usize>,
}

/// How many hidden lines a summary reports before the count is elided.
///
/// Only affects the placeholder text, never the model.
const PLACEHOLDER_TRUNCATE_CHARS: usize = 40;

impl FoldState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether a region starting on `start_line` is collapsed.
    pub fn is_collapsed(&self, start_line: usize) -> bool {
        self.collapsed.contains(&start_line)
    }

    /// Collapse the region starting on `start_line`. Returns whether the state changed.
    pub fn collapse(&mut self, start_line: usize) -> bool {
        self.collapsed.insert(start_line)
    }

    /// Expand the region starting on `start_line`. Returns whether the state changed.
    pub fn expand(&mut self, start_line: usize) -> bool {
        self.collapsed.remove(&start_line)
    }

    /// Toggle the region starting on `start_line`. Returns the new collapsed state.
    pub fn toggle(&mut self, start_line: usize) -> bool {
        if self.collapse(start_line) {
            true
        } else {
            self.expand(start_line);
            false
        }
    }

    /// Collapse every region in `regions`.
    pub fn collapse_all(&mut self, regions: &[FoldRegion]) {
        for region in regions {
            self.collapsed.insert(region.start_line);
        }
    }

    /// Expand everything.
    pub fn expand_all(&mut self) {
        self.collapsed.clear();
    }

    /// Number of collapsed regions.
    pub fn collapsed_count(&self) -> usize {
        self.collapsed.len()
    }

    /// Drop fold state that no longer matches any region.
    ///
    /// Called after an edit, when a region may have been deleted, moved, or grown to cover
    /// the whole document. Without this, a stale start line would hide lines the user can no
    /// longer reach.
    pub fn retain_regions(&mut self, regions: &[FoldRegion]) {
        let valid: BTreeSet<usize> = regions.iter().map(|r| r.start_line).collect();
        self.collapsed.retain(|start| valid.contains(start));
    }

    /// Build the summary rows for `regions`, assuming the folds currently held.
    ///
    /// Returns one entry per collapsed region that is still present, ordered by start line.
    /// Regions whose fold has become invalid (for example after an edit) are skipped rather
    /// than reported, so the renderer never hides a line that no longer exists.
    pub fn summaries(&self, regions: &[FoldRegion], lines: &[&str]) -> Vec<FoldSummary> {
        let mut out = Vec::new();
        for region in regions {
            if !self.collapsed.contains(&region.start_line) {
                continue;
            }
            let Some(summary) = region_summary(region, lines) else {
                continue;
            };
            out.push(summary);
        }
        out
    }

    /// Whether `line` is hidden by any active fold.
    ///
    /// A fold hides everything strictly after its start line through its end line, so the
    /// start line itself stays visible.
    pub fn is_line_hidden(&self, line: usize, regions: &[FoldRegion]) -> bool {
        regions.iter().any(|r| {
            self.collapsed.contains(&r.start_line) && line > r.start_line && line <= r.end_line
        })
    }

    /// The visible lines of a document, with collapsed runs replaced.
    ///
    /// Each returned entry is either a real line index or a summary standing in for a hidden
    /// run. This is what the gutter walks, so it stays a pure function of the state and the
    /// document.
    pub fn visible_lines(
        &self,
        line_count: usize,
        regions: &[FoldRegion],
        lines: &[&str],
    ) -> Vec<VisibleLine> {
        let summaries = self.summaries(regions, lines);
        let mut by_start = std::collections::BTreeMap::new();
        for summary in summaries {
            by_start.insert(summary.start_line, summary);
        }

        let mut out = Vec::with_capacity(line_count);
        let mut line = 0usize;
        while line < line_count {
            if let Some(summary) = by_start.get(&line) {
                let end = summary.end_line.min(line_count.saturating_sub(1));
                out.push(VisibleLine::Summary(summary.clone()));
                // Everything after the start line through the end line is hidden.
                line = end + 1;
                continue;
            }
            out.push(VisibleLine::Line(line));
            line += 1;
        }
        out
    }
}

/// One row of the folded document view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VisibleLine {
    /// An ordinary document line, by index.
    Line(usize),
    /// A collapsed run standing in for the hidden lines.
    Summary(FoldSummary),
}

/// Build the summary for one region, or `None` if the region is out of range.
fn region_summary(region: &FoldRegion, lines: &[&str]) -> Option<FoldSummary> {
    // A region hides everything strictly after its start line through its end line, so it
    // hides nothing unless it spans at least two lines. A region running past the document
    // is clamped by `visible_lines`, not rejected here: the opening line is still real.
    let hidden_lines = region.end_line.saturating_sub(region.start_line);
    if hidden_lines == 0 {
        return None;
    }
    let opening = lines
        .get(region.start_line)
        .copied()
        .unwrap_or_default()
        .trim_end();
    let placeholder = build_placeholder(opening, hidden_lines);
    Some(FoldSummary {
        start_line: region.start_line,
        end_line: region.end_line,
        hidden_lines,
        placeholder,
    })
}

/// Text shown in place of a collapsed run, e.g. `fn outer() { … 5 lines … }`.
fn build_placeholder(opening: &str, hidden_lines: usize) -> String {
    let head: String = opening.chars().take(PLACEHOLDER_TRUNCATE_CHARS).collect();
    let ellipsis = if opening.chars().count() > PLACEHOLDER_TRUNCATE_CHARS {
        "..."
    } else {
        ""
    };
    if head.trim().is_empty() {
        format!("... {hidden_lines} lines ...")
    } else {
        format!("{head}{ellipsis} ... {hidden_lines} lines ...")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(start: usize, end: usize) -> FoldRegion {
        FoldRegion {
            start_line: start,
            end_line: end,
            kind: "block",
        }
    }

    fn lines(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("line {i}")).collect()
    }

    fn refs(owned: &[String]) -> Vec<&str> {
        owned.iter().map(|s| s.as_str()).collect()
    }

    #[test]
    fn a_fresh_state_has_nothing_collapsed() {
        let state = FoldState::new();
        assert_eq!(state.collapsed_count(), 0);
        assert!(!state.is_collapsed(0));
    }

    #[test]
    fn toggle_returns_the_new_state_and_is_reversible() {
        let mut state = FoldState::new();
        assert!(state.toggle(3), "first toggle collapses");
        assert!(state.is_collapsed(3));
        assert!(!state.toggle(3), "second toggle expands");
        assert!(!state.is_collapsed(3));
    }

    #[test]
    fn the_start_line_stays_visible_and_the_rest_is_hidden() {
        let regions = [region(2, 5)];
        let mut state = FoldState::new();
        state.collapse(2);
        assert!(!state.is_line_hidden(2, &regions), "the opening line stays");
        for line in 3..=5 {
            assert!(
                state.is_line_hidden(line, &regions),
                "line {line} should hide"
            );
        }
        assert!(!state.is_line_hidden(6, &regions), "the line after stays");
        assert!(!state.is_line_hidden(1, &regions), "the line before stays");
    }

    #[test]
    fn visible_lines_replaces_a_collapsed_run_with_one_summary() {
        let owned = lines(10);
        let refs = refs(&owned);
        let regions = [region(2, 5)];
        let mut state = FoldState::new();
        state.collapse(2);

        let visible = state.visible_lines(10, &regions, &refs);
        // 0, 1, summary(2..5), 6, 7, 8, 9 == 7 rows for 10 lines.
        assert_eq!(visible.len(), 7);
        match &visible[2] {
            VisibleLine::Summary(s) => {
                assert_eq!(s.start_line, 2);
                assert_eq!(s.end_line, 5);
                assert_eq!(s.hidden_lines, 3);
            }
            other => panic!("expected a summary at index 2, got {other:?}"),
        }
        assert_eq!(visible[3], VisibleLine::Line(6));
    }

    #[test]
    fn nothing_is_elided_when_nothing_is_collapsed() {
        let owned = lines(4);
        let refs = refs(&owned);
        let visible = FoldState::new().visible_lines(4, &[region(0, 3)], &refs);
        assert_eq!(visible, (0..4).map(VisibleLine::Line).collect::<Vec<_>>());
    }

    #[test]
    fn nested_regions_elide_the_inner_one_with_the_outer() {
        // Folding the outer region must not leave the inner one's lines visible.
        let owned = lines(8);
        let refs = refs(&owned);
        let regions = [region(1, 6), region(3, 4)];
        let mut state = FoldState::new();
        state.collapse(1);
        let visible = state.visible_lines(8, &regions, &refs);
        let line_indices: Vec<usize> = visible
            .iter()
            .filter_map(|v| match v {
                VisibleLine::Line(i) => Some(*i),
                VisibleLine::Summary(_) => None,
            })
            .collect();
        assert_eq!(line_indices, vec![0, 7]);
    }

    #[test]
    fn two_collapsed_runs_each_get_their_own_summary() {
        let owned = lines(12);
        let refs = refs(&owned);
        let regions = [region(1, 3), region(6, 9)];
        let mut state = FoldState::new();
        state.collapse(1);
        state.collapse(6);
        let visible = state.visible_lines(12, &regions, &refs);
        let summaries = visible
            .iter()
            .filter(|v| matches!(v, VisibleLine::Summary(_)))
            .count();
        assert_eq!(summaries, 2);
        // 12 lines - 2 hidden at 2..3 - 3 hidden at 7..9 = 7 rows.
        assert_eq!(visible.len(), 7);
    }

    #[test]
    fn a_stale_fold_is_dropped_when_its_region_disappears() {
        // After an edit removes the construct, keeping the fold would hide lines that the
        // user can no longer expand from the gutter.
        let mut state = FoldState::new();
        state.collapse(2);
        state.collapse(7);
        state.retain_regions(&[region(2, 5)]);
        assert!(state.is_collapsed(2));
        assert!(
            !state.is_collapsed(7),
            "the vanished region must be dropped"
        );
    }

    #[test]
    fn retain_regions_also_drops_everything_when_the_document_changes_shape() {
        let mut state = FoldState::new();
        state.collapse(0);
        state.collapse(1);
        state.retain_regions(&[]);
        assert_eq!(state.collapsed_count(), 0);
    }

    #[test]
    fn summaries_skip_regions_that_hide_nothing() {
        // A zero-height region would produce a placeholder that hides no lines, which is
        // both pointless and confusing in the gutter.
        let owned = lines(5);
        let refs = refs(&owned);
        let mut state = FoldState::new();
        state.collapse(2);
        let summaries = state.summaries(&[region(2, 2)], &refs);
        assert!(summaries.is_empty());
    }

    #[test]
    fn summaries_do_not_run_past_the_end_of_the_document() {
        let owned = lines(3);
        let refs = refs(&owned);
        let mut state = FoldState::new();
        state.collapse(1);
        let summaries = state.summaries(&[region(1, 99)], &refs);
        assert_eq!(summaries.len(), 1);
        // The placeholder still reports the region's own span, but visible_lines clamps to
        // the document so nothing is dropped off the end.
        let visible = state.visible_lines(3, &[region(1, 99)], &refs);
        assert_eq!(visible.len(), 2);
    }

    #[test]
    fn collapse_all_and_expand_all_round_trip() {
        let regions = [region(1, 3), region(5, 8)];
        let mut state = FoldState::new();
        state.collapse_all(&regions);
        assert_eq!(state.collapsed_count(), 2);
        state.expand_all();
        assert_eq!(state.collapsed_count(), 0);
    }

    #[test]
    fn a_placeholder_mentions_the_hidden_line_count() {
        let owned = vec!["fn outer() {".to_string()];
        let refs = refs(&owned);
        let mut state = FoldState::new();
        state.collapse(0);
        let summaries = state.summaries(&[region(0, 6)], &refs);
        assert_eq!(summaries.len(), 1);
        assert!(summaries[0].placeholder.contains("6 lines"));
        assert!(summaries[0].placeholder.contains("fn outer()"));
    }

    #[test]
    fn a_blank_opening_line_still_yields_a_readable_placeholder() {
        let owned = vec!["   ".to_string()];
        let refs = refs(&owned);
        let mut state = FoldState::new();
        state.collapse(0);
        let summaries = state.summaries(&[region(0, 4)], &refs);
        assert_eq!(summaries[0].placeholder, "... 4 lines ...");
    }

    #[test]
    fn a_very_long_opening_line_is_truncated_in_the_placeholder() {
        let owned = vec!["x".repeat(500)];
        let refs = refs(&owned);
        let mut state = FoldState::new();
        state.collapse(0);
        let summaries = state.summaries(&[region(0, 3)], &refs);
        assert!(summaries[0].placeholder.chars().count() < 100);
        assert!(summaries[0].placeholder.contains("..."));
    }

    #[test]
    fn visible_lines_of_an_empty_document_is_empty() {
        let visible = FoldState::new().visible_lines(0, &[], &[]);
        assert!(visible.is_empty());
    }

    #[test]
    fn a_fold_covering_the_whole_document_keeps_the_first_line() {
        let owned = lines(5);
        let refs = refs(&owned);
        let mut state = FoldState::new();
        state.collapse(0);
        let visible = state.visible_lines(5, &[region(0, 4)], &refs);
        assert_eq!(
            visible.len(),
            1,
            "only the opening line and its summary remain"
        );
        assert!(matches!(visible[0], VisibleLine::Summary(_)));
    }
}
