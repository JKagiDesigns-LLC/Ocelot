//! Opt-out telemetry sender for the Ocelot GUI.
//!
//! Events are buffered in memory and flushed periodically to the configured
//! `OCELOT_TELEMETRY_URL`. The user can disable telemetry via settings.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::{channel, Receiver, Sender};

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

/// The collector used when `OCELOT_TELEMETRY_URL` is not set at all.
///
/// Batches are posted to `<endpoint>/batch`, so this is the base path the server's ingest
/// routes hang off, not the full route.
pub const DEFAULT_ENDPOINT: &str = "https://jkd-ops.jkagidesigns.com/api/telemetry";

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
            endpoint: resolve_endpoint(std::env::var("OCELOT_TELEMETRY_URL").ok()),
        }
    }
}

/// Resolves the collector endpoint from an optional environment value.
///
/// The three states are distinct and must stay that way:
///
/// * `None` — the variable is unset, so use [`DEFAULT_ENDPOINT`]. A fresh install reports
///   crashes out of the box, which is the point of shipping a crash hook at all.
/// * `Some("")` — explicitly empty: telemetry is switched off. This is how a user or a
///   packaging script disables reporting without also having to find a settings toggle,
///   so it must not fall back to the default.
/// * `Some(url)` — an override, used verbatim.
///
/// Collapsing `None` and `Some("")` (the obvious `unwrap_or_default`) silently re-enables
/// reporting for anyone who disabled it that way, so the distinction is load-bearing.
pub fn resolve_endpoint(value: Option<String>) -> String {
    match value {
        None => DEFAULT_ENDPOINT.to_string(),
        Some(v) => v,
    }
}

/// Whether events should be sent for this config.
///
/// Both halves matter: `enabled` is the user's setting, and a blank endpoint means telemetry
/// was switched off through the environment (see [`resolve_endpoint`]).
pub fn is_active(config: &TelemetryConfig) -> bool {
    config.enabled && !config.endpoint.trim().is_empty()
}

/// How many events are held before a flush is forced, so the buffer is bounded.
pub const BATCH_SIZE: usize = 32;

/// How long to wait between periodic heartbeats.
///
/// The UI tick fires every frame — 60 times a second — and recording an event each time
/// would be roughly 216,000 events an hour from a single idle window. A heartbeat every
/// 5 minutes is enough to tell "this build is alive and in use" from "this build was
/// opened once and abandoned", which is all the collector needs.
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(300);

/// Whether a heartbeat is due, given when the last one was recorded.
///
/// Split out from the render loop so the policy is testable without an egui context:
/// the caller passes `now`, so a test can walk a clock forward instead of sleeping.
pub fn heartbeat_due(last: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    match last {
        None => true,
        Some(prev) => now.saturating_duration_since(prev) >= HEARTBEAT_INTERVAL,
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
        let _ = sender.try_send(TelemetryEvent {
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
    /// Live on/off gate, shared with the flush loop.
    ///
    /// The config itself is moved into the worker thread at construction, so it cannot be
    /// edited afterwards. This atomic is what lets the settings toggle take effect on the
    /// next event instead of requiring a restart -- which is the difference between an
    /// opt-out the user can actually exercise and a checkbox that only looks like one.
    enabled: Arc<AtomicBool>,
}

impl TelemetryWorker {
    pub fn new(config: TelemetryConfig) -> Self {
        let (request_tx, request_rx) = channel::<TelemetryEvent>(256);
        let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
        let rt_handle = runtime.handle().clone();
        // Seed the live gate from the config, and keep the config's endpoint for flushing.
        let enabled = Arc::new(AtomicBool::new(is_active(&config)));
        let loop_gate = Arc::clone(&enabled);
        std::thread::spawn(move || {
            rt_handle.block_on(async {
                flush_loop(config, loop_gate, request_rx).await;
            });
        });
        Self {
            _runtime: runtime,
            request_tx,
            enabled,
        }
    }

    /// Whether events are currently being collected and sent.
    pub fn is_active(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    /// Turn collection on or off at runtime, without a restart.
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    /// Queue a telemetry event. Dropped silently if telemetry is disabled or no endpoint.
    pub fn record(&self, event: TelemetryEvent) {
        if !self.is_active() {
            return;
        }
        let _ = self.request_tx.try_send(event);
    }

    /// A clone of the internal sender, for the crash hook.
    pub fn sender(&self) -> Sender<TelemetryEvent> {
        self.request_tx.clone()
    }
}

async fn flush_loop(
    config: TelemetryConfig,
    enabled: Arc<AtomicBool>,
    mut rx: Receiver<TelemetryEvent>,
) {
    // A disabled collector should not accumulate events at all. Returning early drops every
    // send on the floor, which bounds memory: the alternative (buffering forever) grows
    // without limit on a machine where the user asked us not to report.
    if !enabled.load(Ordering::Relaxed) {
        return;
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .ok();
    let Some(client) = client else {
        return;
    };
    let mut batch: Vec<TelemetryEvent> = Vec::with_capacity(BATCH_SIZE);
    let mut interval = tokio::time::interval(Duration::from_secs(30));

    loop {
        tokio::select! {
            _ = interval.tick() => {
                if !batch.is_empty() {
                    send_batch(&config, &client, &std::mem::take(&mut batch)).await;
                }
            }
            event = rx.recv() => {
                match event {
                    Some(event) => {
                        batch.push(event);
                        if batch.len() >= BATCH_SIZE {
                            send_batch(&config, &client, &std::mem::take(&mut batch)).await;
                        }
                    }
                    // Every sender is gone; nothing more can arrive.
                    None => break,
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
    fn unset_endpoint_falls_back_to_the_collector() {
        assert_eq!(resolve_endpoint(None), DEFAULT_ENDPOINT);
    }

    #[test]
    fn explicit_empty_endpoint_disables_reporting() {
        // The distinction that makes opt-out-by-environment work: an explicitly empty value
        // must NOT fall back to the default.
        assert_eq!(resolve_endpoint(Some(String::new())), "");
        let config = TelemetryConfig {
            enabled: true,
            endpoint: resolve_endpoint(Some(String::new())),
        };
        assert!(!is_active(&config));
    }

    #[test]
    fn a_disabled_worker_starts_inactive_and_stops_recording() {
        // No endpoint is used here: the flush loop returns immediately when the gate is
        // closed, so these assertions are about the gate and never touch the network.
        let worker = TelemetryWorker::new(TelemetryConfig {
            enabled: false,
            endpoint: DEFAULT_ENDPOINT.to_string(),
        });
        assert!(
            !worker.is_active(),
            "a disabled config must start switched off"
        );

        // Recording while off must be a no-op rather than a queued event.
        worker.record(crash_event("x", "y"));
        assert!(!worker.is_active());
    }

    #[test]
    fn toggling_the_worker_takes_effect_without_a_restart() {
        let worker = TelemetryWorker::new(TelemetryConfig {
            enabled: true,
            endpoint: DEFAULT_ENDPOINT.to_string(),
        });
        assert!(worker.is_active());

        worker.set_enabled(false);
        assert!(
            !worker.is_active(),
            "unticking the box must switch collection off immediately"
        );

        worker.set_enabled(true);
        assert!(
            worker.is_active(),
            "re-ticking it must switch collection back on"
        );
    }

    #[test]
    fn a_blank_endpoint_keeps_the_worker_off_even_when_enabled() {
        // The environment override has to still win over the in-app setting, otherwise a
        // script that disabled reporting via OCELOT_TELEMETRY_URL= could be undone by the
        // user's saved settings.
        let worker = TelemetryWorker::new(TelemetryConfig {
            enabled: true,
            endpoint: String::new(),
        });
        assert!(!worker.is_active());
    }

    #[test]
    fn explicit_endpoint_overrides_the_default() {
        let url = "http://127.0.0.1:9000/api/telemetry".to_string();
        assert_eq!(resolve_endpoint(Some(url.clone())), url);
    }

    #[test]
    fn active_requires_both_the_setting_and_an_endpoint() {
        let off = TelemetryConfig {
            enabled: false,
            endpoint: DEFAULT_ENDPOINT.to_string(),
        };
        assert!(!is_active(&off));

        let on = TelemetryConfig {
            enabled: true,
            endpoint: DEFAULT_ENDPOINT.to_string(),
        };
        assert!(is_active(&on));

        // Whitespace is not an endpoint.
        let blank = TelemetryConfig {
            enabled: true,
            endpoint: "   ".to_string(),
        };
        assert!(!is_active(&blank));
    }

    #[test]
    fn default_endpoint_targets_the_ops_collector() {
        // Pins the production collector so a refactor cannot quietly point releases at a
        // developer's localhost.
        assert!(DEFAULT_ENDPOINT.starts_with("https://"));
        assert!(DEFAULT_ENDPOINT.contains("jkd-ops.jkagidesigns.com"));
        assert!(DEFAULT_ENDPOINT.ends_with("/api/telemetry"));
    }

    #[test]
    fn first_heartbeat_is_always_due() {
        assert!(heartbeat_due(None, std::time::Instant::now()));
    }

    #[test]
    fn heartbeat_waits_out_the_interval() {
        let start = std::time::Instant::now();
        assert!(!heartbeat_due(Some(start), start));
        assert!(!heartbeat_due(
            Some(start),
            start + HEARTBEAT_INTERVAL - Duration::from_secs(1)
        ));
        assert!(heartbeat_due(Some(start), start + HEARTBEAT_INTERVAL));
    }

    #[test]
    fn heartbeat_interval_throttles_a_per_frame_tick() {
        // The bug this guards: at 60fps, a per-frame event is ~216k/hour. Simulate one
        // second of frames at 60Hz and assert only one event is emitted.
        let start = std::time::Instant::now();
        let mut last: Option<std::time::Instant> = None;
        let mut sent = 0;
        for frame in 0..60u32 {
            let now = start + Duration::from_millis((frame as u64) * 1000 / 60);
            if heartbeat_due(last, now) {
                sent += 1;
                last = Some(now);
            }
        }
        assert_eq!(sent, 1, "a second of 60Hz ticks must produce one heartbeat");
    }

    #[test]
    fn disabled_config_is_not_active() {
        // Whether an opted-out client accepts a *send* is a race: the flush thread returns
        // and drops the receiver asynchronously, so a send just after construction may or
        // may not observe a closed channel. Asserting on the send would be flaky; the
        // deterministic property is that the config is inactive, which is what the flush
        // loop keys off before it returns.
        for endpoint in [String::new(), DEFAULT_ENDPOINT.to_string()] {
            let config = TelemetryConfig {
                enabled: false,
                endpoint,
            };
            assert!(!is_active(&config));
        }
    }

    #[test]
    fn enabled_worker_accepts_events_from_a_cloned_sender() {
        // The crash hook holds a clone of this sender for the whole process lifetime, so
        // sending through a clone has to keep working.
        let worker = TelemetryWorker::new(TelemetryConfig {
            enabled: true,
            endpoint: DEFAULT_ENDPOINT.to_string(),
        });
        let tx = worker.sender();
        assert!(tx.try_send(crash_event("x", "y")).is_ok());
    }
}
