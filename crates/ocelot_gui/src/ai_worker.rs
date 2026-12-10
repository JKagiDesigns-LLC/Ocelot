//! Async AI completion worker for the GUI.
//!
//! The worker owns a `tokio` runtime and routes completion requests to the
//! configured provider. Results are sent back to the UI thread on a channel.

use ocelot_ai::{AiProviderKind, AiRouter, CompletionRequest};
use std::sync::mpsc::{channel, Receiver, Sender};

/// Result of an async completion request.
#[derive(Clone, Debug)]
pub struct CompletionResult {
    pub request_id: u64,
    pub text: String,
}

/// Handle to the background AI worker.
pub struct AiWorker {
    _runtime: tokio::runtime::Runtime,
    request_tx: Sender<(u64, CompletionRequest, AiProviderKind)>,
    response_rx: Receiver<CompletionResult>,
    next_id: u64,
}

impl AiWorker {
    pub fn new(router: AiRouter) -> Self {
        let (request_tx, request_rx) = channel::<(u64, CompletionRequest, AiProviderKind)>();
        let (response_tx, response_rx) = channel::<CompletionResult>();
        let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
        let rt_handle = runtime.handle().clone();
        std::thread::spawn(move || {
            rt_handle.block_on(async {
                while let Ok((id, request, kind)) = request_rx.recv() {
                    let response_tx = response_tx.clone();
                    let router = router.clone();
                    tokio::spawn(async move {
                        let text = match router.complete(kind, request).await {
                            Ok(resp) => resp.text,
                            Err(_) => String::new(),
                        };
                        let _ = response_tx.send(CompletionResult {
                            request_id: id,
                            text,
                        });
                    });
                }
            });
        });
        Self {
            _runtime: runtime,
            request_tx,
            response_rx,
            next_id: 1,
        }
    }

    /// Queue a completion request. Returns the request id used to match the response.
    pub fn request(&mut self, request: CompletionRequest, kind: AiProviderKind) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let _ = self.request_tx.send((id, request, kind));
        id
    }

    /// Poll for any finished completions (non-blocking).
    pub fn poll_responses(&self) -> Vec<CompletionResult> {
        let mut out = Vec::new();
        while let Ok(r) = self.response_rx.try_recv() {
            out.push(r);
        }
        out
    }
}
