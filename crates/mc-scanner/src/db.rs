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
    /// True when the last 3 recorded probes all failed (presumed offline).
    #[serde(default)]
    pub dead: bool,
}

/// A historical scan snapshot for a server.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ScanHistory {
    pub id: i64,
    pub server_id: i64,
    pub version_name: Option<String>,
    pub motd: Option<String>,
    pub success: bool,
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

// ── DB queries ──

pub async fn list_servers(
    pool: &PgPool,
    search: Option<&str>,
    sort: &str,
    dir: &str,
    page: i64,
    page_size: i64,
) -> Result<ServerListResponse, sqlx::Error> {
    // Extra filters: within_minutes, version, players_min, players_max are
    // threaded through via a thread-local style approach is messy; instead we
    // take them as explicit params.
    list_servers_filtered(
        pool,
        ServerFilters {
            search: search.map(String::from),
            within_minutes: None,
            version: None,
            players_min: None,
            players_max: None,
            status: None,
        },
        sort,
        dir,
        page,
        page_size,
    )
    .await
}

/// Filters for the server list endpoint.
#[derive(Debug, Default, Clone)]
pub struct ServerFilters {
    pub search: Option<String>,
    /// Only servers with last_seen within this many minutes.
    pub within_minutes: Option<i64>,
    /// Exact version_name match (case-insensitive).
    pub version: Option<String>,
    /// players_online >= this value.
    pub players_min: Option<i32>,
    /// players_online <= this value.
    pub players_max: Option<i32>,
    /// "alive" / "dead" / None (either) based on the last-3-probes dead flag.
    pub status: Option<String>,
}

pub async fn list_servers_filtered(
    pool: &PgPool,
    filters: ServerFilters,
    sort: &str,
    dir: &str,
    page: i64,
    page_size: i64,
) -> Result<ServerListResponse, sqlx::Error> {
    let offset = (page - 1) * page_size;
    let order_dir = if dir == "asc" { "ASC" } else { "DESC" };
    let order_col = match sort {
        // servers.ip (not the bare alias): the target list aliases host(ip) AS ip,
        // and ORDER BY would otherwise resolve to that text alias instead of the
        // inet column, making idx_servers_ip unusable.
        "ip" => "servers.ip",
        "port" => "port",
        "version_name" => "version_name",
        "protocol" => "protocol",
        "players_online" => "players_online",
        "players_max" => "players_max",
        "latency_ms" => "latency_ms",
        "first_seen" => "first_seen",
        "last_seen" => "last_seen",
        _ => "last_seen",
    };

    let search_pat = filters.search.as_ref().map(|q| format!("%{q}%"));
    let version_pat = filters.version.as_ref().map(|v| format!("%{v}%"));

    // True when the last 3 recorded probes all failed (>=3 rows, none succeeded).
    const DEAD_SQL: &str = "((SELECT count(*) FROM scan_history h2 WHERE h2.server_id = servers.id) >= 3 \
        AND NOT EXISTS (SELECT 1 FROM (SELECT success FROM scan_history h3 \
        WHERE h3.server_id = servers.id ORDER BY h3.scanned_at DESC LIMIT 3) t WHERE t.success))";

    // Build the WHERE clause dynamically — only clauses for active filters.
    // With no filters there is no WHERE at all, so ORDER BY always uses an
    // index. (The old fixed `$N IS NULL OR ...` pattern made the planner bail
    // on every index and seq-scan the 525MB icon-heavy table: ~9s cold.)
    let mut clauses: Vec<String> = Vec::new();
    let mut n: usize = 1;
    if filters.search.is_some() {
        clauses.push(format!("(ip::text ILIKE ${n} OR version_name ILIKE ${n} OR motd ILIKE ${n})"));
        n += 1;
    }
    if filters.within_minutes.is_some() {
        clauses.push(format!("(last_seen >= NOW() - make_interval(mins => ${n}::int))"));
        n += 1;
    }
    if filters.version.is_some() {
        clauses.push(format!("(version_name ILIKE ${n})"));
        n += 1;
    }
    if filters.players_min.is_some() {
        clauses.push(format!("(players_online >= ${n})"));
        n += 1;
    }
    if filters.players_max.is_some() {
        clauses.push(format!("(players_online <= ${n})"));
        n += 1;
    }
    if filters.status.is_some() {
        clauses.push(format!("((${n} = 'dead' AND {DEAD_SQL}) OR (${n} = 'alive' AND NOT {DEAD_SQL}))"));
        n += 1;
    }
    let where_clause = if clauses.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", clauses.join(" AND "))
    };
    let n_off = n + 1;

    let count_query = format!("SELECT COUNT(*) FROM servers {where_clause}");
    let mut count_q = sqlx::query_as::<_, (i64,)>(&count_query);
    if let Some(sp) = search_pat.as_ref() { count_q = count_q.bind(sp); }
    if filters.within_minutes.is_some() { count_q = count_q.bind(filters.within_minutes.clone()); }
    if let Some(vp) = version_pat.as_ref() { count_q = count_q.bind(vp); }
    if filters.players_min.is_some() { count_q = count_q.bind(filters.players_min.clone()); }
    if filters.players_max.is_some() { count_q = count_q.bind(filters.players_max.clone()); }
    if filters.status.is_some() { count_q = count_q.bind(filters.status.clone()); }
    let count: (i64,) = count_q.fetch_one(pool).await?;
    let total_pages = (count.0 as f64 / page_size as f64).ceil() as i64;

    let query_str = format!(
        "SELECT id, host(ip) AS ip, port, version_name, protocol, motd, \
         CASE WHEN icon IS NOT NULL THEN 'data:image/png;base64,' || encode(icon, 'base64') END AS icon, \
         players_online, players_max, latency_ms, first_seen, last_seen, \
         {DEAD_SQL} AS dead FROM servers {where_clause} ORDER BY {order_col} {order_dir} LIMIT ${n} OFFSET ${n_off}"
    );
    let mut q = sqlx::query_as::<_, Server>(&query_str);
    if let Some(sp) = search_pat.as_ref() { q = q.bind(sp); }
    if filters.within_minutes.is_some() { q = q.bind(filters.within_minutes.clone()); }
    if let Some(vp) = version_pat.as_ref() { q = q.bind(vp); }
    if filters.players_min.is_some() { q = q.bind(filters.players_min.clone()); }
    if filters.players_max.is_some() { q = q.bind(filters.players_max.clone()); }
    if filters.status.is_some() { q = q.bind(filters.status.clone()); }
    q = q.bind(page_size).bind(offset);
    let servers = q.fetch_all(pool).await?;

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
    sqlx::query_as::<_, Server>("SELECT id, host(ip) AS ip, port, version_name, protocol, motd, \
        CASE WHEN icon IS NOT NULL THEN 'data:image/png;base64,' || encode(icon, 'base64') END AS icon, \
        players_online, players_max, latency_ms, first_seen, last_seen, \
        ((SELECT count(*) FROM scan_history h2 WHERE h2.server_id = servers.id) >= 3 \
         AND NOT EXISTS (SELECT 1 FROM (SELECT success FROM scan_history h3 \
         WHERE h3.server_id = servers.id ORDER BY h3.scanned_at DESC LIMIT 3) t WHERE t.success)) AS dead \
        FROM servers WHERE ip = $1::inet")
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
    // Players from the MOST RECENT scan only. Anchored on scan_history (the
    // actual last probe) not player_samples — otherwise a 0-player scan falls
    // back to the previous scan's players. ±2s window tolerates the
    // microsecond skew between the history row and its samples.
    sqlx::query_as::<_, PlayerSample>(
        "SELECT DISTINCT ON (ps.player_uuid, ps.player_name) ps.* \
         FROM player_samples ps \
         WHERE ps.server_id = $1 AND ps.scanned_at BETWEEN \
         (SELECT MAX(scanned_at) FROM scan_history WHERE server_id = $1) - interval '2 seconds' \
         AND (SELECT MAX(scanned_at) FROM scan_history WHERE server_id = $1) + interval '2 seconds' \
         ORDER BY ps.player_uuid, ps.player_name, ps.id",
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
        "SELECT DISTINCT ON (ps.player_uuid, ps.player_name) ps.* \
         FROM player_samples ps \
         WHERE ps.server_id = $1 AND ps.scanned_at BETWEEN $2::timestamptz - interval '2 seconds' AND $2::timestamptz + interval '2 seconds' \
         ORDER BY ps.player_uuid, ps.player_name, ps.id",
    )
    .bind(server_id)
    .bind(scanned_at)
    .fetch_all(pool)
    .await
}

/// Search players by name or UUID (prefix/ILIKE match). Returns distinct player_name + uuid + last_seen + server_count.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct PlayerSearchResult {
    pub player_name: String,
    pub player_uuid: String,
    pub last_seen: chrono::DateTime<chrono::Utc>,
    pub server_count: i64,
}

pub async fn search_players(
    pool: &PgPool,
    q: &str,
    limit: i64,
    offset: i64,
) -> Result<Vec<PlayerSearchResult>, sqlx::Error> {
    sqlx::query_as::<_, PlayerSearchResult>(
        "SELECT ps.player_name, ps.player_uuid, MAX(ps.scanned_at) AS last_seen, COUNT(DISTINCT ps.server_id) AS server_count \
         FROM player_samples ps \
         WHERE (ps.player_name ILIKE $1 OR ps.player_uuid ILIKE $1) \
           AND ps.player_uuid <> '00000000-0000-0000-0000-000000000000' \
           AND ps.player_name ~ '^[A-Za-z0-9_]{1,16}$' \
         GROUP BY ps.player_name, ps.player_uuid \
         ORDER BY last_seen DESC \
         LIMIT $2 OFFSET $3"
    )
    .bind(format!("%{}%", q))
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await
}

/// Get all distinct servers a player has been seen on.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct PlayerServer {
    pub server_id: i64,
    pub ip: String,
    pub port: i32,
    pub version_name: Option<String>,
    pub last_seen: chrono::DateTime<chrono::Utc>,
}

pub async fn get_player_servers(
    pool: &PgPool,
    uuid: &str,
) -> Result<Vec<PlayerServer>, sqlx::Error> {
    sqlx::query_as::<_, PlayerServer>(
        "SELECT DISTINCT ON (s.id) s.id AS server_id, host(s.ip) AS ip, s.port, s.version_name, ps.scanned_at AS last_seen \
         FROM player_samples ps \
         JOIN servers s ON s.id = ps.server_id \
         WHERE ps.player_uuid = $1 \
         ORDER BY s.id, ps.scanned_at DESC"
    )
    .bind(uuid)
    .fetch_all(pool)
    .await
}
