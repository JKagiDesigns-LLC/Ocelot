//! The `vscode.*` API shim (ADR §4, "VSCode extension compatibility layer").
//!
//! Exposes the ADR surface — commands, workspace, languages, windows and
//! `TextDocument` — as synchronous, in-process registries. The sandbox
//! transport (Phase 3, [`crate::sandbox`]) will forward extension calls into
//! these registries.

/// A plain-text document as seen through the `vscode.TextDocument` shim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextDocument {
    uri: String,
    language_id: String,
    version: i32,
    text: String,
}

impl TextDocument {
    /// Creates a document at version 1.
    pub fn new(
        uri: impl Into<String>,
        language_id: impl Into<String>,
        text: impl Into<String>,
    ) -> Self {
        Self {
            uri: uri.into(),
            language_id: language_id.into(),
            version: 1,
            text: text.into(),
        }
    }

    /// The document URI, e.g. `file:///home/me/main.rs`.
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// The language identifier, e.g. `rust`.
    pub fn language_id(&self) -> &str {
        &self.language_id
    }

    /// Monotonically increasing document version.
    pub fn version(&self) -> i32 {
        self.version
    }

    /// The full text of the document.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replaces the text and bumps the version. Fails on version overflow.
    pub fn set_text(&mut self, text: impl Into<String>) -> Result<(), String> {
        self.version = self
            .version
            .checked_add(1)
            .ok_or("TextDocument version overflow")?;
        self.text = text.into();
        Ok(())
    }
}

/// `vscode.commands`: command registration and execution.
pub mod commands {
    use std::collections::HashMap;

    /// Hard cap on registered commands (nothing grows without bound).
    const MAX_COMMANDS: usize = 4096;

    /// A command handler: takes string arguments, returns a string result.
    pub type CommandHandler = Box<dyn Fn(&[String]) -> Result<String, String> + Send + Sync>;

    #[derive(Debug, PartialEq, Eq)]
    pub enum CommandError {
        /// A command with this id is already registered.
        AlreadyRegistered(String),
        /// No command with this id is registered.
        NotFound(String),
        /// The registry is at capacity.
        LimitReached,
        /// The handler itself returned an error.
        Failed(String),
    }

    impl std::fmt::Display for CommandError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                CommandError::AlreadyRegistered(id) => {
                    write!(f, "command already registered: {id}")
                }
                CommandError::NotFound(id) => write!(f, "command not found: {id}"),
                CommandError::LimitReached => write!(f, "command registry full"),
                CommandError::Failed(msg) => write!(f, "command failed: {msg}"),
            }
        }
    }

    impl std::error::Error for CommandError {}

    /// Registry of `registerCommand` / `executeCommand` handlers.
    #[derive(Default)]
    pub struct CommandRegistry {
        handlers: HashMap<String, CommandHandler>,
    }

    impl CommandRegistry {
        pub fn new() -> Self {
            Self::default()
        }

        /// `vscode.commands.registerCommand(id, handler)`.
        pub fn register(
            &mut self,
            id: impl Into<String>,
            handler: CommandHandler,
        ) -> Result<(), CommandError> {
            let id = id.into();
            if self.handlers.contains_key(&id) {
                return Err(CommandError::AlreadyRegistered(id));
            }
            if self.handlers.len() >= MAX_COMMANDS {
                return Err(CommandError::LimitReached);
            }
            self.handlers.insert(id, handler);
            Ok(())
        }

        /// `vscode.commands.executeCommand(id, ...args)`.
        pub fn execute(&self, id: &str, args: &[String]) -> Result<String, CommandError> {
            let handler = self
                .handlers
                .get(id)
                .ok_or_else(|| CommandError::NotFound(id.to_string()))?;
            handler(args).map_err(CommandError::Failed)
        }

        /// Number of registered commands.
        pub fn len(&self) -> usize {
            self.handlers.len()
        }

        pub fn is_empty(&self) -> bool {
            self.handlers.is_empty()
        }
    }
}

/// `vscode.workspace`: the open-text-documents registry.
pub mod workspace {
    use super::TextDocument;
    use std::collections::HashMap;

    /// Hard cap on simultaneously open documents.
    const MAX_OPEN_DOCUMENTS: usize = 4096;

    #[derive(Debug, PartialEq, Eq)]
    pub enum WorkspaceError {
        /// A document with this URI is already open.
        AlreadyOpen(String),
        /// No document with this URI is open.
        NotFound(String),
        /// The workspace is at capacity.
        LimitReached,
    }

    impl std::fmt::Display for WorkspaceError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                WorkspaceError::AlreadyOpen(uri) => write!(f, "document already open: {uri}"),
                WorkspaceError::NotFound(uri) => write!(f, "document not open: {uri}"),
                WorkspaceError::LimitReached => write!(f, "workspace document limit reached"),
            }
        }
    }

    impl std::error::Error for WorkspaceError {}

    /// Tracks documents opened in the editor.
    #[derive(Default)]
    pub struct Workspace {
        documents: HashMap<String, TextDocument>,
    }

    impl Workspace {
        pub fn new() -> Self {
            Self::default()
        }

        /// Opens a document; fails if the URI is already open or at capacity.
        pub fn open_text_document(&mut self, doc: TextDocument) -> Result<(), WorkspaceError> {
            let uri = doc.uri().to_string();
            if self.documents.contains_key(&uri) {
                return Err(WorkspaceError::AlreadyOpen(uri));
            }
            if self.documents.len() >= MAX_OPEN_DOCUMENTS {
                return Err(WorkspaceError::LimitReached);
            }
            self.documents.insert(uri, doc);
            Ok(())
        }

        /// Looks up an open document by URI.
        pub fn document(&self, uri: &str) -> Result<&TextDocument, WorkspaceError> {
            self.documents
                .get(uri)
                .ok_or_else(|| WorkspaceError::NotFound(uri.to_string()))
        }

        /// Closes a document by URI.
        pub fn close(&mut self, uri: &str) -> Result<TextDocument, WorkspaceError> {
            self.documents
                .remove(uri)
                .ok_or_else(|| WorkspaceError::NotFound(uri.to_string()))
        }

        /// All open documents, ordered by URI for determinism.
        pub fn documents(&self) -> Vec<&TextDocument> {
            let mut uris: Vec<&str> = self.documents.keys().map(String::as_str).collect();
            uris.sort_unstable();
            uris.iter().map(|uri| &self.documents[*uri]).collect()
        }

        pub fn len(&self) -> usize {
            self.documents.len()
        }

        pub fn is_empty(&self) -> bool {
            self.documents.is_empty()
        }
    }
}

/// `vscode.languages`: language-id registration.
pub mod languages {
    use std::collections::BTreeSet;

    /// Hard cap on registered language ids.
    const MAX_LANGUAGES: usize = 512;

    /// Registry of language identifiers extensions may attach to.
    #[derive(Default)]
    pub struct LanguageRegistry {
        ids: BTreeSet<String>,
    }

    impl LanguageRegistry {
        pub fn new() -> Self {
            Self::default()
        }

        /// Registers a language id; returns `false` if already present.
        pub fn register_language(&mut self, id: impl Into<String>) -> bool {
            let id = id.into();
            if self.ids.contains(&id) || self.ids.len() >= MAX_LANGUAGES {
                return false;
            }
            self.ids.insert(id)
        }

        /// Whether a language id is registered.
        pub fn is_registered(&self, id: &str) -> bool {
            self.ids.contains(id)
        }

        pub fn len(&self) -> usize {
            self.ids.len()
        }

        pub fn is_empty(&self) -> bool {
            self.ids.is_empty()
        }
    }
}

/// `vscode.window`: `window/showMessage`-style events.
pub mod window {
    use std::collections::VecDeque;

    /// Hard cap on retained messages (oldest dropped past this).
    const MAX_EVENTS: usize = 256;

    /// Mirrors `vscode.MessageType`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MessageType {
        Error,
        Warning,
        Info,
        Log,
    }

    /// A captured `window/showMessage` event.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ShowMessageEvent {
        pub message_type: MessageType,
        pub message: String,
    }

    /// Records window-level notifications for the GUI to render.
    #[derive(Default)]
    pub struct Window {
        events: VecDeque<ShowMessageEvent>,
    }

    impl Window {
        pub fn new() -> Self {
            Self::default()
        }

        /// `vscode.window.showErrorMessage/showWarningMessage/showMessage`.
        pub fn show_message(&mut self, message_type: MessageType, message: impl Into<String>) {
            if self.events.len() >= MAX_EVENTS {
                self.events.pop_front();
            }
            self.events.push_back(ShowMessageEvent {
                message_type,
                message: message.into(),
            });
        }

        /// All recorded events, oldest first.
        pub fn events(&self) -> Vec<&ShowMessageEvent> {
            self.events.iter().collect()
        }

        pub fn len(&self) -> usize {
            self.events.len()
        }

        pub fn is_empty(&self) -> bool {
            self.events.is_empty()
        }
    }
}

pub use commands::CommandRegistry;
pub use languages::LanguageRegistry;
pub use window::{MessageType, Window};
pub use workspace::Workspace;

#[cfg(test)]
mod tests {
    use super::commands::CommandRegistry;
    use super::languages::LanguageRegistry;
    use super::window::{MessageType, Window};
    use super::workspace::Workspace;
    use super::TextDocument;

    fn echo_handler() -> super::commands::CommandHandler {
        Box::new(|args| Ok(args.join(",")))
    }

    #[test]
    fn text_document_exposes_adr_surface() {
        let doc = TextDocument::new("file:///main.rs", "rust", "fn main() {}");
        assert_eq!(doc.uri(), "file:///main.rs");
        assert_eq!(doc.language_id(), "rust");
        assert_eq!(doc.version(), 1);
        assert_eq!(doc.text(), "fn main() {}");
    }

    #[test]
    fn doc_set_text_bumps_version() {
        let mut doc = TextDocument::new("file:///a.txt", "plaintext", "one");
        assert!(doc.set_text("two").is_ok());
        assert_eq!(doc.version(), 2);
        assert_eq!(doc.text(), "two");
    }

    #[test]
    fn commands_register_and_execute() {
        let mut registry = CommandRegistry::new();
        assert!(registry.is_empty());
        registry
            .register("ocelot.echo", echo_handler())
            .expect("register");

        let duplicate = registry.register("ocelot.echo", echo_handler());
        assert!(duplicate.is_err());

        let args = vec!["a".to_string(), "b".to_string()];
        assert_eq!(
            registry.execute("ocelot.echo", &args).expect("execute"),
            "a,b"
        );
        assert_eq!(registry.len(), 1);
        assert!(registry.execute("ocelot.missing", &[]).is_err());
    }

    #[test]
    fn workspace_tracks_open_documents() {
        let mut ws = Workspace::new();
        ws.open_text_document(TextDocument::new("file:///a", "plaintext", "A"))
            .expect("open a");
        assert!(ws
            .open_text_document(TextDocument::new("file:///a", "plaintext", "x"))
            .is_err());

        ws.open_text_document(TextDocument::new("file:///b", "plaintext", "B"))
            .expect("open b");
        assert_eq!(ws.len(), 2);

        let uris: Vec<&str> = ws.documents().iter().map(|d| d.uri()).collect();
        assert_eq!(uris, ["file:///a", "file:///b"]);

        assert_eq!(ws.document("file:///b").expect("lookup").text(), "B");
        ws.close("file:///a").expect("close");
        assert!(ws.document("file:///a").is_err());
        assert!(ws.close("file:///a").is_err());
    }

    #[test]
    fn languages_registers_ids_once() {
        let mut langs = LanguageRegistry::new();
        assert!(langs.register_language("rust"));
        assert!(
            !langs.register_language("rust"),
            "re-registration must be a no-op"
        );
        assert!(langs.is_registered("rust"));
        assert!(!langs.is_registered("go"));
        assert_eq!(langs.len(), 1);
    }

    #[test]
    fn window_records_show_message_events() {
        let mut window = Window::new();
        assert!(window.is_empty());
        window.show_message(MessageType::Error, "boom");
        window.show_message(MessageType::Info, "hello");

        let events = window.events();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].message_type, MessageType::Error);
        assert_eq!(events[0].message, "boom");
        assert_eq!(events[1].message_type, MessageType::Info);
    }

    #[test]
    fn window_event_buffer_stays_bounded() {
        let mut window = Window::new();
        for i in 0..512 {
            window.show_message(MessageType::Log, format!("msg {i}"));
        }
        assert_eq!(window.len(), 256, "buffer must not grow without bound");
        assert_eq!(window.events().first().expect("oldest").message, "msg 256");
    }
}
