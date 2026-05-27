use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    pub path: String,

    #[serde(default = "default_threshold")]
    pub threshold: f32,

    #[serde(default)]
    pub labels_file: Option<String>,

    #[serde(default = "default_input_size")]
    pub input_width: u32,

    #[serde(default = "default_input_size")]
    pub input_height: u32,
}

fn default_threshold() -> f32 {
    0.5
}
fn default_input_size() -> u32 {
    640
}
