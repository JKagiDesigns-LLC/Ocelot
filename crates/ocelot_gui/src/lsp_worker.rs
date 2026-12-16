//! Async LSP worker for the GUI.
//!
//! Mirrors [`AiWorker`]: owns a Tokio runtime and exposes synchronous methods
//! that the egui UI thread can call to send `textDocument/didOpen` and
//! `textDocument/didChange` notifications to any running language server.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

use ocelot_lsp::ServerManager;

/// Simplified outcome of an LSP operation.
#[derive(Clone, Debug)]
pub struct LspResult {
    pub method: String,
    pub error: Option<String>,
    pub data: Option<String>,
}

/// Background worker that owns a Tokio runtime for LSP clients.
pub struct LspWorker {
    _runtime: tokio::runtime::Runtime,
    request_tx: Sender<LspRequest>,
    response_rx: Receiver<LspResult>,
}

#[derive(Clone, Debug)]
enum LspRequest {
    DidOpen {
        workspace_root: PathBuf,
        file_path: PathBuf,
        language_id: String,
        text: String,
    },
    DidChange {
        workspace_root: PathBuf,
        file_path: PathBuf,
        text: String,
    },
    Hover {
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
    },
    Complete {
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
    },
    Definition {
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
    },
    References {
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
    },
    DocumentHighlight {
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
    },
    PrepareCallHierarchy {
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
    },
    CallHierarchyCalls {
        workspace_root: PathBuf,
        file_path: PathBuf,
        item: serde_json::Value,
        outgoing: bool,
    },
    PrepareTypeHierarchy {
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
    },
    TypeHierarchyEdges {
        workspace_root: PathBuf,
        file_path: PathBuf,
        item: serde_json::Value,
        supertypes: bool,
    },
    DocumentSymbols {
        workspace_root: PathBuf,
        file_path: PathBuf,
    },
    CodeAction {
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
        context: serde_json::Value,
    },
    FormatDocument {
        workspace_root: PathBuf,
        file_path: PathBuf,
    },
    FormatRange {
        workspace_root: PathBuf,
        file_path: PathBuf,
        start_line: u32,
        start_char: u32,
        end_line: u32,
        end_char: u32,
    },
    SignatureHelp {
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
    },
    Rename {
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
        new_name: String,
    },
    CodeLens {
        workspace_root: PathBuf,
        file_path: PathBuf,
    },
    CustomRequest {
        workspace_root: PathBuf,
        file_path: PathBuf,
        method: String,
        params: serde_json::Value,
    },
}

impl LspWorker {
    /// Start the worker with the default language-server registry.
    pub fn new() -> Self {
        let manager = Arc::new(ServerManager::with_defaults());
        let (request_tx, request_rx) = channel::<LspRequest>();
        let (response_tx, response_rx) = channel::<LspResult>();
        let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
        let rt_handle = runtime.handle().clone();
        std::thread::spawn(move || {
            rt_handle.block_on(async {
                // Server-initiated notifications arrive outside any request:
                // drain them on a tick into the same result channel the GUI
                // already polls, so publishDiagnostics reaches the editor.
                {
                    let manager = Arc::clone(&manager);
                    let response_tx = response_tx.clone();
                    tokio::spawn(async move {
                        let mut tick = tokio::time::interval(std::time::Duration::from_millis(250));
                        loop {
                            tick.tick().await;
                            for (method, params) in manager.drain_notifications() {
                                let _ = response_tx.send(LspResult {
                                    method,
                                    error: None,
                                    data: params.map(|p| p.to_string()),
                                });
                            }
                        }
                    });
                }
                while let Ok(req) = request_rx.recv() {
                    let response_tx = response_tx.clone();
                    let manager = Arc::clone(&manager);
                    tokio::spawn(async move {
                        let (method, result) = match req {
                            LspRequest::DidOpen {
                                workspace_root,
                                file_path,
                                language_id,
                                text,
                            } => {
                                let method = "textDocument/didOpen".to_string();
                                let params = serde_json::json!({
                                    "textDocument": {
                                        "uri": format!("file://{}", file_path.display()),
                                        "languageId": language_id,
                                        "version": 1,
                                        "text": text,
                                    }
                                });
                                let res = match manager
                                    .get_or_start(&workspace_root, &file_path)
                                    .await
                                {
                                    Ok(_guard) => {
                                        manager
                                            .notify(
                                                &workspace_root,
                                                &file_path,
                                                &method,
                                                params,
                                            )
                                            .await
                                            .map(|()| serde_json::Value::Null)
                                    }
                                    Err(e) => Err(e),
                                };
                                (method, res)
                            }
                            LspRequest::DidChange {
                                workspace_root,
                                file_path,
                                text,
                            } => {
                                let method = "textDocument/didChange".to_string();
                                let params = serde_json::json!({
                                    "textDocument": {
                                        "uri": format!("file://{}", file_path.display()),
                                        "version": 2,
                                    },
                                    "contentChanges": [{ "text": text }]
                                });
                                let res = match manager
                                    .get_or_start(&workspace_root, &file_path)
                                    .await
                                {
                                    Ok(_guard) => {
                                        manager
                                            .notify(
                                                &workspace_root,
                                                &file_path,
                                                &method,
                                                params,
                                            )
                                            .await
                                            .map(|()| serde_json::Value::Null)
                                    }
                                    Err(e) => Err(e),
                                };
                                (method, res)
                            }
                            LspRequest::Hover {
                                workspace_root,
                                file_path,
                                line,
                                character,
                            } => {
                                let method = "textDocument/hover".to_string();
                                let params = serde_json::json!({
                                    "textDocument": { "uri": format!("file://{}", file_path.display()) },
                                    "position": { "line": line, "character": character }
                                });
                                let res = match manager
                                    .get_or_start(&workspace_root, &file_path)
                                    .await
                                {
                                    Ok(_guard) => {
                                        manager
                                            .request(
                                                &workspace_root,
                                                &file_path,
                                                &method,
                                                params,
                                            )
                                            .await
                                    }
                                    Err(e) => Err(e),
                                };
                                (method, res)
                            }
                            LspRequest::Complete {
                                workspace_root,
                                file_path,
                                line,
                                character,
                            } => {
                                let method = "textDocument/completion".to_string();
                                let params = serde_json::json!({
                                    "textDocument": { "uri": format!("file://{}", file_path.display()) },
                                    "position": { "line": line, "character": character }
                                });
                                let res = match manager
                                    .get_or_start(&workspace_root, &file_path)
                                    .await
                                {
                                    Ok(_guard) => {
                                        manager
                                            .request(
                                                &workspace_root,
                                                &file_path,
                                                &method,
                                                params,
                                            )
                                            .await
                                    }
                                    Err(e) => Err(e),
                                };
                                (method, res)
                            }
                            LspRequest::Definition {
                                workspace_root,
                                file_path,
                                line,
                                character,
                            } => {
                                let method = "textDocument/definition".to_string();
                                let params = serde_json::json!({
                                    "textDocument": { "uri": format!("file://{}", file_path.display()) },
                                    "position": { "line": line, "character": character }
                                });
                                let res = match manager
                                    .get_or_start(&workspace_root, &file_path)
                                    .await
                                {
                                    Ok(_guard) => {
                                        manager
                                            .request(
                                                &workspace_root,
                                                &file_path,
                                                &method,
                                                params,
                                            )
                                            .await
                                    }
                                    Err(e) => Err(e),
                                };
                                (method, res)
                            }
                            LspRequest::References {
                                workspace_root,
                                file_path,
                                line,
                                character,
                            } => {
                                let method = "textDocument/references".to_string();
                                let params = serde_json::json!({
                                    "textDocument": { "uri": format!("file://{}", file_path.display()) },
                                    "position": { "line": line, "character": character }
                                });
                                let res = match manager
                                    .get_or_start(&workspace_root, &file_path)
                                    .await
                                {
                                    Ok(_guard) => {
                                        manager
                                            .request(
                                                &workspace_root,
                                                &file_path,
                                                &method,
                                                params,
                                            )
                                            .await
                                    }
                                    Err(e) => Err(e),
                                };
                                (method, res)
                            }
                            LspRequest::DocumentSymbols {
                                workspace_root,
                                file_path,
                            } => {
                                let method = "textDocument/documentSymbol".to_string();
                                let params = serde_json::json!({
                                    "textDocument": { "uri": format!("file://{}", file_path.display()) }
                                });
                                let res = match manager
                                    .get_or_start(&workspace_root, &file_path)
                                    .await
                                {
                                    Ok(_guard) => {
                                        manager
                                            .request(
                                                &workspace_root,
                                                &file_path,
                                                &method,
                                                params,
                                            )
                                            .await
                                    }
                                    Err(e) => Err(e),
                                };
                                (method, res)
                            }
                              LspRequest::CodeAction {
                                  workspace_root,
                                  file_path,
                                  line,
                                  character,
                                  context,
                              } => {
                                  let method = "textDocument/codeAction".to_string();
                                  let params = serde_json::json!({
                                      "textDocument": { "uri": format!("file://{}", file_path.display()) },
                                      "range": {
                                          "start": { "line": line, "character": character },
                                          "end": { "line": line, "character": character }
                                      },
                                      "context": context,
                                  });
                                  let res = manager
                                      .request(&workspace_root, &file_path, &method, params)
                                      .await;
                                  (method, res)
                              }
                              LspRequest::FormatDocument {
                                  workspace_root,
                                  file_path,
                              } => {
                                  let method = "textDocument/formatting".to_string();
                                  let params = serde_json::json!({
                                      "textDocument": { "uri": format!("file://{}", file_path.display()) },
                                      "options": { "tabSize": 4, "insertSpaces": true }
                                  });
                                  let res = manager
                                      .request(&workspace_root, &file_path, &method, params)
                                      .await;
                                  (method, res)
                              }
                              LspRequest::FormatRange {
                                  workspace_root,
                                  file_path,
                                  start_line,
                                  start_char,
                                  end_line,
                                  end_char,
                              } => {
                                  let method = "textDocument/rangeFormatting".to_string();
                                  let params = serde_json::json!({
                                      "textDocument": { "uri": format!("file://{}", file_path.display()) },
                                      "range": {
                                          "start": { "line": start_line, "character": start_char },
                                          "end": { "line": end_line, "character": end_char }
                                      },
                                      "options": { "tabSize": 4, "insertSpaces": true }
                                  });
                                  let res = manager
                                      .request(&workspace_root, &file_path, &method, params)
                                      .await;
                                  (method, res)
                              }
                                LspRequest::SignatureHelp {
                                    workspace_root,
                                    file_path,
                                    line,
                                    character,
                                } => {
                                    let method = "textDocument/signatureHelp".to_string();
                                    let params = serde_json::json!({
                                        "textDocument": { "uri": format!("file://{}", file_path.display()) },
                                        "position": { "line": line, "character": character }
                                    });
                                    let res = manager
                                        .request(&workspace_root, &file_path, &method, params)
                                        .await;
                                    (method, res)
                                }
                                LspRequest::Rename {
                                    workspace_root,
                                    file_path,
                                    line,
                                    character,
                                    new_name,
                                } => {
                                    let method = "textDocument/rename".to_string();
                                    let params = serde_json::json!({
                                        "textDocument": { "uri": format!("file://{}", file_path.display()) },
                                        "position": { "line": line, "character": character },
                                        "newName": new_name,
                                    });
                                    let res = manager
                                        .request(&workspace_root, &file_path, &method, params)
                                        .await;
                                    (method, res)
                                }
                                LspRequest::CodeLens {
                                    workspace_root,
                                    file_path,
                                } => {
                                    let method = "textDocument/codeLens".to_string();
                                    let params = serde_json::json!({
                                        "textDocument": { "uri": format!("file://{}", file_path.display()) }
                                    });
                                    let res = manager
                                        .request(&workspace_root, &file_path, &method, params)
                                        .await;
                                    (method, res)
                                }
                                LspRequest::PrepareTypeHierarchy {
                                    workspace_root,
                                    file_path,
                                    line,
                                    character,
                                } => {
                                    let method =
                                        "textDocument/typeHierarchy".to_string();
                                    let params = serde_json::json!({
                                        "textDocument": { "uri": format!("file://{}", file_path.display()) },
                                        "position": { "line": line, "character": character }
                                    });
                                    let res = match manager
                                        .get_or_start(&workspace_root, &file_path)
                                        .await
                                    {
                                        Ok(_guard) => {
                                            manager
                                                .request(
                                                    &workspace_root,
                                                    &file_path,
                                                    &method,
                                                    params,
                                                )
                                                .await
                                        }
                                        Err(e) => Err(e),
                                    };
                                    (method, res)
                                }
                                LspRequest::TypeHierarchyEdges {
                                    workspace_root,
                                    file_path,
                                    item,
                                    supertypes,
                                } => {
                                    let method = if supertypes {
                                        "textDocument/typeHierarchy/supertypes"
                                            .to_string()
                                    } else {
                                        "textDocument/typeHierarchy/subtypes"
                                            .to_string()
                                    };
                                    let params = serde_json::json!({ "item": item });
                                    let res = match manager
                                        .get_or_start(&workspace_root, &file_path)
                                        .await
                                    {
                                        Ok(_guard) => {
                                            manager
                                                .request(
                                                    &workspace_root,
                                                    &file_path,
                                                    &method,
                                                    params,
                                                )
                                                .await
                                        }
                                        Err(e) => Err(e),
                                    };
                                    (method, res)
                                }
                                LspRequest::PrepareCallHierarchy {
                                    workspace_root,
                                    file_path,
                                    line,
                                    character,
                                } => {
                                    let method =
                                        "textDocument/prepareCallHierarchy".to_string();
                                    let params = serde_json::json!({
                                        "textDocument": { "uri": format!("file://{}", file_path.display()) },
                                        "position": { "line": line, "character": character }
                                    });
                                    let res = match manager
                                        .get_or_start(&workspace_root, &file_path)
                                        .await
                                    {
                                        Ok(_guard) => {
                                            manager
                                                .request(
                                                    &workspace_root,
                                                    &file_path,
                                                    &method,
                                                    params,
                                                )
                                                .await
                                        }
                                        Err(e) => Err(e),
                                    };
                                    (method, res)
                                }
                                LspRequest::CallHierarchyCalls {
                                    workspace_root,
                                    file_path,
                                    item,
                                    outgoing,
                                } => {
                                    let method = if outgoing {
                                        "callHierarchy/outgoingCalls".to_string()
                                    } else {
                                        "callHierarchy/incomingCalls".to_string()
                                    };
                                    let params = serde_json::json!({ "item": item });
                                    let res = match manager
                                        .get_or_start(&workspace_root, &file_path)
                                        .await
                                    {
                                        Ok(_guard) => {
                                            manager
                                                .request(
                                                    &workspace_root,
                                                    &file_path,
                                                    &method,
                                                    params,
                                                )
                                                .await
                                        }
                                        Err(e) => Err(e),
                                    };
                                    (method, res)
                                }
                                LspRequest::DocumentHighlight {
                                    workspace_root,
                                    file_path,
                                    line,
                                    character,
                                } => {
                                    let method = "textDocument/documentHighlight".to_string();
                                    let params = serde_json::json!({
                                        "textDocument": { "uri": format!("file://{}", file_path.display()) },
                                        "position": { "line": line, "character": character }
                                    });
                                    let res = match manager
                                        .get_or_start(&workspace_root, &file_path)
                                        .await
                                    {
                                        Ok(_guard) => {
                                            manager
                                                .request(
                                                    &workspace_root,
                                                    &file_path,
                                                    &method,
                                                    params,
                                                )
                                                .await
                                        }
                                        Err(e) => Err(e),
                                    };
                                    (method, res)
                                }
                                LspRequest::CustomRequest {
                                    workspace_root,
                                    file_path,
                                    method,
                                    params,
                                } => {
                                    let res = manager
                                        .request(&workspace_root, &file_path, &method, params)
                                        .await;
                                    (method, res)
                                }
                            };
                        let (error, data) = match result {
                            Ok(value) => (None, Some(value.to_string())),
                            Err(e) => (Some(e.to_string()), None),
                        };
                        let _ = response_tx.send(LspResult { method, error, data });
                    });
                }
            });
        });
        Self {
            _runtime: runtime,
            request_tx,
            response_rx,
        }
    }

    /// Notify the language server that a file was opened.
    pub fn did_open(
        &self,
        workspace_root: PathBuf,
        file_path: PathBuf,
        language_id: String,
        text: String,
    ) {
        let _ = self.request_tx.send(LspRequest::DidOpen {
            workspace_root,
            file_path,
            language_id,
            text,
        });
    }

    /// Notify the language server that a file changed.
    pub fn did_change(&self, workspace_root: PathBuf, file_path: PathBuf, text: String) {
        let _ = self.request_tx.send(LspRequest::DidChange {
            workspace_root,
            file_path,
            text,
        });
    }

    /// Request hover information for a position in a file.
    pub fn hover(&self, workspace_root: PathBuf, file_path: PathBuf, line: u32, character: u32) {
        let _ = self.request_tx.send(LspRequest::Hover {
            workspace_root,
            file_path,
            line,
            character,
        });
    }

    /// Request completion items for a position in a file.
    pub fn complete(&self, workspace_root: PathBuf, file_path: PathBuf, line: u32, character: u32) {
        let _ = self.request_tx.send(LspRequest::Complete {
            workspace_root,
            file_path,
            line,
            character,
        });
    }

    /// Request go-to-definition for a position in a file.
    pub fn definition(
        &self,
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
    ) {
        let _ = self.request_tx.send(LspRequest::Definition {
            workspace_root,
            file_path,
            line,
            character,
        });
    }

    /// Request references for a position in a file.
    pub fn references(
        &self,
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
    ) {
        let _ = self.request_tx.send(LspRequest::References {
            workspace_root,
            file_path,
            line,
            character,
        });
    }

    /// Request document symbols for a file.
    pub fn document_symbols(&self, workspace_root: PathBuf, file_path: PathBuf) {
        let _ = self.request_tx.send(LspRequest::DocumentSymbols {
            workspace_root,
            file_path,
        });
    }

    /// Request code actions for a position in a file.
    pub fn code_actions(
        &self,
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
        context: serde_json::Value,
    ) {
        let _ = self.request_tx.send(LspRequest::CodeAction {
            workspace_root,
            file_path,
            line,
            character,
            context,
        });
    }

    /// Request formatting for the whole document.
    pub fn format_document(&self, workspace_root: PathBuf, file_path: PathBuf) {
        let _ = self.request_tx.send(LspRequest::FormatDocument {
            workspace_root,
            file_path,
        });
    }

    /// Request formatting for a selected range.
    pub fn format_range(
        &self,
        workspace_root: PathBuf,
        file_path: PathBuf,
        start_line: u32,
        start_char: u32,
        end_line: u32,
        end_char: u32,
    ) {
        let _ = self.request_tx.send(LspRequest::FormatRange {
            workspace_root,
            file_path,
            start_line,
            start_char,
            end_line,
            end_char,
        });
    }

    /// Send a custom request to the language server.
    /// Request signature help for a position in a file.
    pub fn signature_help(
        &self,
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
    ) {
        let _ = self.request_tx.send(LspRequest::SignatureHelp {
            workspace_root,
            file_path,
            line,
            character,
        });
    }

    pub fn rename(
        &self,
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
        new_name: String,
    ) {
        let _ = self.request_tx.send(LspRequest::Rename {
            workspace_root,
            file_path,
            line,
            character,
            new_name,
        });
    }

    /// Request code lenses for a file.
    pub fn code_lens(&self, workspace_root: PathBuf, file_path: PathBuf) {
        let _ = self.request_tx.send(LspRequest::CodeLens {
            workspace_root,
            file_path,
        });
    }

    pub fn prepare_type_hierarchy(
        &self,
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
    ) {
        let _ = self.request_tx.send(LspRequest::PrepareTypeHierarchy {
            workspace_root,
            file_path,
            line,
            character,
        });
    }

    pub fn type_hierarchy_edges(
        &self,
        workspace_root: PathBuf,
        file_path: PathBuf,
        item: serde_json::Value,
        supertypes: bool,
    ) {
        let _ = self.request_tx.send(LspRequest::TypeHierarchyEdges {
            workspace_root,
            file_path,
            item,
            supertypes,
        });
    }

    pub fn prepare_call_hierarchy(
        &self,
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
    ) {
        let _ = self.request_tx.send(LspRequest::PrepareCallHierarchy {
            workspace_root,
            file_path,
            line,
            character,
        });
    }

    pub fn call_hierarchy_calls(
        &self,
        workspace_root: PathBuf,
        file_path: PathBuf,
        item: serde_json::Value,
        outgoing: bool,
    ) {
        let _ = self.request_tx.send(LspRequest::CallHierarchyCalls {
            workspace_root,
            file_path,
            item,
            outgoing,
        });
    }

    pub fn document_highlight(
        &self,
        workspace_root: PathBuf,
        file_path: PathBuf,
        line: u32,
        character: u32,
    ) {
        let _ = self.request_tx.send(LspRequest::DocumentHighlight {
            workspace_root,
            file_path,
            line,
            character,
        });
    }

    pub fn request_with_context(
        &self,
        workspace_root: PathBuf,
        file_path: PathBuf,
        method: String,
        params: serde_json::Value,
    ) {
        let _ = self.request_tx.send(LspRequest::CustomRequest {
            workspace_root,
            file_path,
            method,
            params,
        });
    }

    /// Poll for any LSP operation results (non-blocking).
    pub fn poll_results(&self) -> Vec<LspResult> {
        let mut out = Vec::new();
        while let Ok(r) = self.response_rx.try_recv() {
            out.push(r);
        }
        out
    }
}

impl Default for LspWorker {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The whole notification chain against a real rust-analyzer: open a
    /// crate with a type error and wait for the server's publishDiagnostics
    /// to reach the polled result channel. Before this test existed the
    /// chain died twice over: nothing ever called get_or_start, so no server
    /// spawned, and the handshake never sent `initialized`, so the server
    /// that did spawn killed itself.
    #[test]
    fn publish_diagnostics_reaches_the_gui_channel() {
        let dir = std::env::temp_dir().join(format!("ocelot-lsp-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"diag\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("src/main.rs"),
            "fn main() {\n    let x: i32 = \"not a number\";\n    println!(\"{x}\");\n}\n",
        )
        .unwrap();
        let source = std::fs::read_to_string(dir.join("src/main.rs")).unwrap();

        let worker = LspWorker::new();
        worker.did_open(
            dir.clone(),
            dir.join("src/main.rs"),
            "rust".to_string(),
            source,
        );

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(45);
        let mut seen: Vec<String> = Vec::new();
        while std::time::Instant::now() < deadline {
            for result in worker.poll_results() {
                seen.push(result.method.clone());
                if result.method == "textDocument/publishDiagnostics" {
                    return;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        panic!("no publishDiagnostics within 45s; saw methods: {seen:?}");
    }
}
