use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CodecConfig {
    #[serde(default = "default_width")]
    pub width: u32,

    #[serde(default = "default_height")]
    pub height: u32,

    #[serde(default = "default_fps")]
    pub fps: u32,

    #[serde(default = "default_bitrate")]
    pub bitrate: u32,

    #[serde(default = "default_gop_size")]
    pub gop_size: u32,

    #[serde(default = "default_preset")]
    pub preset: String,
}

fn default_width() -> u32 {
    1280
}
fn default_height() -> u32 {
    720
}
fn default_fps() -> u32 {
    6
}
fn default_bitrate() -> u32 {
    2_000_000
}
fn default_gop_size() -> u32 {
    3
}
fn default_preset() -> String {
    "ultrafast".into()
}

impl Default for CodecConfig {
    fn default() -> Self {
        Self {
            width: default_width(),
            height: default_height(),
            fps: default_fps(),
            bitrate: default_bitrate(),
            gop_size: default_gop_size(),
            preset: default_preset(),
        }
    }
}
