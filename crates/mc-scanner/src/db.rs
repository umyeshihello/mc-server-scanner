use serde::{Deserialize, Serialize};
use sqlx::PgPool;

/// A discovered Minecraft server.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Server {
    pub id: i64,
    pub ip: String,
    pub port: i32,
    pub version_name: Option<String>,
    pub protocol: Option<i32>,
    pub motd: Option<String>,
    pub icon: Option<String>,
    pub players_online: Option<i32>,
    pub players_max: Option<i32>,
    pub latency_ms: Option<f64>,
    pub first_seen: chrono::DateTime<chrono::Utc>,
    pub last_seen: chrono::DateTime<chrono::Utc>,
}

/// A historical scan snapshot for a server.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ScanHistory {
    pub id: i64,
    pub server_id: i64,
    pub version_name: Option<String>,
    pub motd: Option<String>,
    pub icon: Option<String>,
    pub players_online: Option<i32>,
    pub players_max: Option<i32>,
    pub latency_ms: Option<f64>,
    pub scanned_at: chrono::DateTime<chrono::Utc>,
}

/// A player sample from a status response.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct PlayerSample {
    pub id: i64,
    pub server_id: i64,
    pub player_name: String,
    pub player_uuid: String,
    pub scanned_at: chrono::DateTime<chrono::Utc>,
}

// ── API response types ──

#[derive(Debug, Serialize)]
pub struct ServerListResponse {
    pub servers: Vec<Server>,
    pub total: i64,
    pub page: i64,
    pub total_pages: i64,
}

#[derive(Debug, Serialize)]
pub struct ServerDetailResponse {
    pub server: Server,
    pub history: Vec<ScanHistory>,
    pub players: Vec<PlayerSample>,
}

#[derive(Debug, Serialize)]
pub struct ScanStatusResponse {
    pub is_running: bool,
    pub scan_rate: u32,
    pub servers_scanned: u64,
    pub discovered: u64,
}

#[derive(Debug, Deserialize)]
pub struct CommandRequest {
    pub command: String,
}

#[derive(Debug, Deserialize)]
pub struct RefreshRequest {
    pub ip: String,
}

// ── DB queries ──

pub async fn list_servers(
    pool: &PgPool,
    search: Option<&str>,
    sort: &str,
    dir: &str,
    page: i64,
    page_size: i64,
) -> Result<ServerListResponse, sqlx::Error> {
    let offset = (page - 1) * page_size;
    let order_dir = if dir == "asc" { "ASC" } else { "DESC" };
    let order_col = match sort {
        "ip" => "ip",
        "version_name" => "version_name",
        "players_online" => "players_online",
        "latency_ms" => "latency_ms",
        "last_seen" => "last_seen",
        _ => "last_seen",
    };

    let (where_clause, search_param) = if let Some(q) = search {
        let pattern = format!("%{q}%");
        (
            format!("WHERE ip::text ILIKE $1 OR version_name ILIKE $1 OR motd ILIKE $1"),
            Some(pattern),
        )
    } else {
        ("".to_string(), None)
    };

    let count: (i64,) = if let Some(ref param) = search_param {
        sqlx::query_as(&format!("SELECT COUNT(*) FROM servers {where_clause}"))
            .bind(param)
            .fetch_one(pool)
            .await?
    } else {
        sqlx::query_as("SELECT COUNT(*) FROM servers")
            .fetch_one(pool)
            .await?
    };

    let total_pages = (count.0 as f64 / page_size as f64).ceil() as i64;

    let query_str = if search_param.is_some() {
        format!(
            "SELECT id, host(ip) AS ip, port, version_name, protocol, motd, icon, players_online, players_max, latency_ms, first_seen, last_seen FROM servers {where_clause} ORDER BY {order_col} {order_dir} LIMIT $2 OFFSET $3"
        )
    } else {
        format!(
            "SELECT id, host(ip) AS ip, port, version_name, protocol, motd, icon, players_online, players_max, latency_ms, first_seen, last_seen FROM servers ORDER BY {order_col} {order_dir} LIMIT $1 OFFSET $2"
        )
    };

    let servers = if let Some(ref param) = search_param {
        sqlx::query_as::<_, Server>(&query_str)
            .bind(param)
            .bind(page_size)
            .bind(offset)
            .fetch_all(pool)
            .await?
    } else {
        sqlx::query_as::<_, Server>(&query_str)
            .bind(page_size)
            .bind(offset)
            .fetch_all(pool)
            .await?
    };

    Ok(ServerListResponse {
        servers,
        total: count.0,
        page,
        total_pages,
    })
}

pub async fn get_server(
    pool: &PgPool,
    ip: &str,
) -> Result<Option<Server>, sqlx::Error> {
    sqlx::query_as::<_, Server>("SELECT id, host(ip) AS ip, port, version_name, protocol, motd, icon, players_online, players_max, latency_ms, first_seen, last_seen FROM servers WHERE ip = $1::inet")
        .bind(ip)
        .fetch_optional(pool)
        .await
}

pub async fn get_server_history(
    pool: &PgPool,
    server_id: i64,
) -> Result<Vec<ScanHistory>, sqlx::Error> {
    sqlx::query_as::<_, ScanHistory>(
        "SELECT * FROM scan_history WHERE server_id = $1 ORDER BY scanned_at DESC LIMIT 50",
    )
    .bind(server_id)
    .fetch_all(pool)
    .await
}

pub async fn get_server_players(
    pool: &PgPool,
    server_id: i64,
) -> Result<Vec<PlayerSample>, sqlx::Error> {
    sqlx::query_as::<_, PlayerSample>(
        "SELECT * FROM player_samples WHERE server_id = $1 AND scanned_at = (
            SELECT scanned_at FROM player_samples WHERE server_id = $1 ORDER BY scanned_at DESC LIMIT 1
        ) ORDER BY player_name",
    )
    .bind(server_id)
    .fetch_all(pool)
    .await
}

pub async fn get_scan_players(
    pool: &PgPool,
    server_id: i64,
    scanned_at: &str,
) -> Result<Vec<PlayerSample>, sqlx::Error> {
    sqlx::query_as::<_, PlayerSample>(
        "SELECT * FROM player_samples WHERE server_id = $1 AND scanned_at BETWEEN $2::timestamptz - interval '2 seconds' AND $2::timestamptz + interval '2 seconds' ORDER BY player_name",
    )
    .bind(server_id)
    .bind(scanned_at)
    .fetch_all(pool)
    .await
}
