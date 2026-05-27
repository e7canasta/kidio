use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServeConfig {
    #[serde(default = "default_rtmp_port")]
    pub rtmp_port: u16,

    #[serde(default = "default_rtsp_port")]
    pub rtsp_port: u16,

    #[serde(default = "default_rtsp_path")]
    pub rtsp_path: String,

    #[serde(default)]
    pub webrtc_port: Option<u16>,

    #[serde(default)]
    pub http_flv_port: Option<u16>,

    #[serde(default)]
    pub hls_enabled: bool,
}

fn default_rtmp_port() -> u16 {
    1935
}
fn default_rtsp_port() -> u16 {
    8554
}
fn default_rtsp_path() -> String {
    "/care".into()
}

impl Default for ServeConfig {
    fn default() -> Self {
        Self {
            rtmp_port: default_rtmp_port(),
            rtsp_port: default_rtsp_port(),
            rtsp_path: default_rtsp_path(),
            webrtc_port: None,
            http_flv_port: None,
            hls_enabled: false,
        }
    }
}
