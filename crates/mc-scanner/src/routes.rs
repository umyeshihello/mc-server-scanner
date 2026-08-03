use axum::{
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use tracing::warn;

use crate::db;
use crate::scanner::{self, ScannerState, ScanRange, ip_to_u32};

pub struct AppState {
    pub pool: sqlx::PgPool,
    pub scanner_state: Arc<ScannerState>,
}

#[derive(Deserialize)]
pub struct ListParams {
    pub q: Option<String>,
    pub sort: Option<String>,
    pub dir: Option<String>,
    pub page: Option<i64>,
    pub within: Option<i64>,
    pub version: Option<String>,
    pub pmin: Option<i32>,
    pub pmax: Option<i32>,
    pub status: Option<String>,
}

#[derive(Deserialize)]
pub struct CommandBody {
    pub command: String,
    pub rate: Option<u64>,
}

#[derive(Deserialize)]
pub struct RescanBody {
    pub ip: String,
}

fn json_error(msg: &str) -> (StatusCode, Json<serde_json::Value>) {
    (StatusCode::BAD_REQUEST, Json(serde_json::json!({"error": msg})))
}

fn json_internal(msg: &str) -> (StatusCode, Json<serde_json::Value>) {
    (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": msg})))
}

pub async fn get_status(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "is_running": state.scanner_state.is_running.load(Ordering::SeqCst),
        "scan_rate": state.scanner_state.scan_rate.load(Ordering::SeqCst),
        "servers_scanned": state.scanner_state.servers_scanned.load(Ordering::SeqCst),
        "hosts_found": state.scanner_state.hosts_found.load(Ordering::SeqCst),
        "discovered": state.scanner_state.discovered.load(Ordering::SeqCst),
    }))
}

pub async fn post_control(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CommandBody>,
) -> (StatusCode, Json<serde_json::Value>) {
    match body.command.as_str() {
        "start" => {
            if state.scanner_state.is_running.load(Ordering::SeqCst) {
                return (StatusCode::CONFLICT, Json(serde_json::json!({"error": "already running"})));
            }
            if let Some(rate) = body.rate {
                state.scanner_state.scan_rate.store(rate, Ordering::SeqCst);
            }
            let pool = state.pool.clone();
            let s = state.scanner_state.clone();
            tokio::spawn(async move {
                scanner::run_scanner(
                    s, pool,
                    ScanRange {
                        start: ip_to_u32(0, 0, 0, 1),
                        end: ip_to_u32(223, 255, 255, 255),
                        port: 25565,
                    },
                    // Probe workers: 500 — per-probe latency is 4-6x higher
                    // behind the WireGuard tunnel (~5.5s avg vs ~1s direct
                    // NIC), so the pool must scale to keep up with the
                    // discovery rate (110/s found vs ~35/s probed at 200).
                    500,
                )
                .await;
            });
            (StatusCode::OK, Json(serde_json::json!({"ok": true})))
        }
        "stop" => {
            state.scanner_state.stop_flag.store(true, Ordering::SeqCst);
            (StatusCode::OK, Json(serde_json::json!({"ok": true})))
        }
        cmd if cmd.starts_with("rate:") => {
            if let Some(rate_str) = cmd.strip_prefix("rate:") {
                if let Ok(rate) = rate_str.parse::<u64>() {
                    state.scanner_state.scan_rate.store(rate, Ordering::SeqCst);
                }
            }
            (StatusCode::OK, Json(serde_json::json!({"ok": true})))
        }
        _ => json_error("unknown command"),
    }
}

pub async fn list_servers(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListParams>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let page = params.page.unwrap_or(1).max(1);
    let sort = params.sort.as_deref().unwrap_or("last_seen");
    let dir = params.dir.as_deref().unwrap_or("desc");
    let search = params.q.as_deref();

    let filters = db::ServerFilters {
        search: search.map(String::from),
        within_minutes: params.within,
        version: params.version.clone(),
        players_min: params.pmin,
        players_max: params.pmax,
        status: params.status.clone(),
    };

    match db::list_servers_filtered(&state.pool, filters, sort, dir, page, 100).await {
        Ok(resp) => Ok(Json(serde_json::json!(resp))),
        Err(e) => {
            warn!("DB error: {e}");
            Err(json_internal("database error"))
        }
    }
}

pub async fn get_server(
    State(state): State<Arc<AppState>>,
    Path(ip): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let server = match db::get_server(&state.pool, &ip).await {
        Ok(Some(s)) => s,
        Ok(None) => return Err((StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "not found"})))),
        Err(e) => {
            warn!("DB error: {e}");
            return Err(json_internal("database error"));
        }
    };

    let server_id = server.id;
    let history = db::get_server_history(&state.pool, server_id).await.unwrap_or_default();
    let players = db::get_server_players(&state.pool, server_id).await.unwrap_or_default();

    Ok(Json(serde_json::json!({
        "server": server,
        "history": history,
        "players": players,
    })))
}

pub async fn delete_server(
    State(state): State<Arc<AppState>>,
    Path(ip): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    match sqlx::query("DELETE FROM servers WHERE ip = $1::inet")
        .bind(&ip)
        .execute(&state.pool)
        .await
    {
        Ok(r) if r.rows_affected() > 0 => Ok(Json(serde_json::json!({"ok": true}))),
        Ok(_) => Err((StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "not found"})))),
        Err(e) => {
            warn!("DB error: {e}");
            Err(json_internal("database error"))
        }
    }
}

pub async fn rescan_server(
    State(state): State<Arc<AppState>>,
    Json(body): Json<RescanBody>,
) -> Json<serde_json::Value> {
    let pool = state.pool.clone();
    let s = state.scanner_state.clone();
    let ip = body.ip.clone();

    tokio::spawn(async move {
        // hinted with None = full sweep, but records failures in history
        scanner::probe_one_hinted(&pool, &ip, 25565, None, &s).await;
    });

    Json(serde_json::json!({"ok": true}))
}

pub async fn clear_all(
    State(state): State<Arc<AppState>>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    match sqlx::query("DELETE FROM servers")
        .execute(&state.pool)
        .await
    {
        Ok(_) => Ok(Json(serde_json::json!({"ok": true}))),
        Err(e) => {
            warn!("DB error: {e}");
            Err(json_internal("database error"))
        }
    }
}

pub async fn get_history_players(
    State(state): State<Arc<AppState>>,
    Path((ip, scanned_at)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let server = match db::get_server(&state.pool, &ip).await {
        Ok(Some(s)) => s,
        Ok(None) => return Err((StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "not found"})))),
        Err(e) => {
            warn!("DB error: {e}");
            return Err(json_internal("database error"));
        }
    };
    let players = db::get_scan_players(&state.pool, server.id, &scanned_at).await.unwrap_or_default();
    Ok(Json(serde_json::json!({"players": players, "scanned_at": scanned_at})))
}

/// Export all servers as JSON or CSV.
pub async fn export_servers(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListParams>,
) -> Result<(StatusCode, axum::response::Response), (StatusCode, Json<serde_json::Value>)> {
    let servers = match db::list_servers(&state.pool, None, "last_seen", "desc", 1, 999_999_999).await {
        Ok(r) => r.servers,
        Err(e) => {
            warn!("DB error: {e}");
            return Err(json_internal("database error"));
        }
    };

    let fmt = params.q.as_deref().unwrap_or("json");

    if fmt == "csv" {
        let mut csv = String::from("ip,port,version_name,protocol,motd,players_online,players_max,latency_ms,first_seen,last_seen,dead\n");
        for s in &servers {
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{}\n",
                s.ip, s.port,
                s.version_name.as_deref().unwrap_or(""),
                s.protocol.unwrap_or(0),
                escape_csv(&s.motd.as_deref().unwrap_or("")),
                s.players_online.unwrap_or(0),
                s.players_max.unwrap_or(0),
                s.latency_ms.map(|l| format!("{l:.1}")).unwrap_or_default(),
                s.first_seen.format("%Y-%m-%dT%H:%M:%SZ"),
                s.last_seen.format("%Y-%m-%dT%H:%M:%SZ"),
                if s.dead { 1 } else { 0 },
            ));
        }
        let headers = [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"servers.csv\""),
        ];
        Ok((StatusCode::OK, (headers, csv).into_response()))
    } else {
        Ok((StatusCode::OK, Json(serde_json::json!({"servers": servers})).into_response()))
    }
}

fn escape_csv(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Search players by name or UUID.
pub async fn search_players_endpoint(
    State(state): State<Arc<AppState>>,
    Query(params): Query<ListParams>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let q = params.q.as_deref().unwrap_or("");
    if q.is_empty() {
        return Ok(Json(serde_json::json!({"players": []})));
    }
    match db::search_players(&state.pool, q, 50, 0).await {
        Ok(players) => Ok(Json(serde_json::json!({"players": players}))),
        Err(e) => {
            warn!("DB error: {e}");
            Err(json_internal("database error"))
        }
    }
}

/// Get player info + all servers they've been seen on.
pub async fn get_player(
    State(state): State<Arc<AppState>>,
    Path(uuid): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let player_info: Result<Option<(String, String)>, _> = sqlx::query_as(
        "SELECT player_name, player_uuid FROM player_samples WHERE player_uuid = $1 LIMIT 1"
    )
    .bind(&uuid)
    .fetch_optional(&state.pool)
    .await;

    let (player_name, player_uuid) = match player_info {
        Ok(Some((name, uid))) => (name, uid),
        Ok(None) => return Err((StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "player not found"})))),
        Err(e) => {
            warn!("DB error: {e}");
            return Err(json_internal("database error"));
        }
    };

    let servers = db::get_player_servers(&state.pool, &player_uuid).await.unwrap_or_default();

    Ok(Json(serde_json::json!({
        "player_name": player_name,
        "player_uuid": player_uuid,
        "servers": servers,
    })))
}

pub async fn get_stats(
    State(state): State<Arc<AppState>>,
) -> Json<serde_json::Value> {
    let total_servers: Result<(i64,), _> = sqlx::query_as("SELECT count(*) FROM servers")
        .fetch_one(&state.pool).await;
    let total_history: Result<(i64,), _> = sqlx::query_as("SELECT count(*) FROM scan_history")
        .fetch_one(&state.pool).await;
    let total_players: Result<(i64,), _> = sqlx::query_as("SELECT count(*) FROM player_samples")
        .fetch_one(&state.pool).await;

    let server_size: Result<(String,), _> = sqlx::query_as(
        "SELECT pg_size_pretty(pg_total_relation_size('servers'))"
    ).fetch_one(&state.pool).await;
    let history_size: Result<(String,), _> = sqlx::query_as(
        "SELECT pg_size_pretty(pg_total_relation_size('scan_history'))"
    ).fetch_one(&state.pool).await;
    let player_size: Result<(String,), _> = sqlx::query_as(
        "SELECT pg_size_pretty(pg_total_relation_size('player_samples'))"
    ).fetch_one(&state.pool).await;
    let db_size: Result<(String,), _> = sqlx::query_as(
        "SELECT pg_size_pretty(pg_database_size(current_database()))"
    ).fetch_one(&state.pool).await;

    Json(serde_json::json!({
        "tables": {
            "servers": {
                "rows": total_servers.unwrap_or((0,)).0,
                "size": server_size.unwrap_or(("-".to_string(),)).0,
            },
            "scan_history": {
                "rows": total_history.unwrap_or((0,)).0,
                "size": history_size.unwrap_or(("-".to_string(),)).0,
            },
            "player_samples": {
                "rows": total_players.unwrap_or((0,)).0,
                "size": player_size.unwrap_or(("-".to_string(),)).0,
            },
        },
        "total_db_size": db_size.unwrap_or(("-".to_string(),)).0,
    }))
}
