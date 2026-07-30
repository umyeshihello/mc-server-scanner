use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio::time::timeout;
use tracing::{info, warn};

use mc_proto::probe::query_server;

use crate::db;

/// Shared scanner state accessible from HTTP routes.
pub struct ScannerState {
    pub is_running: AtomicBool,
    pub scan_rate: AtomicU64,
    pub servers_scanned: AtomicU64,
    pub discovered: AtomicU64,
    pub stop_flag: AtomicBool,
}

impl ScannerState {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            is_running: AtomicBool::new(false),
            scan_rate: AtomicU64::new(10_000),
            servers_scanned: AtomicU64::new(0),
            discovered: AtomicU64::new(0),
            stop_flag: AtomicBool::new(false),
        })
    }
}

/// IP address range for scanning.
/// In production this would be 0.0.0.0/0, but for testing we support
/// smaller ranges or individual IPs.
#[derive(Debug, Clone)]
pub struct ScanRange {
    pub start: u32,
    pub end: u32,
    pub port: u16,
}

/// Convert an IPv4 dotted-quad to a u32.
pub fn ip_to_u32(a: u8, b: u8, c: u8, d: u8) -> u32 {
    ((a as u32) << 24) | ((b as u32) << 16) | ((c as u32) << 8) | (d as u32)
}

/// Convert a u32 to an IPv4 dotted-quad string.
pub fn u32_to_ip(val: u32) -> String {
    format!(
        "{}.{}.{}.{}",
        (val >> 24) & 0xFF,
        (val >> 16) & 0xFF,
        (val >> 8) & 0xFF,
        val & 0xFF
    )
}

/// Check if an IP is in a DoD block.
pub fn is_dod_block(ip: u32) -> bool {
    // Complete DoD /8 blocks
    let blocks: &[u32] = &[6, 7, 11, 21, 22, 26, 28, 29, 30, 33, 40, 44, 50, 55, 56, 214, 215];
    let first_octet = (ip >> 24) & 0xFF;
    blocks.contains(&first_octet)
}

/// The scan entry-point. Runs on a Tokio task.
/// Scans IPs using TCP connect, then probes discovered servers for their status.
pub async fn run_scanner(
    state: Arc<ScannerState>,
    pool: sqlx::PgPool,
    range: ScanRange,
    probe_concurrency: usize,
) {
    info!(
        "Scanner started: {} -> {}, port {}, {} concurrent probes",
        u32_to_ip(range.start),
        u32_to_ip(range.end),
        range.port,
        probe_concurrency,
    );

    state.is_running.store(true, Ordering::SeqCst);
    state.stop_flag.store(false, Ordering::SeqCst);
    state.servers_scanned.store(0, Ordering::SeqCst);
    state.discovered.store(0, Ordering::SeqCst);

    // Channel for discovered IPs from scanner -> probe workers
    let (found_tx, found_rx) = mpsc::channel::<String>(10_000);

    // ── Scan worker (producer) ──
    let scan_state = state.clone();
    let scan_handle = tokio::spawn(async move {
        scan_task(scan_state, range, found_tx).await;
    });

    // ── Probe workers (consumers) ──
    let probe_pool = pool.clone();
    let probe_state = state.clone();
    let probe_handle = tokio::spawn(async move {
        probe_task(probe_state, probe_pool, found_rx, probe_concurrency).await;
    });

    // Wait for both to finish
    let _ = tokio::join!(scan_handle, probe_handle);

    state.is_running.store(false, Ordering::SeqCst);
    info!("Scanner finished.");
}

/// TCP connect scan: quickly test if a port is open.
/// This is a simplified version — a raw SYN scanner would be much faster.
async fn scan_task(
    state: Arc<ScannerState>,
    range: ScanRange,
    found_tx: mpsc::Sender<String>,
) {
    let batch_size = 10_000;
    let mut batch_start = range.start;

    while batch_start < range.end {
        if state.stop_flag.load(Ordering::SeqCst) {
            info!("Scan worker stopped by flag");
            break;
        }

        let batch_end = (batch_start + batch_size).min(range.end);
        let batch: Vec<u32> = (batch_start..batch_end)
            .filter(|&ip| !is_dod_block(ip))
            .collect();

        // Concurrently TCP-connect to each IP
        let semaphore = Arc::new(tokio::sync::Semaphore::new(500));
        let mut handles = Vec::new();

        for ip_val in batch {
            if state.stop_flag.load(Ordering::SeqCst) {
                break;
            }
            let ip_str = u32_to_ip(ip_val);
            let addr = format!("{}:{}", ip_str, range.port);
            let permit = semaphore.clone().acquire_owned().await.unwrap();
            let tx = found_tx.clone();
            let st = state.clone();

            handles.push(tokio::spawn(async move {
                let _permit = permit;
                if st.stop_flag.load(Ordering::SeqCst) {
                    return;
                }
                match timeout(Duration::from_millis(500), TcpStream::connect(&addr)).await {
                    Ok(Ok(_)) => {
                        // Port is open — send to probe channel
                        let _ = tx.send(ip_str).await;
                    }
                    _ => {} // closed or timeout
                }
            }));
        }

        // Wait for all connections in this batch
        for h in handles {
            let _ = h.await;
        }

        state.servers_scanned.fetch_add((batch_end - batch_start) as u64, Ordering::SeqCst);
        batch_start = batch_end;
    }
}

/// Probe discovered servers for their full status (version, players, motd, icon).
async fn probe_task(
    state: Arc<ScannerState>,
    pool: sqlx::PgPool,
    mut found_rx: mpsc::Receiver<String>,
    concurrency: usize,
) {
    let semaphore = Arc::new(tokio::sync::Semaphore::new(concurrency));
    let mut handles = Vec::new();

    while let Some(ip_str) = found_rx.recv().await {
        if state.stop_flag.load(Ordering::SeqCst) {
            break;
        }

        let permit = semaphore.clone().acquire_owned().await.unwrap();
        let pool = pool.clone();
        let state = state.clone();

        handles.push(tokio::spawn(async move {
            let _permit = permit;
            probe_one(&pool, &ip_str, 25565, &state).await;
        }));

        // Throttle handle collection
        if handles.len() >= concurrency * 2 {
            handles.retain(|h| !h.is_finished());
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    // Wait for remaining probes
    for h in handles {
        let _ = h.await;
    }
}

/// Probe a single server: query via Minecraft protocol, store results.
pub async fn probe_one(pool: &sqlx::PgPool, ip: &str, port: u16, state: &Arc<ScannerState>) {
    let addr: SocketAddr = match format!("{ip}:{port}").parse() {
        Ok(a) => a,
        Err(_) => return,
    };

    // Try common protocol versions
    let protocols = [776, 775, 774, 773, 772, 771, 770, 769, 768, 767,
                     766, 765, 764, 763, 762, 761, 760, 759, 758, 757,
                     756, 755, 754, 753, 752, 751, 736, 735, 578, 575,
                     573, 498, 490, 485, 480, 477, 404, 401, 393, 340,
                     338, 335, 316, 315, 210, 110, 109, 108, 107, 47];

    for proto in protocols {
        if state.stop_flag.load(Ordering::SeqCst) {
            return;
        }
        match query_server(&addr, proto).await {
            Ok(resp) => {
                state.discovered.fetch_add(1, Ordering::SeqCst);

                // Extract plain-text MOTD from JSON description
                let motd = extract_motd(&resp.description);
                let now = chrono::Utc::now();

                // Upsert the server
                let result = sqlx::query(
                    "INSERT INTO servers (ip, port, version_name, protocol, motd, icon, \
                     players_online, players_max, latency_ms, last_seen) \
                     VALUES ($1::inet, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
                     ON CONFLICT (ip, port) DO UPDATE SET \
                     version_name = EXCLUDED.version_name, \
                     protocol = EXCLUDED.protocol, \
                     motd = EXCLUDED.motd, \
                     icon = EXCLUDED.icon, \
                     players_online = EXCLUDED.players_online, \
                     players_max = EXCLUDED.players_max, \
                     latency_ms = EXCLUDED.latency_ms, \
                     last_seen = NOW()"
                )
                .bind(ip)
                .bind(port as i32)
                .bind(&resp.version.name)
                .bind(resp.version.protocol)
                .bind(&motd)
                .bind(&resp.favicon)
                .bind(resp.players.online)
                .bind(resp.players.max)
                .bind(resp.latency_ms)
                .bind(now)
                .execute(pool)
                .await;

                if let Err(e) = result {
                    warn!("DB upsert failed for {ip}: {e}");
                    return;
                }

                // Get server id for history/player inserts
                let server_row: Result<(i64,), _> = sqlx::query_as(
                    "SELECT id FROM servers WHERE ip = $1::inet AND port = $2"
                )
                .bind(ip)
                .bind(port as i32)
                .fetch_one(pool)
                .await;

                let server_id = match server_row {
                    Ok((id,)) => id,
                    Err(_) => return,
                };

                // Insert scan history
                let _ = sqlx::query(
                    "INSERT INTO scan_history (server_id, version_name, motd, icon, \
                     players_online, players_max, latency_ms) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7)"
                )
                .bind(server_id)
                .bind(&resp.version.name)
                .bind(&motd)
                .bind(&resp.favicon)
                .bind(resp.players.online)
                .bind(resp.players.max)
                .bind(resp.latency_ms)
                .execute(pool)
                .await;

                // Insert player samples
                if let Some(ref samples) = resp.players.sample {
                    for player in samples {
                        let _ = sqlx::query(
                            "INSERT INTO player_samples (server_id, player_name, player_uuid) \
                             VALUES ($1, $2, $3) ON CONFLICT DO NOTHING"
                        )
                        .bind(server_id)
                        .bind(&player.name)
                        .bind(&player.id)
                        .execute(pool)
                        .await;
                    }
                }

                info!(
                    "✓ {} {} ({}), {}/{} players, {:.0}ms",
                    ip, resp.version.name, resp.version.protocol,
                    resp.players.online, resp.players.max, resp.latency_ms
                );
                return; // Success — stop trying other protocols
            }
            Err(e) => {
                // Try next protocol version
                if matches!(&e, mc_proto::error::Error::Timeout) {
                    return; // Timeout means server is unresponsive at this proto
                }
                continue;
            }
        }
    }
}

/// Extract plain text from a Minecraft JSON chat component.
fn extract_motd(desc: &serde_json::Value) -> Option<String> {
    match desc {
        serde_json::Value::String(s) => {
            let cleaned = s.replace(['§', '&'], "")
                .chars()
                .filter(|&c| c != '\n' && c != '\r')
                .collect::<String>();
            Some(cleaned)
        }
        serde_json::Value::Object(map) => {
            // Try "text" field, concatenating "extra" array
            let mut parts = Vec::new();
            if let Some(text) = map.get("text").and_then(|v| v.as_str()) {
                parts.push(text.to_string());
            }
            if let Some(extra) = map.get("extra").and_then(|v| v.as_array()) {
                for item in extra {
                    parts.push(extract_motd(item).unwrap_or_default());
                }
            }
            if parts.is_empty() { None } else { Some(parts.concat()) }
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ip_conversion() {
        let ip = ip_to_u32(192, 168, 1, 1);
        assert_eq!(u32_to_ip(ip), "192.168.1.1");
    }

    #[test]
    fn test_dod_blocks() {
        assert!(is_dod_block(ip_to_u32(6, 0, 0, 1)));
        assert!(is_dod_block(ip_to_u32(214, 10, 20, 30)));
        assert!(!is_dod_block(ip_to_u32(1, 2, 3, 4)));
        assert!(!is_dod_block(ip_to_u32(192, 168, 1, 1)));
        assert!(!is_dod_block(ip_to_u32(48, 0, 0, 1))); // not DoD
    }

    #[test]
    fn test_extract_motd_string() {
        let val = serde_json::Value::String("Hello §aWorld".to_string());
        assert_eq!(extract_motd(&val), Some("Hello aWorld".to_string()));
    }

    #[test]
    fn test_extract_motd_json() {
        let json = serde_json::json!({
            "text": "Welcome",
            "extra": [{"text": " to "}, {"text": "My Server"}]
        });
        assert_eq!(extract_motd(&json), Some("Welcome to My Server".to_string()));
    }
}
