use serde::{Deserialize, Serialize};

/// Detection result from inference (stub for Sprint 5).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Detection {
    pub class_id: u32,
    pub class_name: String,
    pub confidence: f32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Inference event carrying detections for a specific frame (stub for Sprint 5).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceEvent {
    pub stream_id: String,
    pub frame_seq: u64,
    pub detections: Vec<Detection>,
    pub inference_latency_ms: f64,
}
