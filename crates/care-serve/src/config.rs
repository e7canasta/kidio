/// Configuration for the embedded streaming servers.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// RTMP port. Default: 1935.
    pub rtmp_port: u16,
    /// RTSP port. Default: 8554.
    pub rtsp_port: u16,
    /// RTSP stream path. Default: "/care".
    pub rtsp_path: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            rtmp_port: 1935,
            rtsp_port: 8554,
            rtsp_path: "/care".into(),
        }
    }
}
