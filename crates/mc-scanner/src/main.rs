mod db;
mod raw_scanner;
mod routes;
mod scanner;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use axum::{routing::{get, post}, Router};
use clap::Parser;
use sqlx::postgres::PgPoolOptions;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing::{info, warn};

use crate::routes::AppState;
use crate::scanner::{ScannerState, ScanRange, ip_to_u32};

#[derive(Parser)]
#[command(name = "mc-scanner", version)]
struct Cli {
    #[arg(long, default_value = "0.0.0.0")]
    host: String,

    #[arg(long, default_value = "9123")]
    port: u16,

    #[arg(long, env = "DATABASE_URL", default_value = "postgres://mcscanner:mcscanner_pass@localhost:5432/mcscanner")]
    database_url: String,

    #[arg(long, default_value = "10000")]
    scan_rate: u64,

    #[arg(long)]
    run_once: bool,
}

#[tokio::main(worker_threads = 6)]
async fn main() {
    tracing_subscriber::fmt::init();

    let cli = Cli::parse();

    // ── PostgreSQL ──
    let pool = PgPoolOptions::new()
        .max_connections(20)
        .connect(&cli.database_url)
        .await
        .expect("Failed to connect to PostgreSQL");

    // Run migrations — use raw_sql for multi-statement DDL.
    // 001 = initial schema, 002 = icon storage refactor, 003 = failed-probe
    // tracking, 004 = sort-column indexes. All are idempotent and safe to run
    // on every start.
    sqlx::raw_sql(include_str!("../migrations/001_initial.sql"))
        .execute(&pool)
        .await
        .expect("Failed to run migrations 001");
    sqlx::raw_sql(include_str!("../migrations/002_icons_refactor.sql"))
        .execute(&pool)
        .await
        .expect("Failed to run migrations 002");
    sqlx::raw_sql(include_str!("../migrations/003_failed_probes.sql"))
        .execute(&pool)
        .await
        .expect("Failed to run migrations 003");
    sqlx::raw_sql(include_str!("../migrations/004_sort_indexes.sql"))
        .execute(&pool)
        .await
        .expect("Failed to run migrations 004");

    info!("Database connected and migrated");

    // ── Scanner state ──
    let scanner_state = ScannerState::new();
    scanner_state.scan_rate.store(cli.scan_rate, Ordering::SeqCst);

    // ── Background refresher (rolling: re-probe servers stale >6h, spread over time) ──
    let refresh_pool = pool.clone();
    let refresh_state = scanner_state.clone();
    tokio::spawn(async move {
        // Cooldown map: ip -> (last probe attempt, consecutive failures).
        // Backoff is an exponential ladder (15m → 30m → 1h → 2h → 4h → 6h cap)
        // so short outages recover fast while clearly-dead servers stay gentle.
        let mut last_attempt: std::collections::HashMap<String, (Instant, u32)> = std::collections::HashMap::new();
        loop {
            refresh_stale_servers(&refresh_pool, refresh_state.clone(), &mut last_attempt).await;
            if last_attempt.len() > 10_000 {
                last_attempt.retain(|_, (t, _)| t.elapsed() < Duration::from_secs(7 * 3600));
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    });

    // ── Run once mode (for testing) ──
    if cli.run_once {
        info!("Running single scan pass...");
        scanner::run_scanner(
            scanner_state.clone(),
            pool.clone(),
            ScanRange {
                start: ip_to_u32(0, 0, 0, 1),
                end: ip_to_u32(223, 255, 255, 255),
                port: 25565,
            },
            // 500 probe workers — see routes.rs comment (VPN latency).
            500,
        )
        .await;
        info!("Scan complete. Exiting.");
        return;
    }

    // ── HTTP server ──
    let app_state = Arc::new(AppState {
        pool: pool.clone(),
        scanner_state: scanner_state.clone(),
    });

    let app = Router::new()
        .route("/api/status", get(routes::get_status))
        .route("/api/control", post(routes::post_control))
        .route("/api/servers", get(routes::list_servers))
        .route("/api/servers/clear", post(routes::clear_all))
        .route("/api/servers/export", get(routes::export_servers))
        .route("/api/servers/:ip", get(routes::get_server).delete(routes::delete_server))
        .route("/api/servers/:ip/history/:history_id/players", get(routes::get_history_players))
        .route("/api/rescan", post(routes::rescan_server))
        .route("/api/players", get(routes::search_players_endpoint))
        .route("/api/players/:uuid", get(routes::get_player))
        .route("/api/stats", get(routes::get_stats))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(app_state);

    let addr = format!("{}:{}", cli.host, cli.port);
    info!("Starting HTTP server on {addr}");

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("Failed to bind address");

    axum::serve(listener, app)
        .await
        .expect("Server failed");
}

/// Self-tuning rolling refresh.
///
/// Every cycle (~5s): measure how many servers are stale (>6h since last seen),
/// then size the probe batch to clear that backlog within a target window
/// (30 min). Clamped to a gentle floor (20) so we never go fully idle with a
/// backlog, and a ceiling (100) so a huge backlog can't swamp the VPS. Skips
/// entirely when nothing is stale.
async fn refresh_stale_servers(
    pool: &sqlx::PgPool,
    state: Arc<ScannerState>,
    last_attempt: &mut std::collections::HashMap<String, (Instant, u32)>,
) {
    // How many servers are stale right now
    let stale: i64 = match sqlx::query_scalar(
        "SELECT count(*) FROM servers WHERE last_seen < NOW() - INTERVAL '6 hours'"
    )
    .fetch_one(pool)
    .await
    {
        Ok(n) => n,
        Err(e) => {
            warn!("Failed to count stale servers: {e}");
            return;
        }
    };
    if stale == 0 { return; }

    // Probes per cycle to clear the backlog in 30 min: backlog / number of
    // cycles in 30 min (~5s per cycle → 360 cycles).
    let target_cycles = (30 * 60 / 5) as i64; // 360
    let mut want = (stale + target_cycles - 1) / target_cycles; // ceil
    want = want.clamp(20, 100);

    // Window: look at enough candidates that 15-min-cooldown skips don't
    // starve the batch. 10x the desired probes.
    let window = (want * 10).max(200);

    let rows: Vec<(i64, String, i32, Option<i32>)> = match sqlx::query_as(
        "SELECT id, host(ip) AS ip, port, protocol FROM servers \
         WHERE last_seen < NOW() - INTERVAL '6 hours' \
         ORDER BY last_seen ASC \
         LIMIT $1 OFFSET (SELECT floor(random() * GREATEST(1, count(*))) \
                           FROM servers WHERE last_seen < NOW() - INTERVAL '6 hours')"
    )
    .bind(window)
    .fetch_all(pool)
    .await
    {
        Ok(r) => r,
        Err(e) => {
            warn!("Failed to fetch servers for refresh: {e}");
            return;
        }
    };

    // Collect candidates past their cooldown. Cooldown is 15 min normally,
    // 6h once a server has 3 consecutive failures (presumed dead).
    // Note: deliberately does NOT check stop_flag — stopping a scan must not
    // pause maintenance reprobes.
    let mut to_probe: Vec<(String, i32, Option<i32>)> = Vec::new();
    for (_id, ip, port, proto) in rows {
        if let Some((t, fails)) = last_attempt.get(&ip) {
            // Exponential backoff ladder: 15m, 30m, 1h, 2h, 4h, capped at 6h.
            // Fast retries while a server might be briefly down, gentle once
            // it's clearly dead, and quick to notice when it comes back.
            let cd = (Duration::from_secs(15 * 60) * (1u32 << fails.min(&4)))
                .min(Duration::from_secs(6 * 3600));
            if t.elapsed() < cd { continue; }
        }
        let fails = last_attempt.get(&ip).map(|(_, f)| *f).unwrap_or(0);
        last_attempt.insert(ip.clone(), (Instant::now(), fails));
        to_probe.push((ip, port, proto));
        if to_probe.len() as i64 >= want { break; }
    }

    if to_probe.is_empty() { return; }

    // Probe all candidates concurrently — each probe is async and independent.
    let probed_n = to_probe.len();
    let mut tasks: Vec<(String, tokio::task::JoinHandle<bool>)> = Vec::new();
    for (ip, port, proto) in to_probe {
        let pool = pool.clone();
        let state = state.clone();
        tasks.push((ip.clone(), tokio::spawn(async move {
            scanner::probe_one_hinted(&pool, &ip, port as u16, proto, &state).await
        })));
    }
    for (ip, handle) in tasks {
        let ok = handle.await.unwrap_or(false);
        if ok {
            // Fresh — drop the streak so it starts clean next time.
            last_attempt.remove(&ip);
        } else if let Some((_, n)) = last_attempt.get_mut(&ip) {
            *n = n.saturating_add(1);
        }
    }

    info!("Rolling refresh: probed {probed_n} of {stale} stale servers");
}
