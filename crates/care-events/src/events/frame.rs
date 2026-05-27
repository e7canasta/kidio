use serde::{Deserialize, Serialize};

/// Lightweight event emitted for every frame processed by the engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrameEvent {
    pub stream_id: String,
    pub seq: u64,
    pub pts_us: i64,
    pub wall_clock_ns: u64,
    pub is_keyframe: bool,
    pub size_bytes: usize,
    pub mode: String,
}
