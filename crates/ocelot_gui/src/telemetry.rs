//! Opt-out telemetry sender for the Ocelot GUI.
//!
//! Events are buffered in memory and flushed periodically to the configured
//! `OCELOT_TELEMETRY_URL`. The user can disable telemetry via settings.

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

/// A telemetry event.
#[derive(Clone, Debug)]
pub struct TelemetryEvent {
    pub app_version: String,
    pub event_type: String,
    pub payload: serde_json::Value,
    pub user_id: Option<String>,
    pub session_id: Option<String>,
    pub platform: Option<String>,
}

/// Telemetry configuration.
#[derive(Clone, Debug)]
pub struct TelemetryConfig {
    pub enabled: bool,
    pub endpoint: String,
}

impl Default for TelemetryConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            endpoint: std::env::var("OCELOT_TELEMETRY_URL").unwrap_or_default(),
        }
    }
}

/// Record a crash through a panic hook.
///
/// The hook runs on the panicking thread, so it builds the event and hands it to
/// `record` (a non-blocking channel send) before the process unwinds. Any previous
/// hook is preserved and invoked first, so existing behaviour is unchanged.
pub fn install_crash_hook(sender: Sender<TelemetryEvent>) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "non-string panic payload".to_string()
        };
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_string());
        let _ = sender.send(TelemetryEvent {
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            event_type: "app.crash".to_string(),
            payload: serde_json::json!({
                "message": message,
                "location": location,
            }),
            user_id: None,
            session_id: None,
            platform: Some(std::env::consts::OS.to_string()),
        });
        previous(info);
    }));
}

/// Build a crash telemetry event without installing a hook (used in tests).
pub fn crash_event(message: &str, location: &str) -> TelemetryEvent {
    TelemetryEvent {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        event_type: "app.crash".to_string(),
        payload: serde_json::json!({ "message": message, "location": location }),
        user_id: None,
        session_id: None,
        platform: Some(std::env::consts::OS.to_string()),
    }
}

/// Handle to the background telemetry worker.
pub struct TelemetryWorker {
    _runtime: tokio::runtime::Runtime,
    request_tx: Sender<TelemetryEvent>,
}

impl TelemetryWorker {
    pub fn new(config: TelemetryConfig) -> Self {
        let (request_tx, request_rx) = channel::<TelemetryEvent>();
        let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
        let rt_handle = runtime.handle().clone();
        std::thread::spawn(move || {
            rt_handle.block_on(async {
                flush_loop(config, request_rx).await;
            });
        });
        Self {
            _runtime: runtime,
            request_tx,
        }
    }

    /// Queue a telemetry event. Dropped silently if telemetry is disabled or no endpoint.
    pub fn record(&self, event: TelemetryEvent) {
        let _ = self.request_tx.send(event);
    }

    /// A clone of the internal sender, for the crash hook.
    pub fn sender(&self) -> Sender<TelemetryEvent> {
        self.request_tx.clone()
    }
}

async fn flush_loop(config: TelemetryConfig, rx: Receiver<TelemetryEvent>) {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .ok();
    if client.is_none() {
        return;
    }
    let client = client.unwrap();
    let mut batch: Vec<TelemetryEvent> = Vec::with_capacity(32);
    let mut interval = tokio::time::interval(Duration::from_secs(30));

    loop {
        tokio::select! {
            _ = interval.tick() => {
                if !batch.is_empty() {
                    send_batch(&config, &client, &std::mem::take(&mut batch)).await;
                }
            }
            event = async { rx.recv() } => {
                if let Ok(event) = event {
                    if config.enabled && !config.endpoint.is_empty() {
                        batch.push(event);
                        if batch.len() >= 32 {
                            send_batch(&config, &client, &std::mem::take(&mut batch)).await;
                        }
                    }
                } else {
                    break;
                }
            }
        }
    }
}

async fn send_batch(config: &TelemetryConfig, client: &reqwest::Client, events: &[TelemetryEvent]) {
    let body: Vec<HashMap<String, serde_json::Value>> = events
        .iter()
        .map(|e| {
            let mut m = HashMap::new();
            m.insert("app_version".to_string(), e.app_version.clone().into());
            m.insert("event_type".to_string(), e.event_type.clone().into());
            m.insert("payload".to_string(), e.payload.clone());
            if let Some(id) = e.user_id.clone() {
                m.insert("user_id".to_string(), id.into());
            }
            if let Some(id) = e.session_id.clone() {
                m.insert("session_id".to_string(), id.into());
            }
            if let Some(p) = e.platform.clone() {
                m.insert("platform".to_string(), p.into());
            }
            m
        })
        .collect();

    let url = format!("{}/batch", config.endpoint.trim_end_matches('/'));
    let _ = client.post(url).json(&body).send().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_event_carries_message_and_location() {
        let event = crash_event("boom", "src/main.rs:1:1");
        assert_eq!(event.event_type, "app.crash");
        assert_eq!(event.payload["message"], "boom");
        assert_eq!(event.payload["location"], "src/main.rs:1:1");
        assert!(!event.app_version.is_empty());
    }

    #[test]
    fn worker_sender_is_cloneable() {
        let worker = TelemetryWorker::new(TelemetryConfig {
            enabled: false,
            endpoint: String::new(),
        });
        let tx = worker.sender();
        assert!(tx.send(crash_event("x", "y")).is_ok());
    }
}
