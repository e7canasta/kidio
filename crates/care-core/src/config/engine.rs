use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EngineConfig {
    #[serde(default)]
    pub stream: Option<String>,

    #[serde(default)]
    pub serve: Option<String>,

    #[serde(default)]
    pub events: Option<String>,

    #[serde(default)]
    pub logging: Option<String>,
}
