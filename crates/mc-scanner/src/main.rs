mod db;
mod raw_scanner;
mod routes;
mod scanner;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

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

    // Run migrations — use raw_sql for multi-statement DDL
    sqlx::raw_sql(include_str!("../migrations/001_initial.sql"))
        .execute(&pool)
        .await
        .expect("Failed to run migrations");

    info!("Database connected and migrated");

    // ── Scanner state ──
    let scanner_state = ScannerState::new();
    scanner_state.scan_rate.store(cli.scan_rate, Ordering::SeqCst);

    // ── Background refresher (every 6 hours) ──
    let refresh_pool = pool.clone();
    let refresh_state = scanner_state.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(6 * 60 * 60)).await;
            info!("Starting background refresh of all servers...");
            refresh_all_servers(&refresh_pool, refresh_state.clone()).await;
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
            200,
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

/// Refresh ALL known servers in the database with current status.
async fn refresh_all_servers(pool: &sqlx::PgPool, state: Arc<ScannerState>) {
    let rows: Vec<(i64, String, i32)> = match sqlx::query_as(
        "SELECT id, ip::text, port FROM servers WHERE last_seen < NOW() - INTERVAL '6 hours' ORDER BY last_seen ASC"
    )
    .fetch_all(pool)
    .await
    {
        Ok(r) => r,
        Err(e) => {
            warn!("Failed to fetch servers for refresh: {e}");
            return;
        }
    };

    info!("Refreshing {} servers...", rows.len());

    for (_id, ip, port) in &rows {
        if state.stop_flag.load(Ordering::SeqCst) {
            break;
        }
        scanner::probe_one(pool, ip, *port as u16, &state).await;
        // Small delay to avoid hammering
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    info!("Refresh complete.");
}
