//! Workspace-wide text search backed by the `ripgrep` binary.
//!
//! The parsing and result-shaping here is pure so it can be unit-tested against recorded
//! `rg --json` output; only [`run_ripgrep_search`] touches the filesystem or spawns a
//! process.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

/// Hard ceiling on the number of matches kept in memory across a whole search.
///
/// `rg --max-count` is per file, not per search, so it cannot bound a workspace-wide result
/// set on its own. This is the bound that actually matters.
pub const DEFAULT_MAX_RESULTS: usize = 1000;

/// Ceiling on how many bytes of `rg` output are read before the search is abandoned.
///
/// A pathological pattern can match a very large amount of text; without this the reader
/// would buffer it all.
pub const MAX_OUTPUT_BYTES: usize = 8 * 1024 * 1024;

/// Longest query accepted. Guards against a paste of a whole file into the search box.
pub const MAX_QUERY_LEN: usize = 512;

/// How the search should be run.
#[derive(Debug, Clone, Copy)]
pub struct SearchOptions {
    pub case_sensitive: bool,
    /// Treat the query as a regex. When false the query is matched literally.
    pub regex: bool,
    pub max_results: usize,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            case_sensitive: false,
            regex: false,
            max_results: DEFAULT_MAX_RESULTS,
        }
    }
}

/// One match inside one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    pub file_path: String,
    pub line_number: usize,
    /// The matched line, without its trailing newline.
    pub line_content: String,
    /// Byte offset of the match within `line_content`.
    pub column_start: usize,
    /// Byte offset one past the end of the match within `line_content`.
    pub column_end: usize,
}

/// Why a search could not be run.
///
/// `NoMatches` is deliberately not an error: it is the normal outcome for a query that
/// happens not to appear, and `rg` signals it with exit code 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchError {
    /// The `rg` binary is not installed or not on `PATH`.
    RipgrepMissing,
    /// `rg` ran but rejected the pattern, e.g. an unbalanced regex.
    InvalidPattern(String),
    /// `rg` failed for any other reason.
    Failed(String),
    /// The query was empty, or longer than [`MAX_QUERY_LEN`].
    InvalidQuery(String),
}

impl std::fmt::Display for SearchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RipgrepMissing => {
                write!(f, "ripgrep (rg) was not found on PATH")
            }
            Self::InvalidPattern(msg) => write!(f, "invalid search pattern: {msg}"),
            Self::Failed(msg) => write!(f, "search failed: {msg}"),
            Self::InvalidQuery(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for SearchError {}

/// The raw `rg --json` shapes we care about.
///
/// `rg` emits four message types (`begin`, `match`, `end`, `summary`); only `match` carries
/// a hit, and every other variant must deserialize successfully so it can be skipped rather
/// than aborting the parse.
#[derive(serde::Deserialize)]
struct BeginData {
    #[allow(dead_code)]
    path: PathText,
}

#[derive(serde::Deserialize)]
struct PathText {
    text: String,
}

#[derive(serde::Deserialize)]
struct MatchData {
    path: PathText,
    lines: LineText,
    line_number: Option<usize>,
    submatches: Vec<Submatch>,
}

#[derive(serde::Deserialize)]
struct LineText {
    text: String,
}

#[derive(serde::Deserialize)]
struct Submatch {
    start: usize,
    end: usize,
}

#[derive(serde::Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "lowercase")]
#[allow(dead_code)] // `End`/`Summary` payloads are parsed so the line is accepted, then ignored.
enum RgJsonLine {
    Begin(BeginData),
    Match(MatchData),
    /// Payloads are deserialized so the line parses, then ignored: only `match` carries a
    /// hit, but a variant that fails to parse would abort the whole line.
    End(serde_json::Value),
    Summary(serde_json::Value),
}

/// Parse one `rg --json` line into zero or more results.
///
/// Returns a `Vec` because a single line can contain several matches (one entry per
/// submatch), and an empty `Vec` for the `begin`/`end`/`summary`/malformed cases. A
/// malformed line is skipped rather than propagated: a truncated final line is normal when
/// the reader stops early, and one bad line should not discard the whole search.
pub fn parse_rg_json_line(line: &str) -> Vec<SearchResult> {
    let Ok(parsed) = serde_json::from_str::<RgJsonLine>(line) else {
        return Vec::new();
    };
    let RgJsonLine::Match(data) = parsed else {
        return Vec::new();
    };

    // `lines.text` includes the trailing newline; trim it so the reported columns are
    // offsets into the string we actually hand to the UI.
    let content = data.lines.text.trim_end_matches(['\n', '\r']).to_string();
    let line_number = data.line_number.unwrap_or(0);

    data.submatches
        .into_iter()
        .map(|sub| {
            // `rg` reports submatch offsets relative to the untrimmed line, which is the
            // same prefix, so they stay valid after trimming the trailing newline only.
            let start = sub.start.min(content.len());
            let end = sub.end.min(content.len()).max(start);
            SearchResult {
                file_path: data.path.text.clone(),
                line_number,
                line_content: content.clone(),
                column_start: start,
                column_end: end,
            }
        })
        .collect()
}

/// Validate a query before it is handed to `rg`.
fn validate_query(query: &str) -> Result<(), SearchError> {
    if query.is_empty() {
        return Err(SearchError::InvalidQuery(
            "search query is empty".to_string(),
        ));
    }
    if query.chars().count() > MAX_QUERY_LEN {
        return Err(SearchError::InvalidQuery(format!(
            "search query is longer than {MAX_QUERY_LEN} characters"
        )));
    }
    Ok(())
}

/// Build the `rg` invocation for a query.
///
/// Kept separate from running it so the argument list can be asserted in tests. The query
/// is always passed as a single argv element and never through a shell, so a query
/// containing spaces, quotes, `;` or `$(...)` cannot be interpreted as shell syntax.
fn build_command(query: &str, root: &Path, options: &SearchOptions) -> Command {
    let mut cmd = Command::new("rg");
    cmd.arg("--json")
        .arg("--with-filename")
        .arg("--no-heading")
        .arg("--color=never")
        // Skip anything rg detects as binary, and never follow symlinks: a link cycle must
        // not turn a search into an unbounded walk.
        .arg("--no-messages")
        .arg("--binary")
        .arg("--no-follow")
        .arg("--max-filesize")
        .arg("4M");

    if !options.case_sensitive {
        cmd.arg("-i");
    }
    if options.regex {
        cmd.arg("--regexp").arg(query);
    } else {
        cmd.arg("--fixed-strings").arg(query);
    }

    cmd.current_dir(root);
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    cmd
}

/// Run a workspace search.
///
/// The child's stdout is streamed and capped rather than buffered whole, so a query that
/// matches a very large amount of text cannot exhaust memory. Results are truncated at
/// `options.max_results`.
pub fn run_ripgrep_search(
    query: &str,
    root: &Path,
    options: &SearchOptions,
) -> Result<Vec<SearchResult>, SearchError> {
    validate_query(query)?;

    let mut child = build_command(query, root, options)
        .spawn()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => SearchError::RipgrepMissing,
            _ => SearchError::Failed(e.to_string()),
        })?;

    let Some(stdout) = child.stdout.take() else {
        return Err(SearchError::Failed(
            "ripgrep produced no stdout handle".to_string(),
        ));
    };

    let cap = options.max_results.max(1);
    let mut results: Vec<SearchResult> = Vec::new();
    let mut bytes_read = 0usize;
    let mut truncated = false;

    {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            let Ok(line) = line else { break };
            bytes_read += line.len();
            if bytes_read > MAX_OUTPUT_BYTES {
                truncated = true;
                break;
            }
            for hit in parse_rg_json_line(&line) {
                results.push(hit);
                if results.len() >= cap {
                    break;
                }
            }
            if results.len() >= cap {
                truncated = true;
                break;
            }
        }
        // Dropped here, which closes the read end of the pipe before we wait below.
    }

    // We stopped reading early, so the child is still writing. Kill it before waiting:
    // otherwise `wait` would block on a process that cannot make progress into a pipe
    // nobody is draining.
    if truncated {
        let _ = child.kill();
    }
    let status = child
        .wait()
        .map_err(|e| SearchError::Failed(e.to_string()))?;

    // We killed the child ourselves when we had enough results or hit the output cap, so its
    // status carries no information. Anything else is judged by exit code: rg exits 1 when
    // there were simply no matches, which is not a failure, and everything above 1 is a real
    // error, most often an invalid regex.
    if truncated {
        results.truncate(cap);
        absolutize(&mut results, root);
        return Ok(results);
    }

    match status.code() {
        Some(0) | Some(1) => {}
        _ => {
            let mut stderr = String::new();
            if let Some(mut err) = child.stderr.take() {
                use std::io::Read;
                let _ = err.read_to_string(&mut stderr);
            }
            let msg = stderr.trim().to_string();
            if msg.contains("regex parse error") || msg.contains("unrecognized escape") {
                return Err(SearchError::InvalidPattern(msg));
            }
            return Err(SearchError::Failed(msg));
        }
    }

    results.truncate(cap);
    absolutize(&mut results, root);
    Ok(results)
}

/// Resolve the paths `rg` reports into absolute paths.
///
/// `rg` is run with `current_dir(root)`, so it reports paths relative to that root (e.g.
/// `./sub/a.txt`). Those are useless to a caller that opens the file, because they would
/// resolve against the editor's own working directory instead. `rg` already emits an
/// absolute path when the search root itself is absolute, so only the relative case is
/// rewritten.
fn absolutize(results: &mut [SearchResult], root: &Path) {
    for hit in results.iter_mut() {
        let reported = Path::new(&hit.file_path);
        if reported.is_absolute() {
            continue;
        }
        let joined = root.join(reported);
        hit.file_path = joined.to_string_lossy().into_owned();
    }
}

/// Group results by file, preserving file order and result order within a file.
///
/// The UI renders one collapsible section per file, so grouping is done once here rather
/// than on every frame.
pub fn group_by_file(results: &[SearchResult]) -> Vec<(String, Vec<&SearchResult>)> {
    let mut grouped: Vec<(String, Vec<&SearchResult>)> = Vec::new();
    for hit in results {
        match grouped.iter_mut().find(|(f, _)| *f == hit.file_path) {
            Some((_, hits)) => hits.push(hit),
            None => grouped.push((hit.file_path.clone(), vec![hit])),
        }
    }
    grouped
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a `match` message the way `rg` emits it.
    ///
    /// Built with `serde_json` rather than string interpolation so escaping is correct. The
    /// hand-rolled version produced invalid JSON for any line containing a newline, which
    /// made the parser look broken when the fixture was at fault.
    fn match_line(path: &str, text: &str, line_no: usize, subs: &[(usize, usize)]) -> String {
        let submatches: Vec<serde_json::Value> = subs
            .iter()
            .map(|(s, e)| {
                serde_json::json!({
                    "match": { "text": "x" },
                    "start": s,
                    "end": e,
                })
            })
            .collect();
        serde_json::json!({
            "type": "match",
            "data": {
                "path": { "text": path },
                "lines": { "text": text },
                "line_number": line_no,
                "submatches": submatches,
            }
        })
        .to_string()
    }

    #[test]
    fn begin_messages_produce_no_results() {
        let line = r#"{"type":"begin","data":{"path":{"text":"a.txt"}}}"#;
        assert!(parse_rg_json_line(line).is_empty());
    }

    #[test]
    fn end_and_summary_messages_produce_no_results() {
        let end =
            r#"{"type":"end","data":{"path":{"text":"a.txt"},"binary_offset":null,"stats":{}}}"#;
        let summary = r#"{"type":"summary","data":{"elapsed_total":{"human":"0.1s"}}}"#;
        assert!(parse_rg_json_line(end).is_empty());
        assert!(parse_rg_json_line(summary).is_empty());
    }

    #[test]
    fn malformed_lines_are_skipped_not_propagated() {
        // A truncated final line is normal when the reader stops early; it must not discard
        // the results already collected.
        for bad in [
            "",
            "{",
            "not json at all",
            r#"{"type":"match"}"#,
            r#"{"type":"match","data":{"path":{"text":"a"}"#,
        ] {
            assert!(parse_rg_json_line(bad).is_empty(), "input: {bad:?}");
        }
    }

    #[test]
    fn one_match_line_with_several_submatches_yields_one_result_each() {
        let line = match_line("a.txt", "foo foo\n", 3, &[(0, 3), (4, 7)]);
        let results = parse_rg_json_line(&line);
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].column_start, 0);
        assert_eq!(results[1].column_start, 4);
        assert!(results.iter().all(|r| r.line_number == 3));
    }

    #[test]
    fn trailing_newline_is_trimmed_from_the_line_content() {
        let line = match_line("a.txt", "hello world\n", 1, &[(0, 5)]);
        let results = parse_rg_json_line(&line);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].line_content, "hello world");
    }

    #[test]
    fn columns_stay_inside_the_reported_line_content() {
        // The offsets have to be sliceable against `line_content`, or the UI would panic
        // when highlighting. rg offsets include the newline, so they must be clamped.
        let line = match_line("a.txt", "abc\\n", 1, &[(0, 99)]);
        let results = parse_rg_json_line(&line);
        let r = &results[0];
        assert!(r.column_end <= r.line_content.len());
        let _ = &r.line_content[r.column_start..r.column_end];
    }

    #[test]
    fn multibyte_line_content_keeps_offsets_sliceable() {
        let line = match_line("a.txt", "héllo wörld\\n", 2, &[(0, 6)]);
        let results = parse_rg_json_line(&line);
        let r = &results[0];
        assert!(r.column_end <= r.line_content.len());
        // Byte offsets from rg are not necessarily char boundaries in this synthetic input,
        // so the guarantee we assert is only the bound, which is what prevents a panic.
        assert!(r.column_start <= r.column_end);
    }

    #[test]
    fn empty_query_is_rejected_before_spawning() {
        let err = run_ripgrep_search("", Path::new("/tmp"), &SearchOptions::default()).unwrap_err();
        assert!(matches!(err, SearchError::InvalidQuery(_)));
    }

    #[test]
    fn overlong_query_is_rejected() {
        let query = "a".repeat(MAX_QUERY_LEN + 1);
        let err =
            run_ripgrep_search(&query, Path::new("/tmp"), &SearchOptions::default()).unwrap_err();
        assert!(matches!(err, SearchError::InvalidQuery(_)));
    }

    #[test]
    fn group_by_file_preserves_order_and_collects_hits() {
        let mk = |path: &str, line: usize| SearchResult {
            file_path: path.to_string(),
            line_number: line,
            line_content: "x".to_string(),
            column_start: 0,
            column_end: 1,
        };
        let results = vec![mk("b.txt", 1), mk("a.txt", 5), mk("b.txt", 9)];
        let grouped = group_by_file(&results);
        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped[0].0, "b.txt");
        assert_eq!(grouped[0].1.len(), 2);
        assert_eq!(grouped[1].0, "a.txt");
    }

    #[test]
    fn root_relative_paths_are_made_absolute() {
        // rg runs with current_dir(root) and reports "./sub/a.txt"; leaving that relative
        // would make the editor open the wrong file (or none) when the user clicks a hit.
        let mut results = vec![SearchResult {
            file_path: "./sub/a.txt".to_string(),
            line_number: 1,
            line_content: "x".to_string(),
            column_start: 0,
            column_end: 1,
        }];
        let root = Path::new("/workspace");
        absolutize(&mut results, root);
        assert!(Path::new(&results[0].file_path).is_absolute());
        // Compare after normalising, so the assertion is about the resolved file and not
        // about whether the join happened to leave a "./" in the string.
        let normalised = Path::new(&results[0].file_path)
            .components()
            .collect::<std::path::PathBuf>();
        assert_eq!(normalised, Path::new("/workspace/sub/a.txt"));
    }

    #[test]
    fn already_absolute_paths_are_left_alone() {
        let mut results = vec![SearchResult {
            file_path: "/already/absolute/a.txt".to_string(),
            line_number: 1,
            line_content: "x".to_string(),
            column_start: 0,
            column_end: 1,
        }];
        absolutize(&mut results, Path::new("/workspace"));
        assert_eq!(results[0].file_path, "/already/absolute/a.txt");
    }

    #[test]
    fn grouping_an_empty_result_set_is_empty() {
        assert!(group_by_file(&[]).is_empty());
    }

    #[test]
    fn the_query_is_passed_as_a_single_argument_and_never_shelled() {
        // A query full of shell metacharacters must arrive as one argv element.
        let hostile = "a; rm -rf / $(whoami) `id` && echo pwned | cat";
        let cmd = build_command(hostile, Path::new("/tmp"), &SearchOptions::default());
        let args: Vec<&std::ffi::OsStr> = cmd.get_args().collect();
        assert!(
            args.iter().any(|a| *a == hostile),
            "the whole query must be one argument"
        );
        assert_eq!(cmd.get_program(), "rg");
        assert!(args.contains(&std::ffi::OsStr::new("--fixed-strings")));
    }

    #[test]
    fn regex_mode_uses_the_regexp_flag_and_literal_mode_does_not() {
        let opts = SearchOptions {
            regex: true,
            ..Default::default()
        };
        let cmd = build_command("a+", Path::new("/tmp"), &opts);
        assert!(cmd
            .get_args()
            .any(|a| a == std::ffi::OsStr::new("--regexp")));

        let literal = build_command("a+", Path::new("/tmp"), &SearchOptions::default());
        assert!(!literal
            .get_args()
            .any(|a| a == std::ffi::OsStr::new("--regexp")));
    }

    #[test]
    fn case_insensitive_is_the_default_and_can_be_turned_off() {
        let insensitive = build_command("a", Path::new("/tmp"), &SearchOptions::default());
        assert!(insensitive
            .get_args()
            .any(|a| a == std::ffi::OsStr::new("-i")));

        let sensitive = build_command(
            "a",
            Path::new("/tmp"),
            &SearchOptions {
                case_sensitive: true,
                ..Default::default()
            },
        );
        assert!(!sensitive
            .get_args()
            .any(|a| a == std::ffi::OsStr::new("-i")));
    }

    #[test]
    fn symlinks_are_not_followed() {
        // A link cycle must not turn the search into an unbounded walk.
        let cmd = build_command("a", Path::new("/tmp"), &SearchOptions::default());
        assert!(cmd
            .get_args()
            .any(|a| a == std::ffi::OsStr::new("--no-follow")));
    }

    /// These exercise the real binary. They skip only when `rg` is genuinely absent, and
    /// they are explicit rather than silently passing.
    mod with_ripgrep {
        use super::*;
        use std::fs;

        fn rg_available() -> bool {
            Command::new("rg").arg("--version").output().is_ok()
        }

        fn fixture() -> Option<(tempfile::TempDir, std::path::PathBuf)> {
            if !rg_available() {
                eprintln!("skipping: rg not on PATH");
                return None;
            }
            let dir = tempfile::tempdir().expect("temp dir");
            let file = dir.path().join("test.txt");
            fs::write(
                &file,
                "This is a test file\nWith multiple lines\nContaining test content\n",
            )
            .expect("write fixture");
            Some((dir, file))
        }

        #[test]
        fn finds_every_matching_line() {
            let Some((dir, file)) = fixture() else { return };
            let results =
                run_ripgrep_search("test", dir.path(), &SearchOptions::default()).expect("search");
            assert_eq!(results.len(), 2);
            assert_eq!(results[0].line_number, 1);
            assert_eq!(results[0].line_content, "This is a test file");
            assert_eq!(results[0].column_start, 10);
            assert_eq!(results[0].column_end, 14);
            assert_eq!(results[1].line_number, 3);
            assert!(results[0].file_path.ends_with("test.txt"));
            assert!(file.exists());
        }

        #[test]
        fn a_query_with_no_matches_is_ok_and_empty() {
            // rg exits 1 here; that must be an empty result, not an error.
            let Some((dir, _)) = fixture() else { return };
            let results =
                run_ripgrep_search("zzzznotpresent", dir.path(), &SearchOptions::default())
                    .expect("no-match must not be an error");
            assert!(results.is_empty());
        }

        #[test]
        fn the_result_cap_is_enforced() {
            let Some((dir, _)) = fixture() else { return };
            let opts = SearchOptions {
                max_results: 1,
                ..Default::default()
            };
            let results = run_ripgrep_search("test", dir.path(), &opts).expect("search");
            assert_eq!(results.len(), 1, "must respect max_results");
        }

        #[test]
        fn case_sensitivity_is_honoured() {
            let Some((dir, _)) = fixture() else { return };
            let opts = SearchOptions {
                case_sensitive: true,
                ..Default::default()
            };
            let hit = run_ripgrep_search("This", dir.path(), &opts).expect("search");
            assert_eq!(hit.len(), 1);
            let miss = run_ripgrep_search("this", dir.path(), &opts).expect("search");
            assert!(
                miss.is_empty(),
                "case-sensitive search must not match 'this'"
            );
        }

        #[test]
        fn an_invalid_regex_is_reported_as_a_pattern_error() {
            let Some((dir, _)) = fixture() else { return };
            let opts = SearchOptions {
                regex: true,
                ..Default::default()
            };
            let err = run_ripgrep_search("a(", dir.path(), &opts).unwrap_err();
            assert!(
                matches!(err, SearchError::InvalidPattern(_)),
                "expected an InvalidPattern, got {err:?}"
            );
        }

        #[test]
        fn a_hostile_query_is_treated_as_literal_text() {
            // Proves the query is not shell-interpreted: this pattern does not appear in the
            // fixture, and the search must simply return nothing rather than executing
            // anything.
            let Some((dir, _)) = fixture() else { return };
            let results = run_ripgrep_search("; rm -rf / #", dir.path(), &SearchOptions::default())
                .expect("search");
            assert!(results.is_empty());
        }

        #[test]
        fn reported_paths_are_absolute_and_readable() {
            // The whole point of absolutising: the UI passes these straight to load_file.
            let Some((dir, file)) = fixture() else { return };
            let results =
                run_ripgrep_search("test", dir.path(), &SearchOptions::default()).expect("search");
            assert!(!results.is_empty());
            for hit in &results {
                let path = std::path::Path::new(&hit.file_path);
                assert!(path.is_absolute(), "{} is not absolute", hit.file_path);
                assert!(
                    std::fs::read_to_string(path).is_ok(),
                    "reported path {} does not open",
                    hit.file_path
                );
            }
            assert_eq!(
                std::path::Path::new(&results[0].file_path)
                    .canonicalize()
                    .expect("canonical"),
                file.canonicalize().expect("canonical fixture")
            );
        }

        #[test]
        fn results_can_be_grouped_and_sliced_for_display() {
            let Some((dir, _)) = fixture() else { return };
            let results =
                run_ripgrep_search("test", dir.path(), &SearchOptions::default()).expect("search");
            let grouped = group_by_file(&results);
            assert_eq!(grouped.len(), 1);
            for hit in &grouped[0].1 {
                // The UI slices these offsets to highlight the match.
                let _ = &hit.line_content[hit.column_start..hit.column_end];
            }
        }
    }
}
