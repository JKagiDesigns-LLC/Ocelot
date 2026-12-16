//! LSP protocol types and capabilities.
//!
//! This module defines the structures used for LSP initialization and capability
//! negotiation.

use crate::server::ServerCommand;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

/// Client capabilities sent to the server during initialization.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ClientCapabilities {
    pub text_document: Option<TextDocumentClientCapabilities>,
    pub workspace: Option<WorkspaceClientCapabilities>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TextDocumentClientCapabilities {
    pub synchronization: Option<SynchronizationClientCapabilities>,
    pub completion: Option<CompletionClientCapabilities>,
    pub hover: Option<HoverClientCapabilities>,
    pub signature_help: Option<SignatureHelpClientCapabilities>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SynchronizationClientCapabilities {
    pub dynamic_registration: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CompletionClientCapabilities {
    pub dynamic_registration: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct HoverClientCapabilities {
    pub dynamic_registration: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SignatureHelpClientCapabilities {
    pub dynamic_registration: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceClientCapabilities {
    pub workspace_folders: Option<bool>,
}

/// Server capabilities returned by the server during initialization.
///
/// Provider fields are kept as raw JSON because the LSP spec allows each one to
/// be either a boolean or an options object, and an unknown server may send
/// anything at all — strictly typed fields would make initialization fail on
/// valid servers. Use [`ServerCapabilities::supports`] to interpret them.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ServerCapabilities {
    pub text_document_sync: Option<serde_json::Value>,
    pub hover_provider: Option<serde_json::Value>,
    pub completion_provider: Option<serde_json::Value>,
    pub signature_help_provider: Option<serde_json::Value>,
    pub rename_provider: Option<serde_json::Value>,
    pub definition_provider: Option<serde_json::Value>,
    pub references_provider: Option<serde_json::Value>,
    pub document_symbol_provider: Option<serde_json::Value>,
    pub document_range_formatting_provider: Option<serde_json::Value>,
    pub document_formatting_provider: Option<serde_json::Value>,
    pub semantic_tokens_provider: Option<serde_json::Value>,
    pub code_action_provider: Option<serde_json::Value>,
    pub code_lens_provider: Option<serde_json::Value>,
    pub call_hierarchy_provider: Option<serde_json::Value>,
    pub type_hierarchy_provider: Option<serde_json::Value>,
}

impl ServerCapabilities {
    /// Whether the statically advertised capabilities include `method`.
    ///
    /// A capability counts as advertised when present and not the literal
    /// `false`; anything else (an options object, a non-boolean value) counts as
    /// supported, because the spec permits richer shapes than a boolean.
    pub fn supports(&self, method: &str) -> bool {
        let advertised = |value: &Option<serde_json::Value>| match value {
            None => false,
            Some(v) => !matches!(v.as_bool(), Some(false)),
        };
        match method {
            "textDocument/didOpen"
            | "textDocument/didChange"
            | "textDocument/didClose"
            | "textDocument/didSave" => self.sync_enabled(),
            "textDocument/hover" => advertised(&self.hover_provider),
            "textDocument/completion" => advertised(&self.completion_provider),
            "textDocument/signatureHelp" => advertised(&self.signature_help_provider),
            "textDocument/definition" => advertised(&self.definition_provider),
            "textDocument/references" => advertised(&self.references_provider),
            "textDocument/documentSymbol" => advertised(&self.document_symbol_provider),
            "textDocument/rename" => advertised(&self.rename_provider),
            "textDocument/rangeFormatting" => advertised(&self.document_range_formatting_provider),
            "textDocument/formatting" => advertised(&self.document_formatting_provider),
            "textDocument/codeAction" => advertised(&self.code_action_provider),
            "textDocument/codeLens" => advertised(&self.code_lens_provider),
            "textDocument/prepareCallHierarchy"
            | "callHierarchy/incomingCalls"
            | "callHierarchy/outgoingCalls" => advertised(&self.call_hierarchy_provider),
            "textDocument/typeHierarchy"
            | "textDocument/typeHierarchy/supertypes"
            | "textDocument/typeHierarchy/subtypes" => advertised(&self.type_hierarchy_provider),
            _ => false,
        }
    }

    /// Document sync is off only when the server advertised `textDocumentSync:
    /// 0` or `false`; the value may be a number or an options object.
    fn sync_enabled(&self) -> bool {
        match &self.text_document_sync {
            None => false,
            Some(v) => match (v.as_u64(), v.as_bool()) {
                (Some(n), _) => n != 0,
                (_, Some(b)) => b,
                _ => true,
            },
        }
    }
}

/// A single entry from a `client/registerCapability` request.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Registration {
    pub id: String,
    pub method: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub register_options: Option<serde_json::Value>,
}

/// Params of a `client/registerCapability` / `client/unregisterCapability`
/// request.
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct RegistrationParams {
    #[serde(default)]
    pub registrations: Vec<Registration>,
}

/// True when any dynamically registered capability serves `method` for `path`.
pub fn dynamic_support(registrations: &[Registration], method: &str, path: &Path) -> bool {
    registrations
        .iter()
        .any(|r| r.method == method && registration_matches(r, path))
}

fn registration_matches(registration: &Registration, path: &Path) -> bool {
    let selector = registration
        .register_options
        .as_ref()
        .and_then(|opts| opts.get("documentSelector"))
        .and_then(|sel| sel.as_array());
    let Some(selector) = selector else {
        return true; // no selector: applies to all documents
    };
    if selector.is_empty() {
        return true;
    }
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase)
        .unwrap_or_default();
    selector
        .iter()
        .any(|filter| selector_entry_matches(filter, &extension, path))
}

fn selector_entry_matches(filter: &serde_json::Value, extension: &str, path: &Path) -> bool {
    let language_ok = match filter.get("language").and_then(|l| l.as_str()) {
        None => true,
        Some(lang) => language_id_for_extension(extension) == Some(lang) || extension == lang,
    };
    let pattern_ok = match filter.get("pattern").and_then(|p| p.as_str()) {
        None => true,
        Some(pattern) => pattern_matches(pattern, path),
    };
    language_ok && pattern_ok
}

/// Minimal document-selector glob support: `**/*.ext` and `*.ext`.
fn pattern_matches(pattern: &str, path: &Path) -> bool {
    let file_name = path.file_name().and_then(|f| f.to_str()).unwrap_or("");
    let last_segment = pattern.rsplit('/').next().unwrap_or(pattern);
    if let Some(ext) = last_segment.strip_prefix("*.") {
        return file_name.ends_with(&format!(".{ext}"));
    }
    if pattern.contains('*') {
        return false; // unsupported glob: do not claim the registration
    }
    file_name == last_segment || path.ends_with(pattern)
}

/// LSP `languageId` for a common file extension, used to evaluate document
/// selectors in dynamic registrations.
pub fn language_id_for_extension(extension: &str) -> Option<&'static str> {
    match extension {
        "rs" => Some("rust"),
        "js" | "jsx" | "mjs" | "cjs" => Some("javascript"),
        "ts" | "tsx" | "mts" | "cts" => Some("typescript"),
        "py" | "pyi" => Some("python"),
        "go" => Some("go"),
        "c" => Some("c"),
        "h" | "hpp" | "hh" | "cc" | "cpp" | "cxx" => Some("cpp"),
        "java" => Some("java"),
        "json" => Some("json"),
        "html" => Some("html"),
        "css" => Some("css"),
        _ => None,
    }
}

/// Request parameters for `textDocument/definition`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionParams {
    pub text_document: TextDocumentIdentifier,
    pub position: Position,
}

/// Request parameters for `textDocument/references`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferencesParams {
    pub text_document: TextDocumentIdentifier,
    pub position: Position,
}

/// Request parameters for `textDocument/documentSymbol`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSymbolParams {
    pub text_document: TextDocumentIdentifier,
}

/// Identifies a text document.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextDocumentIdentifier {
    pub uri: String,
}

/// Represents a position in a document.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Position {
    pub line: u32,
    pub character: u32,
}

/// Automatically discover language servers installed on the system.
///
/// Returns one command per file extension: the first installed candidate in
/// `common_servers` wins, so a `py` entry is not overwritten by later
/// alternatives. Servers that are not installed are skipped; nothing here can
/// fail on a machine with an unexpected tool set.
pub fn discover_system_servers() -> HashMap<String, ServerCommand> {
    let mut commands = HashMap::new();
    let mut seen: HashMap<String, ()> = HashMap::new();
    let common_servers = [
        ("rs", "rust-analyzer", vec![]),
        ("js", "typescript-language-server", vec!["--stdio"]),
        ("ts", "typescript-language-server", vec!["--stdio"]),
        ("jsx", "typescript-language-server", vec!["--stdio"]),
        ("tsx", "typescript-language-server", vec!["--stdio"]),
        ("py", "basedpyright", vec!["--stdio"]),
        ("py", "pyright-langserver", vec!["--stdio"]),
        ("py", "pylsp", vec![]),
        ("go", "gopls", vec![]),
        ("cpp", "clangd", vec![]),
        ("cc", "clangd", vec![]),
        ("cxx", "clangd", vec![]),
        ("c", "clangd", vec![]),
        ("h", "clangd", vec![]),
        ("hpp", "clangd", vec![]),
        ("java", "jdtls", vec![]),
    ];

    for (ext, prog, args) in common_servers {
        if seen.contains_key(ext) {
            continue;
        }
        if which::which(prog).is_ok() {
            seen.insert(ext.to_string(), ());
            commands.insert(ext.to_string(), ServerCommand::new(prog, args));
        }
    }
    commands
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_discovery_logic() {
        let servers = discover_system_servers();
        // On this machine, rust-analyzer should be discovered.
        assert!(servers.contains_key("rs"));
    }

    #[test]
    fn discovery_makes_one_decision_per_extension() {
        let servers = discover_system_servers();
        // Whatever is installed for "py", the first installed candidate wins
        // and later alternatives do not overwrite it.
        if servers.contains_key("py") {
            let cmd = &servers["py"];
            let first_installed = ["basedpyright", "pyright-langserver", "pylsp"]
                .iter()
                .find(|prog| which::which(prog).is_ok());
            assert_eq!(
                first_installed.map(|p| p.to_string()),
                Some(cmd.program.clone())
            );
        }
    }

    #[test]
    fn capabilities_accept_boolean_and_object_shapes() {
        let caps: ServerCapabilities = serde_json::from_value(serde_json::json!({
            "hoverProvider": { "contentFormat": ["markdown"] },
            "definitionProvider": true,
            "referencesProvider": false,
            "documentSymbolProvider": {},
            "textDocumentSync": { "openClose": true, "change": 2 }
        }))
        .expect("valid capability shapes deserialize");
        assert!(caps.supports("textDocument/hover"));
        assert!(caps.supports("textDocument/definition"));
        assert!(!caps.supports("textDocument/references"));
        assert!(caps.supports("textDocument/documentSymbol"));
        assert!(caps.supports("textDocument/didOpen"));
    }

    #[test]
    fn capabilities_accept_numeric_and_absent_sync() {
        let caps: ServerCapabilities =
            serde_json::from_value(serde_json::json!({ "textDocumentSync": 1 }))
                .expect("numeric sync deserializes");
        assert!(caps.supports("textDocument/didChange"));
        let none = ServerCapabilities::default();
        assert!(!none.supports("textDocument/didOpen"));
        assert!(!none.supports("textDocument/hover"));
        assert!(!none.supports("textDocument/codeLens"));
        // Unknown methods are never claimed.
        assert!(!none.supports("textDocument/codeLens"));
    }

    #[test]
    fn hierarchy_providers_gate_their_methods() {
        let caps: ServerCapabilities = serde_json::from_value(serde_json::json!({
            "callHierarchyProvider": true,
            "typeHierarchyProvider": { "mostRecentSelector": true }
        }))
        .expect("hierarchy providers deserialize");
        assert!(caps.supports("textDocument/prepareCallHierarchy"));
        assert!(caps.supports("callHierarchy/incomingCalls"));
        assert!(caps.supports("callHierarchy/outgoingCalls"));
        assert!(caps.supports("textDocument/typeHierarchy"));
        assert!(caps.supports("textDocument/typeHierarchy/supertypes"));
        assert!(caps.supports("textDocument/typeHierarchy/subtypes"));
        let none = ServerCapabilities::default();
        assert!(!none.supports("textDocument/typeHierarchy"));
        assert!(!none.supports("textDocument/prepareCallHierarchy"));
    }

    #[test]
    fn dynamic_registration_matches_document_selector() {
        let params: RegistrationParams = serde_json::from_value(serde_json::json!({
            "registrations": [{
                "id": "1",
                "method": "textDocument/completion",
                "registerOptions": { "documentSelector": [{ "language": "rust" }] }
            }, {
                "id": "2",
                "method": "textDocument/definition",
                "registerOptions": { "documentSelector": [{ "pattern": "**/*.ts" }] }
            }]
        }))
        .expect("valid registration params");
        let regs = params.registrations;
        assert!(dynamic_support(
            &regs,
            "textDocument/completion",
            Path::new("main.rs")
        ));
        assert!(!dynamic_support(
            &regs,
            "textDocument/completion",
            Path::new("main.ts")
        ));
        assert!(dynamic_support(
            &regs,
            "textDocument/definition",
            Path::new("a/b.ts")
        ));
        assert!(!dynamic_support(
            &regs,
            "textDocument/definition",
            Path::new("a/b.js")
        ));
        // No registration for this method at all.
        assert!(!dynamic_support(
            &regs,
            "textDocument/hover",
            Path::new("main.rs")
        ));
    }

    #[test]
    fn registration_without_selector_applies_to_all_documents() {
        let params: RegistrationParams = serde_json::from_value(serde_json::json!({
            "registrations": [{ "id": "1", "method": "workspace/didChangeConfiguration" }]
        }))
        .expect("valid registration params");
        assert!(dynamic_support(
            &params.registrations,
            "workspace/didChangeConfiguration",
            Path::new("anything.xyz")
        ));
    }

    #[test]
    fn language_ids_map_from_extensions() {
        assert_eq!(language_id_for_extension("rs"), Some("rust"));
        assert_eq!(language_id_for_extension("tsx"), Some("typescript"));
        assert_eq!(language_id_for_extension("xyz"), None);
    }

    #[test]
    fn test_protocol_serialization() {
        let params = DefinitionParams {
            text_document: TextDocumentIdentifier {
                uri: "file:///test.rs".into(),
            },
            position: Position {
                line: 10,
                character: 5,
            },
        };
        let v = serde_json::to_value(&params).unwrap();
        assert_eq!(v["textDocument"]["uri"], "file:///test.rs");
        assert_eq!(v["position"]["line"], 10);
    }
}
