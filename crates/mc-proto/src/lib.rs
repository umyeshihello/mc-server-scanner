use serde::{Deserialize, Serialize};

/// The full status response from a Minecraft server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusResponse {
    pub version: VersionInfo,
    pub players: PlayersInfo,
    pub description: serde_json::Value,
    #[serde(default)]
    pub favicon: Option<String>,
    #[serde(default)]
    pub enforces_secure_chat: Option<bool>,
    #[serde(default)]
    pub forge_data: Option<ForgeData>,
    /// Raw latency in milliseconds as measured by the probe.
    #[serde(skip)]
    pub latency_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionInfo {
    pub name: String,
    pub protocol: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayersInfo {
    pub max: i32,
    pub online: i32,
    #[serde(default)]
    pub sample: Option<Vec<PlayerSample>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerSample {
    pub name: String,
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForgeData {
    pub channels: Option<Vec<String>>,
    pub mods: Option<Vec<serde_json::Value>>,
    pub fml_network_version: Option<i32>,
}

/// Minecraft packet reader/writer for VarInt-prefixed packets.
pub mod codec;
/// Error types.
pub mod error;
/// Async probe implementation.
pub mod probe;
