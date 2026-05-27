use serde::{Deserialize, Serialize};

use super::{CodecConfig, ModelConfig, ServeConfig};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StreamMode {
    #[default]
    Passthrough,
    Processing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamConfig {
    pub url: String,

    pub stream_id: String,

    #[serde(default)]
    pub mode: StreamMode,

    #[serde(default)]
    pub codec: CodecConfig,

    #[serde(default)]
    pub serve: ServeConfig,

    pub model: Option<ModelConfig>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deserialize_stream_config() {
        let toml_str = r#"
url = "rtsp://192.168.1.100:554/stream"
stream_id = "entrance"
mode = "passthrough"

[codec]
width = 1920
height = 1080
fps = 15

[serve]
rtsp_port = 8555
"#;
        let config: StreamConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(config.url, "rtsp://192.168.1.100:554/stream");
        assert_eq!(config.stream_id, "entrance");
        assert_eq!(config.mode, StreamMode::Passthrough);
        assert_eq!(config.codec.width, 1920);
        assert_eq!(config.codec.height, 1080);
        assert_eq!(config.codec.fps, 15);
        assert_eq!(config.codec.bitrate, 2_000_000);
        assert_eq!(config.serve.rtsp_port, 8555);
        assert_eq!(config.serve.rtmp_port, 1935);
        assert!(config.model.is_none());
    }
}
