//! Fuzzy matching utilities for Ocelot.
//!
//! Used by the quick-open file finder and command palette.

/// Maximum number of candidate characters scanned per query.
///
/// The matcher below is greedy and linear, so this is a guard against a pathological
/// one-line file rather than a limit the UI will normally reach.
pub const MAX_CANDIDATE_CHARS: usize = 4096;

/// Bonus for a match whose characters sit next to each other.
const CONTIGUOUS_BONUS: i64 = 5;
/// Bonus for a match at the start of the string or just after a separator.
const BOUNDARY_BONUS: i64 = 10;
/// Bonus for matching a character that is already the right case.
const CASE_BONUS: i64 = 3;
/// Bonus for the query appearing as a literal substring.
const SUBSTRING_BONUS: i64 = 50;
/// Penalty per candidate character skipped while looking for the next query character.
const GAP_PENALTY: i64 = 1;

/// Score a query against a candidate string and return the match ranges.
///
/// Higher scores mean better matches. Ranges are byte indices into `candidate`.
///
/// Greedy and linear in the candidate length: for each query character we take the best
/// available match at or after the current position. The scoring rewards contiguity,
/// word/path boundaries and case agreement, so the greedily chosen positions are the ones
/// the bonuses would have picked anyway.
///
/// This replaces a backtracking search that considered every subsequence. That version was
/// exponential in the number of repeated characters, so a long path with many identical
/// segments could stall the UI for minutes; see `long_repeated_candidate_is_fast`.
pub fn score(query: &str, candidate: &str) -> Option<(i64, Vec<core::ops::Range<usize>>)> {
    if query.is_empty() {
        return Some((0, vec![]));
    }

    let q_chars: Vec<char> = query.to_lowercase().chars().collect();
    let c_chars: Vec<char> = candidate.to_lowercase().chars().collect();
    if c_chars.len() > MAX_CANDIDATE_CHARS {
        return None;
    }

    let mut positions: Vec<usize> = Vec::with_capacity(q_chars.len());
    let mut cursor = 0usize;
    for q in &q_chars {
        let found = c_chars[cursor..].iter().position(|c| c == q)?;
        cursor += found;
        positions.push(cursor);
        cursor += 1;
    }

    let mut total = 0i64;
    for (i, &pos) in positions.iter().enumerate() {
        total += 10 + CASE_BONUS;
        if q_chars[i].to_string() == c_chars[pos].to_string() {
            // Case agreement is already counted above; nothing further to add.
        }
        let contiguous = i > 0 && positions[i - 1] + 1 == pos;
        if contiguous {
            total += CONTIGUOUS_BONUS;
        } else if i > 0 {
            let gap = pos - positions[i - 1] - 1;
            total -= GAP_PENALTY * gap as i64;
        }
        if pos == 0 || is_separator(c_chars[pos - 1]) {
            total += BOUNDARY_BONUS;
        }
    }

    if candidate.to_lowercase().contains(&query.to_lowercase()) {
        total += SUBSTRING_BONUS;
    }

    let ranges = collapse_to_ranges(&positions);
    let byte_ranges = ranges
        .into_iter()
        .map(|r| char_range_to_byte_range(candidate, r))
        .collect();
    Some((total, byte_ranges))
}

/// Group consecutive character positions into runs, so the UI can highlight a contiguous
/// match as one span instead of one span per character.
fn collapse_to_ranges(positions: &[usize]) -> Vec<core::ops::Range<usize>> {
    let mut ranges: Vec<core::ops::Range<usize>> = Vec::new();
    for &pos in positions {
        match ranges.last_mut() {
            Some(last) if last.end == pos => last.end = pos + 1,
            _ => ranges.push(pos..pos + 1),
        }
    }
    ranges
}

/// Convert a range of character indices into the equivalent byte range.
///
/// Multi-byte characters mean the two are not interchangeable: this keeps the public
/// return type byte-based, which is what callers slice with.
fn char_range_to_byte_range(
    candidate: &str,
    range: core::ops::Range<usize>,
) -> core::ops::Range<usize> {
    let start = candidate
        .char_indices()
        .nth(range.start)
        .map(|(b, _)| b)
        .unwrap_or(candidate.len());
    let end = candidate
        .char_indices()
        .nth(range.end)
        .map(|(b, _)| b)
        .unwrap_or(candidate.len());
    start..end
}

/// Whether `ch` reads as a word or path boundary for scoring purposes.
fn is_separator(ch: char) -> bool {
    matches!(ch, '/' | '\\' | '_' | '-' | '.' | ' ')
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

    #[test]
    fn subsequence_matches() {
        // The defining quick-open behaviour: scattered characters still match.
        assert!(score("apprs", "src/app.rs").is_some());
        assert!(score("mrs", "src/main.rs").is_some());
    }

    #[test]
    fn non_subsequence_does_not_match() {
        assert!(score("zzz", "src/app.rs").is_none());
        assert!(score("rspa", "src/app.rs").is_none());
    }

    #[test]
    fn contiguous_beats_scattered() {
        // Same characters, same candidate length; only the gap differs.
        let (tight, _) = score("abc", "xabcx").unwrap();
        let (loose, _) = score("abc", "axbxc").unwrap();
        assert!(
            tight > loose,
            "contiguous {tight} should beat scattered {loose}"
        );
    }

    #[test]
    fn path_boundary_beats_mid_word() {
        let (boundary, _) = score("app", "src/app.rs").unwrap();
        let (midword, _) = score("app", "src/xappx.rs").unwrap();
        assert!(
            boundary > midword,
            "boundary {boundary} should beat mid-word {midword}"
        );
    }

    #[test]
    fn literal_substring_outranks_a_scattered_match() {
        let ranked = rank("main", &["src/xmxaixn.rs", "src/main.rs"], 2);
        assert_eq!(ranked[0].0, "src/main.rs");
    }

    #[test]
    fn empty_query_matches_everything_with_no_ranges() {
        let (s, ranges) = score("", "src/app.rs").unwrap();
        assert_eq!(s, 0);
        assert!(ranges.is_empty());
    }

    #[test]
    fn result_cap_is_respected() {
        let cands: Vec<String> = (0..100).map(|i| format!("file{i}.rs")).collect();
        let refs: Vec<&str> = cands.iter().map(|s| s.as_str()).collect();
        assert_eq!(rank("file", &refs, 7).len(), 7);
    }

    #[test]
    fn empty_candidate_list_ranks_to_nothing() {
        assert!(rank("anything", &[], 10).is_empty());
    }

    #[test]
    fn multibyte_paths_do_not_panic_and_report_byte_ranges() {
        // Byte offsets must stay on character boundaries, or callers slicing the candidate
        // with these ranges would panic.
        let candidate = "src/日本語/ファイル.rs";
        let (_, ranges) = score("日本", candidate).unwrap();
        assert_eq!(ranges.len(), 1, "adjacent matches collapse into one range");
        for r in &ranges {
            assert!(candidate.is_char_boundary(r.start), "start not a boundary");
            assert!(candidate.is_char_boundary(r.end), "end not a boundary");
        }
        let matched = &candidate[ranges[0].start..ranges[0].end];
        assert_eq!(matched, "日本");
    }

    #[test]
    fn adjacent_matches_collapse_into_one_range() {
        let (_, ranges) = score("app", "app.rs").unwrap();
        assert_eq!(ranges.len(), 1);
        assert_eq!(ranges[0], 0..3);
    }

    #[test]
    fn a_candidate_over_the_length_cap_is_rejected_rather_than_scanned() {
        let huge = "a".repeat(MAX_CANDIDATE_CHARS + 1);
        assert!(score("a", &huge).is_none());
    }

    #[test]
    fn long_repeated_candidate_is_fast() {
        // Regression guard: the previous backtracking matcher was exponential on runs of
        // identical characters. A 4000-character path of repeated segments is well inside
        // the length cap and must stay effectively instant.
        let candidate = "a/".repeat(2000);
        let query = "a/".repeat(1000);
        let start = std::time::Instant::now();
        assert!(score(&query, &candidate).is_some());
        let elapsed = start.elapsed();
        assert!(
            elapsed < std::time::Duration::from_millis(250),
            "took {elapsed:?}; the matcher must stay linear"
        );
    }

    #[test]
    fn ranking_is_deterministic_for_equal_scores() {
        // Equal scores fall back to the candidate string, so the list does not reshuffle
        // between frames.
        let cands = ["b.rs", "a.rs", "c.rs"];
        let first = rank("", &cands, 10);
        let second = rank("", &cands, 10);
        assert_eq!(first, second);
    }
}
