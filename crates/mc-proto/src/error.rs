use thiserror::Error;

/// Errors that can occur during Minecraft protocol operations.
#[derive(Error, Debug)]
pub enum Error {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Protocol error: {0}")]
    Protocol(String),
    #[error("Invalid VarInt")]
    InvalidVarInt,
    #[error("Connection timeout")]
    Timeout,
    #[error("Unexpected packet id 0x{0:X}")]
    UnexpectedPacket(u8),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Protocol version constants.
pub const PROTOCOL_1_7_2: i32 = 4;
pub const PROTOCOL_1_7_6: i32 = 5;
pub const PROTOCOL_1_8: i32 = 47;
pub const PROTOCOL_1_9: i32 = 107;
pub const PROTOCOL_1_12: i32 = 335;
pub const PROTOCOL_1_13: i32 = 393;
pub const PROTOCOL_1_14: i32 = 477;
pub const PROTOCOL_1_15: i32 = 573;
pub const PROTOCOL_1_16: i32 = 735;
pub const PROTOCOL_1_17: i32 = 755;
pub const PROTOCOL_1_18: i32 = 757;
pub const PROTOCOL_1_19: i32 = 759;
pub const PROTOCOL_1_20: i32 = 763;
pub const PROTOCOL_1_20_5: i32 = 770;
pub const PROTOCOL_1_21: i32 = 767;
pub const PROTOCOL_1_21_4: i32 = 769;
pub const PROTOCOL_1_21_5: i32 = 770;
pub const PROTOCOL_26_1: i32 = 775;
pub const PROTOCOL_26_2: i32 = 776;

/// Guess the best protocol version for a given Minecraft version string.
pub fn guess_protocol(version: &str) -> i32 {
    // Strip leading modifiers like "Paper ", "Velocity ", etc.
    let cleaned = version
        .split(' ')
        .next_back()
        .unwrap_or(version)
        .split('-')
        .next()
        .unwrap_or(version);
    let parts: Vec<&str> = cleaned.split('.').collect();
    if parts.len() < 2 {
        return PROTOCOL_1_21;
    }
    let major: i32 = parts[0].parse().unwrap_or(1);
    let minor: i32 = parts[1].parse().unwrap_or(21);
    let patch: i32 = parts.get(2).and_then(|p| p.parse().ok()).unwrap_or(0);

    // If we couldn't parse as semver, try the raw number format (e.g. "26.2")
    if major >= 26 {
        return match (major, minor, patch) {
            (26, 2, _) => PROTOCOL_26_2,
            (26, 1, _) => PROTOCOL_26_1,
            _ => PROTOCOL_26_1,
        };
    }

    match (major, minor, patch) {
        (1, 21, 5..) => PROTOCOL_1_21_5,
        (1, 21, 4) => PROTOCOL_1_21_4,
        (1, 21, _) => PROTOCOL_1_21,
        (1, 20, _) => PROTOCOL_1_20,
        (1, 19, _) => PROTOCOL_1_19,
        (1, 18, _) => PROTOCOL_1_18,
        (1, 17, _) => PROTOCOL_1_17,
        (1, 16, _) => PROTOCOL_1_16,
        (1, 15, _) => PROTOCOL_1_15,
        (1, 14, _) => PROTOCOL_1_14,
        (1, 13, _) => PROTOCOL_1_13,
        (1, 12, _) => PROTOCOL_1_12,
        (1, 9..=11, _) => PROTOCOL_1_9,
        (1, 8, _) => PROTOCOL_1_8,
        _ => PROTOCOL_1_21,
    }
}
