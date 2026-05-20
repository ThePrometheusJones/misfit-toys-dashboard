use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabConfig {
    #[serde(default = "default_poll_interval")]
    pub poll_interval_secs: u64,
    #[serde(default = "default_ssh_timeout")]
    pub ssh_timeout_secs: u64,
    pub nodes: Vec<NodeConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeConfig {
    pub id: String,
    pub name: String,
    pub host: String,
    pub user: String,
    #[serde(default = "default_ssh_port")]
    pub port: u16,
    pub role: String,
    pub tailscale_ip: Option<String>,
    #[serde(default)]
    pub services: Vec<String>,
    #[serde(default)]
    pub has_gpu: bool,
    #[serde(default)]
    pub has_battery: bool,
    #[serde(default)]
    pub is_macos: bool,
    #[serde(default)]
    pub ollama_port: Option<u16>,
}

fn default_poll_interval() -> u64 {
    30
}

fn default_ssh_timeout() -> u64 {
    5
}

fn default_ssh_port() -> u16 {
    22
}

pub fn load_config(path: &str) -> anyhow::Result<LabConfig> {
    let content = std::fs::read_to_string(path)?;
    let config: LabConfig = toml::from_str(&content)?;
    Ok(config)
}
