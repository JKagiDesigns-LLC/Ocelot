//! Fuzzy matching utilities for Ocelot.
//!
//! Used by the quick-open file finder and command palette.

/// Score a query against a candidate string and return the match ranges.
/// Higher scores mean better matches. Ranges are byte indices into `candidate`.
pub fn score(query: &str, candidate: &str) -> Option<(i64, Vec<core::ops::Range<usize>>)> {
    if query.is_empty() {
        return Some((0, vec![]));
    }

    let candidate_lower = candidate.to_lowercase();
    let query_lower = query.to_lowercase();
    let q_chars: Vec<char> = query_lower.chars().collect();
    let c_chars: Vec<char> = candidate_lower.chars().collect();

    let mut best_score = i64::MIN;
    let mut best_ranges: Vec<core::ops::Range<usize>> = Vec::new();

    #[allow(clippy::too_many_arguments)]
    fn recurse(
        q: &[char],
        c: &[char],
        q_idx: usize,
        c_idx: usize,
        ranges: &mut Vec<core::ops::Range<usize>>,
        score: i64,
        best_score: &mut i64,
        best_ranges: &mut Vec<core::ops::Range<usize>>,
    ) {
        if q_idx == q.len() {
            if score > *best_score {
                *best_score = score;
                best_ranges.clone_from(ranges);
            }
            return;
        }
        if c_idx == c.len() {
            return;
        }

        // Option 1: skip candidate char.
        recurse(
            q,
            c,
            q_idx,
            c_idx + 1,
            ranges,
            score - 1,
            best_score,
            best_ranges,
        );

        // Option 2: match if chars are equal.
        if q[q_idx] == c[c_idx] {
            let start = c_idx;
            let end = c_idx + 1;
            let contiguous_bonus = if let Some(last) = ranges.last_mut() {
                if last.end == start {
                    last.end = end;
                    5
                } else {
                    ranges.push(start..end);
                    0
                }
            } else {
                ranges.push(start..end);
                0
            };
            let boundary_bonus = if c_idx == 0 || is_separator(c[c_idx - 1]) {
                10
            } else {
                0
            };
            let case_bonus = if c[c_idx] == q[q_idx] { 3 } else { 0 };
            let new_score = score + 10 + contiguous_bonus + boundary_bonus + case_bonus;
            recurse(
                q,
                c,
                q_idx + 1,
                c_idx + 1,
                ranges,
                new_score,
                best_score,
                best_ranges,
            );
            if let Some(last) = ranges.last_mut() {
                if last.start == start && last.end == end {
                    ranges.pop();
                } else {
                    last.end = start;
                }
            }
        }
    }

    fn is_separator(ch: char) -> bool {
        matches!(ch, '/' | '\\' | '_' | '-' | '.' | ' ')
    }

    let mut ranges = Vec::new();
    recurse(
        &q_chars,
        &c_chars,
        0,
        0,
        &mut ranges,
        0,
        &mut best_score,
        &mut best_ranges,
    );

    if best_score == i64::MIN {
        return None;
    }

    let mut byte_ranges = Vec::with_capacity(best_ranges.len());
    for r in best_ranges {
        let start_byte = candidate
            .char_indices()
            .nth(r.start)
            .map(|(b, _)| b)
            .unwrap_or(0);
        let end_byte = candidate
            .char_indices()
            .nth(r.end)
            .map(|(b, _)| b)
            .unwrap_or(candidate.len());
        byte_ranges.push(start_byte..end_byte);
    }

    if candidate_lower.contains(&query_lower) {
        best_score += 50;
    }

    Some((best_score, byte_ranges))
}

/// Rank candidates by fuzzy score and return the top `n` matches.
pub fn rank(query: &str, candidates: &[&str], n: usize) -> Vec<(String, i64)> {
    let mut scored: Vec<(String, i64)> = candidates
        .iter()
        .filter_map(|c| score(query, c).map(|(s, _)| (c.to_string(), s)))
        .collect();
    scored.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    scored.into_iter().take(n).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_match_scores_highest() {
        let cands = ["src/main.rs", "src/lib.rs", "README.md"];
        let ranked = rank("main", &cands, 3);
        assert_eq!(ranked[0].0, "src/main.rs");
    }

    #[test]
    fn empty_query_returns_all() {
        let cands = ["a", "b"];
        let ranked = rank("", &cands, 10);
        assert_eq!(ranked.len(), 2);
    }

    #[test]
    fn no_match_returns_empty() {
        let cands = ["abc", "def"];
        let ranked = rank("xyz", &cands, 10);
        assert!(ranked.is_empty());
    }
}
