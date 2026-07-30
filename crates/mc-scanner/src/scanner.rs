use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tracing::{info, warn};

use mc_proto::probe::query_server;

use crate::db;
use crate::raw_scanner::{self, RawScanConfig};

/// Shared scanner state accessible from HTTP routes.
pub struct ScannerState {
    pub is_running: AtomicBool,
    pub scan_rate: AtomicU64,
    pub servers_scanned: AtomicU64,
    pub discovered: AtomicU64,
    pub stop_flag: Arc<AtomicBool>,
}

impl ScannerState {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            is_running: AtomicBool::new(false),
            scan_rate: AtomicU64::new(10_000),
            servers_scanned: AtomicU64::new(0),
            discovered: AtomicU64::new(0),
            stop_flag: Arc::new(AtomicBool::new(false)),
        })
    }
}

/// IP address range.
#[derive(Debug, Clone)]
pub struct ScanRange {
    pub start: u32,
    pub end: u32,
    pub port: u16,
}

pub fn ip_to_u32(a: u8, b: u8, c: u8, d: u8) -> u32 {
    ((a as u32) << 24) | ((b as u32) << 16) | ((c as u32) << 8) | (d as u32)
}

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
    let blocks: &[u32] = &[6, 7, 11, 21, 22, 26, 28, 29, 30, 33, 40, 44, 50, 55, 56, 214, 215];
    let first_octet = (ip >> 24) & 0xFF;
    blocks.contains(&first_octet)
}

/// Auto-detect the default network interface and source IP.
fn detect_iface() -> (String, u32) {
    // Try `ip route get 1.1.1.1` — most reliable on Linux
    if let Ok(out) = std::process::Command::new("ip")
        .args(["route", "get", "1.1.1.1"])
        .output()
    {
        let stdout = String::from_utf8_lossy(&out.stdout);
        // Parse: "1.1.1.1 via 10.0.0.1 dev eth0 src 10.0.0.5 uid 0"
        let mut iface = "eth0".to_string();
        let mut src_ip: u32 = 0;
        for (i, word) in stdout.split_whitespace().enumerate() {
            if word == "dev" {
                if let Some(dev) = stdout.split_whitespace().nth(i + 1) {
                    iface = dev.to_string();
                }
            }
            if word == "src" {
                if let Some(ip_str) = stdout.split_whitespace().nth(i + 1) {
                    if let Ok(ip) = ip_str.parse::<std::net::Ipv4Addr>() {
                        src_ip = u32::from_be_bytes(ip.octets());
                    }
                }
            }
        }
        return (iface, src_ip);
    }

    // Fallback: read default route from /proc/net/route
    if let Ok(data) = std::fs::read_to_string("/proc/net/route") {
        for line in data.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 && parts[1] == "00000000" {
                // Destination 0.0.0.0 = default route
                let iface = parts[0].to_string();
                // Try to get the IP of this interface
                if let Ok(addr) = std::fs::read_to_string(format!("/sys/class/net/{iface}/address")) {
                    let _ = addr; // MAC not needed here
                }
                // Get the IP from `ip addr show`
                if let Ok(out2) = std::process::Command::new("ip")
                    .args(["-4", "addr", "show", "dev", &iface])
                    .output()
                {
                    let s = String::from_utf8_lossy(&out2.stdout);
                    for line in s.lines() {
                        if let Some(inet) = line.trim().strip_prefix("inet ") {
                            if let Some(ip_str) = inet.split('/').next() {
                                if let Ok(ip) = ip_str.parse::<std::net::Ipv4Addr>() {
                                    return (iface, u32::from_be_bytes(ip.octets()));
                                }
                            }
                        }
                    }
                }
                return (iface, 0);
            }
        }
    }

    ("eth0".to_string(), 0)
}

/// The scan entry-point. Runs on a Tokio task.
/// Uses the raw AF_PACKET SYN scanner for discovery, then probes via Minecraft protocol.
pub async fn run_scanner(
    state: Arc<ScannerState>,
    pool: sqlx::PgPool,
    range: ScanRange,
    probe_concurrency: usize,
) {
    let (iface, src_ip) = detect_iface();
    if src_ip == 0 {
        warn!("Could not detect source IP, raw scanner may fail");
    }

    info!(
        "Scanner starting: {} -> {} port {}, raw SYN on iface={} src={}, {} probes",
        u32_to_ip(range.start),
        u32_to_ip(range.end),
        range.port,
        iface,
        u32_to_ip(src_ip),
        probe_concurrency,
    );

    state.is_running.store(true, Ordering::SeqCst);
    state.stop_flag.store(false, Ordering::SeqCst);
    state.servers_scanned.store(0, Ordering::SeqCst);
    state.discovered.store(0, Ordering::SeqCst);

    // Channel for discovered IPs from SYN scanner → probe workers
    let (found_tx, found_rx) = mpsc::channel::<String>(10_000);

    // ── Raw SYN scanner (producer) ──
    let raw_state = state.clone();
    let syn_config = RawScanConfig {
        start_ip: range.start,
        end_ip: range.end,
        port: range.port,
        rate: state.scan_rate.load(Ordering::SeqCst) as u32,
        iface,
        src_ip,
    };
    let scan_handle = tokio::spawn(async move {
        raw_scanner::run_raw_scanner(syn_config, raw_state.stop_flag.clone(), found_tx).await;
    });

    // ── Probe workers (consumers) ──
    let probe_pool = pool.clone();
    let probe_state = state.clone();
    let probe_handle = tokio::spawn(async move {
        probe_task(probe_state, probe_pool, found_rx, probe_concurrency).await;
    });

    let _ = tokio::join!(scan_handle, probe_handle);

    state.is_running.store(false, Ordering::SeqCst);
    info!("Scanner finished.");
}

/// Probe discovered servers for their full status.
async fn probe_task(
    state: Arc<ScannerState>,
    pool: sqlx::PgPool,
    mut found_rx: mpsc::Receiver<String>,
    concurrency: usize,
) {
    let semaphore = Arc::new(tokio::sync::Semaphore::new(concurrency));
    let mut handles = Vec::new();

    while let Some(ip_str) = found_rx.recv().await {
        if state.stop_flag.load(Ordering::SeqCst) { break; }

        let permit = semaphore.clone().acquire_owned().await.unwrap();
        let pool = pool.clone();
        let state = state.clone();

        handles.push(tokio::spawn(async move {
            let _permit = permit;
            probe_one(&pool, &ip_str, 25565, &state).await;
        }));

        if handles.len() >= concurrency * 2 {
            handles.retain(|h| !h.is_finished());
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    for h in handles { let _ = h.await; }
}

/// Probe a single server: query via Minecraft protocol, store results.
pub async fn probe_one(pool: &sqlx::PgPool, ip: &str, port: u16, state: &Arc<ScannerState>) {
    let addr: SocketAddr = match format!("{ip}:{port}").parse() {
        Ok(a) => a,
        Err(_) => return,
    };

    let protocols = [776, 775, 774, 773, 772, 771, 770, 769, 768, 767,
                     766, 765, 764, 763, 762, 761, 760, 759, 758, 757,
                     756, 755, 754, 753, 752, 751, 736, 735, 578, 575,
                     573, 498, 490, 485, 480, 477, 404, 401, 393, 340,
                     338, 335, 316, 315, 210, 110, 109, 108, 107, 47];

    for proto in protocols {
        if state.stop_flag.load(Ordering::SeqCst) { return; }
        match query_server(&addr, proto).await {
            Ok(resp) => {
                state.discovered.fetch_add(1, Ordering::SeqCst);

                let motd = extract_motd(&resp.description);
                let now = chrono::Utc::now();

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
                .bind(ip).bind(port as i32)
                .bind(&resp.version.name).bind(resp.version.protocol)
                .bind(&motd).bind(&resp.favicon)
                .bind(resp.players.online).bind(resp.players.max)
                .bind(resp.latency_ms).bind(now)
                .execute(pool).await;

                if let Err(e) = result { warn!("DB upsert failed for {ip}: {e}"); return; }

                let server_row: Result<(i64,), _> = sqlx::query_as(
                    "SELECT id FROM servers WHERE ip = $1::inet AND port = $2"
                ).bind(ip).bind(port as i32).fetch_one(pool).await;

                let server_id = match server_row { Ok((id,)) => id, Err(_) => return };

                let _ = sqlx::query(
                    "INSERT INTO scan_history (server_id, version_name, motd, icon, \
                     players_online, players_max, latency_ms) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7)"
                ).bind(server_id).bind(&resp.version.name).bind(&motd)
                .bind(&resp.favicon).bind(resp.players.online)
                .bind(resp.players.max).bind(resp.latency_ms)
                .execute(pool).await;

                if let Some(ref samples) = resp.players.sample {
                    for player in samples {
                        let _ = sqlx::query(
                            "INSERT INTO player_samples (server_id, player_name, player_uuid) \
                             VALUES ($1, $2, $3)"
                        ).bind(server_id).bind(&player.name).bind(&player.id)
                        .execute(pool).await;
                    }
                }

                info!("✓ {} {} ({}), {}/{} players, {:.0}ms",
                    ip, resp.version.name, resp.version.protocol,
                    resp.players.online, resp.players.max, resp.latency_ms);
                return;
            }
            Err(e) => {
                if matches!(&e, mc_proto::error::Error::Timeout) { return; }
                continue;
            }
        }
    }
}

fn extract_motd(desc: &serde_json::Value) -> Option<String> {
    match desc {
        serde_json::Value::String(s) => {
            Some(s.replace(['§', '&'], "").chars().filter(|&c| c != '\n' && c != '\r').collect())
        }
        serde_json::Value::Object(map) => {
            let mut parts = Vec::new();
            if let Some(text) = map.get("text").and_then(|v| v.as_str()) {
                parts.push(text.to_string());
            }
            if let Some(extra) = map.get("extra").and_then(|v| v.as_array()) {
                for item in extra { parts.push(extract_motd(item).unwrap_or_default()); }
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
