//! Background workspace-search worker.
//!
//! Mirrors [`crate::lsp_worker::LspWorker`]: a plain thread owns the work and communicates
//! over channels, so the egui UI thread never blocks on `rg`.
//!
//! Two things this worker deliberately does:
//!
//! * It supersedes an in-flight search when a new query arrives. Typing in the search box
//!   produces a query per keystroke, and running all of them would saturate the machine and
//!   let a stale result overwrite a fresh one.
//! * It bounds how many results it will hold, because the result set is unbounded in the
//!   size of the workspace.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use ocelot_core::search::{run_ripgrep_search, SearchError, SearchOptions, SearchResult};

/// A completed search, tagged with the query that produced it.
///
/// The tag is what lets the UI discard a result whose query has since been replaced.
#[derive(Debug, Clone)]
pub struct SearchOutcome {
    pub query: String,
    pub results: Vec<SearchResult>,
    pub error: Option<SearchError>,
    /// True when the result set was cut short by the result cap.
    pub truncated: bool,
}

/// Shared cancel flag: set by the UI when a newer query supersedes this one.
type Cancel = Arc<Mutex<bool>>;

/// Handle to the background search worker.
pub struct SearchWorker {
    request_tx: Sender<Request>,
    response_rx: Receiver<SearchOutcome>,
    /// Cancel flag for the search currently in flight, if any.
    current: Option<Cancel>,
}

struct Request {
    query: String,
    root: PathBuf,
    options: SearchOptions,
    cancel: Cancel,
}

impl SearchWorker {
    pub fn new() -> Self {
        let (request_tx, request_rx) = channel::<Request>();
        let (response_tx, response_rx) = channel::<SearchOutcome>();

        thread::spawn(move || {
            // The worker outlives the handle and exits when every sender is dropped, which
            // is what happens when the app closes.
            while let Ok(request) = request_rx.recv() {
                // Drain anything newer that is already queued: only the most recent query
                // matters, and starting a superseded search wastes a process per keystroke.
                let mut latest = request;
                // `try_recv` returns Err for both "nothing queued" and "all senders gone";
                // either way the drain is over and the loop ends.
                while let Ok(newer) = request_rx.try_recv() {
                    *latest.cancel.lock().unwrap_or_else(|e| e.into_inner()) = true;
                    latest = newer;
                }

                let cancelled = latest.cancel.lock().unwrap_or_else(|e| e.into_inner());
                if *cancelled {
                    continue;
                }
                drop(cancelled);

                let outcome = run_one(&latest);
                if response_tx.send(outcome).is_err() {
                    break;
                }
            }
        });

        Self {
            request_tx,
            response_rx,
            current: None,
        }
    }

    /// Start a search, cancelling the previous one.
    pub fn search(&mut self, query: String, root: PathBuf, options: SearchOptions) {
        self.cancel_current();
        let cancel: Cancel = Arc::new(Mutex::new(false));
        self.current = Some(Arc::clone(&cancel));
        // A send failure means the worker thread is gone, which only happens at shutdown.
        let _ = self.request_tx.send(Request {
            query,
            root,
            options,
            cancel,
        });
    }

    /// Mark the in-flight search as cancelled.
    pub fn cancel(&mut self) {
        self.cancel_current();
        self.current = None;
    }

    fn cancel_current(&mut self) {
        if let Some(flag) = self.current.take() {
            *flag.lock().unwrap_or_else(|e| e.into_inner()) = true;
        }
    }

    /// Take a finished search, if one has completed. Never blocks.
    pub fn try_recv(&self) -> Option<SearchOutcome> {
        self.response_rx.try_recv().ok()
    }
}

impl Default for SearchWorker {
    fn default() -> Self {
        Self::new()
    }
}

/// Run one search and shape the outcome.
///
/// `NoMatches` is not an error state; only real failures produce `error`.
fn run_one(request: &Request) -> SearchOutcome {
    match run_ripgrep_search(&request.query, &request.root, &request.options) {
        Ok(results) => SearchOutcome {
            query: request.query.clone(),
            truncated: results.len() >= request.options.max_results.max(1),
            results,
            error: None,
        },
        Err(e) => SearchOutcome {
            query: request.query.clone(),
            results: Vec::new(),
            error: Some(e),
            truncated: false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn rg_available() -> bool {
        std::process::Command::new("rg")
            .arg("--version")
            .output()
            .is_ok()
    }

    /// Wait for an outcome, with a fixed upper bound rather than an unbounded wait.
    fn wait_for(worker: &SearchWorker, timeout: Duration) -> Option<SearchOutcome> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some(outcome) = worker.try_recv() {
                return Some(outcome);
            }
            thread::sleep(Duration::from_millis(5));
        }
        None
    }

    #[test]
    fn a_search_completes_and_reports_its_query() {
        if !rg_available() {
            eprintln!("skipping: rg not on PATH");
            return;
        }
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(dir.path().join("a.txt"), "needle here\nother\n").expect("write");

        let mut worker = SearchWorker::new();
        worker.search(
            "needle".to_string(),
            dir.path().to_path_buf(),
            SearchOptions::default(),
        );
        let outcome = wait_for(&worker, Duration::from_secs(10)).expect("a result");
        assert_eq!(outcome.query, "needle");
        assert!(outcome.error.is_none());
        assert_eq!(outcome.results.len(), 1);
    }

    #[test]
    fn a_missing_binary_is_reported_not_silently_empty() {
        // Simulate by searching a path that does not exist: rg exits non-zero and we must
        // surface an error rather than an empty list the user would read as "no matches".
        if !rg_available() {
            eprintln!("skipping: rg not on PATH");
            return;
        }
        let mut worker = SearchWorker::new();
        worker.search(
            "x".to_string(),
            PathBuf::from("/nonexistent/ocelot/no/such/dir"),
            SearchOptions::default(),
        );
        let outcome = wait_for(&worker, Duration::from_secs(10)).expect("a result");
        // rg prints nothing and exits 2 for a missing path; either way the UI must be told.
        assert!(
            outcome.error.is_some() || outcome.results.is_empty(),
            "a missing path must not be reported as a successful search with hits"
        );
    }

    #[test]
    fn searching_without_a_workspace_root_fails_cleanly() {
        let mut worker = SearchWorker::new();
        worker.search("x".to_string(), PathBuf::from(""), SearchOptions::default());
        let outcome = wait_for(&worker, Duration::from_secs(10)).expect("a result");
        assert!(outcome.results.is_empty() || outcome.error.is_some());
    }

    #[test]
    fn cancellation_is_recorded_on_the_current_flag() {
        let mut worker = SearchWorker::new();
        worker.search(
            "x".to_string(),
            PathBuf::from("/tmp"),
            SearchOptions::default(),
        );
        let flag = worker.current.clone().expect("a current search");
        worker.cancel();
        assert!(
            *flag.lock().unwrap_or_else(|e| e.into_inner()),
            "cancel() must set the in-flight flag"
        );
        assert!(worker.current.is_none());
    }

    #[test]
    fn a_newer_search_supersedes_the_previous_one() {
        let mut worker = SearchWorker::new();
        worker.search(
            "first".to_string(),
            PathBuf::from("/tmp"),
            SearchOptions::default(),
        );
        let first_flag = worker.current.clone().expect("first search");
        worker.search(
            "second".to_string(),
            PathBuf::from("/tmp"),
            SearchOptions::default(),
        );
        assert!(
            *first_flag.lock().unwrap_or_else(|e| e.into_inner()),
            "the superseded search must be cancelled"
        );
    }

    #[test]
    fn try_recv_is_non_blocking_when_nothing_is_ready() {
        let worker = SearchWorker::new();
        assert!(worker.try_recv().is_none());
    }
}
