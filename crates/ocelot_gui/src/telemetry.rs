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
