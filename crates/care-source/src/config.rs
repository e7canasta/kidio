use std::time::Duration;

#[derive(Debug, Clone)]
pub struct SourceConfig {
    pub url: String,
    pub connect_timeout: Duration,
    pub frame_timeout: Duration,
}

impl Default for SourceConfig {
    fn default() -> Self {
        Self {
            url: String::new(),
            connect_timeout: Duration::from_secs(10),
            frame_timeout: Duration::from_secs(5),
        }
    }
}

impl SourceConfig {
    pub fn new(url: &str) -> Self {
        Self {
            url: url.to_string(),
            ..Default::default()
        }
    }

    pub fn with_timeouts(url: &str, connect_secs: u64, frame_secs: u64) -> Self {
        Self {
            url: url.to_string(),
            connect_timeout: Duration::from_secs(connect_secs),
            frame_timeout: Duration::from_secs(frame_secs),
        }
    }
}
