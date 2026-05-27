use serde::{Deserialize, Serialize};

/// Periodic health event with stream statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthEvent {
    pub stream_id: String,
    pub fps: f64,
    pub frames_total: u64,
    pub source_connected: bool,
    pub uptime_secs: u64,
}
