use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tracing::{info, warn};

use base64::Engine as _;
use mc_proto::probe::query_server;

use crate::raw_scanner::{self, RawScanConfig};

/// Shared scanner state accessible from HTTP routes.
pub struct ScannerState {
    pub is_running: AtomicBool,
    pub scan_rate: AtomicU64,
    pub servers_scanned: AtomicU64,
    pub discovered: AtomicU64,
    pub hosts_found: Arc<AtomicU64>,
    pub stop_flag: Arc<AtomicBool>,
}

impl ScannerState {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            is_running: AtomicBool::new(false),
            scan_rate: AtomicU64::new(10_000),
            servers_scanned: AtomicU64::new(0),
            discovered: AtomicU64::new(0),
            hosts_found: Arc::new(AtomicU64::new(0)),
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
    format!("{}.{}.{}.{}", (val >> 24) & 0xFF, (val >> 16) & 0xFF, (val >> 8) & 0xFF, val & 0xFF)
}

/// Shared channel between SYN scanner and probe workers.
pub struct IpChannel {
    pub queue: Mutex<VecDeque<String>>,
}

/// Check if an IP should never be probed: DoD /8s (legal/military), plus
/// non-routable ranges that are guaranteed to never answer — 0.0.0.0/8
/// (this network), 127.0.0.0/8 (loopback), 10.0.0.0/8 and 172.16.0.0/12
/// (private RFC1918). 224.0.0.0/4 + 240.0.0.0/4 need no check — the permutor's
/// end bound (223.255.255.255) already excludes them.
pub fn is_excluded_block(ip: u32) -> bool {
    let first_octet = (ip >> 24) & 0xFF;
    let dod: &[u32] = &[6, 7, 11, 21, 22, 26, 28, 29, 30, 33, 40, 44, 50, 55, 56, 214, 215];
    if dod.contains(&first_octet) { return true; }
    // 0/8, 127/8, 10/8
    if first_octet == 0 || first_octet == 127 || first_octet == 10 { return true; }
    // 172.16.0.0/12 (second octet 16-31)
    if first_octet == 172 && (16..=31).contains(&((ip >> 16) & 0xFF)) { return true; }
    false
}

/// Auto-detect the default network interface and source IP.
fn detect_iface() -> (String, u32) {
    // Explicit override wins — used inside gluetun's network namespace
    // (SCAN_IFACE=tun0, source IP is the VPN address).
    if let Ok(iface) = std::env::var("SCAN_IFACE") {
        if !iface.is_empty() {
            let ip = raw_scanner::iface_ipv4(&iface).unwrap_or(0);
            info!("SCAN_IFACE={iface} src={}", u32_to_ip(ip));
            return (iface, ip);
        }
    }
    // Scan the whole fib_trie for any non-loopback, non-private unicast IP assigned to this host
    if let Ok(data) = std::fs::read_to_string("/proc/net/fib_trie") {
        let lines: Vec<&str> = data.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            if trimmed.starts_with("|-- ") {
                if let Some(ip_str) = trimmed.strip_prefix("|-- ") {
                    if let Ok(ip) = ip_str.parse::<std::net::Ipv4Addr>() {
                        // Check next line for /32 host LOCAL
                        if i + 1 < lines.len() && lines[i + 1].trim().contains("host LOCAL")
                            && !ip.is_loopback() && !ip.is_private() && ip.octets() != [0, 0, 0, 0] {
                                return (detect_iface_name(), u32::from_be_bytes(ip.octets()));
                            }
                    }
                }
            }
        }
    }

    // Fallback: parse /proc/net/route for default interface
    if let Ok(data) = std::fs::read_to_string("/proc/net/route") {
        for line in data.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 && parts[1] == "00000000" {
                let iface = parts[0].to_string();
                // Read IP from /proc/net/fib_trie matching this interface
                if let Ok(trie) = std::fs::read_to_string("/proc/net/fib_trie") {
                    for line2 in trie.lines() {
                        let t = line2.trim();
                        if t.starts_with("|-- ") {
                            if let Some(ip_str) = t.strip_prefix("|-- ") {
                                if let Ok(ip) = ip_str.parse::<std::net::Ipv4Addr>() {
                                    if !ip.is_loopback() {
                                        return (iface, u32::from_be_bytes(ip.octets()));
                                    }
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

fn detect_iface_name() -> String {
    if let Ok(data) = std::fs::read_to_string("/proc/net/route") {
        for line in data.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 && parts[1] == "00000000" {
                return parts[0].to_string();
            }
        }
    }
    "eth0".to_string()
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
    state.hosts_found.store(0, Ordering::SeqCst);

    // Channel for discovered IPs from SYN scanner → probe workers
    let ip_chan = Arc::new(IpChannel {
        queue: Mutex::new(VecDeque::new()),
    });

    // ── Raw SYN scanner (producer) ──
    let raw_state = state.clone();
    let syn_config = RawScanConfig {
        start_ip: range.start,
        end_ip: range.end,
        port: range.port,
        rate: state.scan_rate.load(Ordering::SeqCst) as u32,
        src_ip,
        hosts_found: state.hosts_found.clone(),
    };
    let scan_chan = ip_chan.clone();
    let scan_handle = tokio::task::spawn_blocking(move || {
        raw_scanner::run_raw_scanner_blocking(syn_config, raw_state.stop_flag.clone(), scan_chan);
    });

    // ── Probe workers (consumers) ──
    let probe_pool = pool.clone();
    let probe_state = state.clone();
    let probe_chan = ip_chan.clone();
    let probe_handle = tokio::spawn(async move {
        probe_task(probe_state, probe_pool, probe_chan, probe_concurrency).await;
    });

    let _ = tokio::join!(scan_handle, probe_handle);

    state.is_running.store(false, Ordering::SeqCst);
    info!("Scanner finished.");
}

/// Probe discovered servers for their full status.
async fn probe_task(
    state: Arc<ScannerState>,
    pool: sqlx::PgPool,
    ip_chan: Arc<IpChannel>,
    concurrency: usize,
) {
    let semaphore = Arc::new(tokio::sync::Semaphore::new(concurrency));
    let mut handles = Vec::new();

    loop {
        if state.stop_flag.load(Ordering::SeqCst) { break; }

        let ip_str = {
            let mut q = ip_chan.queue.lock().unwrap();
            q.pop_front()
        };

        let ip_str = match ip_str {
            Some(s) => s,
            None => {
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };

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
/// Returns `true` on a successful handshake. Fresh-discovery probes (probe pool)
/// do not record failures — a server that answers SYN but fails the handshake
/// just isn't a Minecraft server. Scan-pool probes respect the stop flag so a
/// stop request aborts in-flight discovery work.
pub async fn probe_one(pool: &sqlx::PgPool, ip: &str, port: u16, state: &Arc<ScannerState>) -> bool {
    probe_one_inner(pool, ip, port, None, false, true, state).await
}

/// Like `probe_one` but tries the server's last-known protocol version first
/// (from the DB) so re-probes usually succeed on attempt #1 instead of walking
/// all ~50 versions. Used by the rolling refresh / manual rescan, so failed
/// attempts are recorded in scan_history for dead-server tracking, and the
/// stop flag is IGNORED — stopping a scan must not pause maintenance reprobes.
pub async fn probe_one_hinted(
    pool: &sqlx::PgPool,
    ip: &str,
    port: u16,
    protocol_hint: Option<i32>,
    state: &Arc<ScannerState>,
) -> bool {
    probe_one_inner(pool, ip, port, protocol_hint, true, false, state).await
}

async fn probe_one_inner(
    pool: &sqlx::PgPool,
    ip: &str,
    port: u16,
    protocol_hint: Option<i32>,
    record_failure: bool,
    respect_stop: bool,
    state: &Arc<ScannerState>,
) -> bool {
    state.servers_scanned.fetch_add(1, Ordering::SeqCst);

    let addr: SocketAddr = match format!("{ip}:{port}").parse() {
        Ok(a) => a,
        Err(_) => return false,
    };

    // Known protocol first, then the most common versions. If the hint fails
    // (server updated/switched versions), fall through to the full sweep so no
    // version goes undetected — the 6s deadline below bounds the worst case.
    let mut protocols: Vec<i32> = match protocol_hint {
        Some(p) if p > 0 => vec![p, 776, 767, 763, 754, 340, 47],
        _ => Vec::new(),
    };
    protocols.extend([776, 775, 774, 773, 772, 771, 770, 769, 768, 767,
                      766, 765, 764, 763, 762, 761, 760, 759, 758, 757,
                      756, 755, 754, 753, 752, 751, 736, 735, 578, 575,
                      573, 498, 490, 485, 480, 477, 404, 401, 393, 340,
                      338, 335, 316, 315, 210, 110, 109, 108, 107, 47]);

    // Hard cap: don't let a hostile server stall the whole refresh batch.
    let deadline = Instant::now() + Duration::from_secs(6);

    // For failure recording we need the server row (reprobes probe known
    // servers; if it vanished mid-flight we just skip the failure row).
    let known_id: Option<i64> = if record_failure {
        sqlx::query_as::<_, (i64,)>("SELECT id FROM servers WHERE ip = $1::inet AND port = $2")
            .bind(ip).bind(port as i32)
            .fetch_optional(pool).await.ok().flatten().map(|(id,)| id)
    } else { None };

    let mut succeeded = false;
    for proto in protocols {
        if respect_stop && state.stop_flag.load(Ordering::SeqCst) { break; }
        if Instant::now() >= deadline { break; }
        match query_server(&addr, proto).await {
            Ok(resp) => {
                state.discovered.fetch_add(1, Ordering::SeqCst);

                let motd = extract_motd(&resp.description);
                let now = chrono::Utc::now();
                // favicon arrives as a base64 data URI — store the raw bytes
                let icon_bytes: Option<Vec<u8>> = resp.favicon.as_deref().and_then(|f| {
                    let b64 = f.rsplit(',').next().unwrap_or(f).trim();
                    base64::engine::general_purpose::STANDARD.decode(b64).ok()
                });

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
                .bind(&motd).bind(icon_bytes)
                .bind(resp.players.online).bind(resp.players.max)
                .bind(resp.latency_ms).bind(now)
                .execute(pool).await;

                if let Err(e) = result { warn!("DB upsert failed for {ip}: {e}"); break; }

                let server_row: Result<(i64,), _> = sqlx::query_as(
                    "SELECT id FROM servers WHERE ip = $1::inet AND port = $2"
                ).bind(ip).bind(port as i32).fetch_one(pool).await;

                let server_id = match server_row { Ok((id,)) => id, Err(_) => break };

                let _ = sqlx::query(
                    "INSERT INTO scan_history (server_id, version_name, motd, \
                     players_online, players_max, latency_ms) \
                     VALUES ($1, $2, $3, $4, $5, $6)"
                ).bind(server_id).bind(&resp.version.name).bind(&motd)
                .bind(resp.players.online)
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
                succeeded = true;
                break;
            }
            Err(e) => {
                if matches!(&e, mc_proto::error::Error::Timeout) { break; }
                continue;
            }
        }
    }

    // Record failed reprobe attempts so dead servers are visible in history.
    if !succeeded && record_failure {
        if let Some(id) = known_id {
            let _ = sqlx::query(
                "INSERT INTO scan_history (server_id, success) VALUES ($1, FALSE)"
            ).bind(id).execute(pool).await;
        }
    }

    succeeded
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
    fn test_excluded_blocks() {
        // DoD /8s
        assert!(is_excluded_block(ip_to_u32(6, 0, 0, 1)));
        assert!(is_excluded_block(ip_to_u32(214, 10, 20, 30)));
        // 0/8, 127/8, 10/8
        assert!(is_excluded_block(ip_to_u32(0, 1, 2, 3)));
        assert!(is_excluded_block(ip_to_u32(127, 0, 0, 1)));
        assert!(is_excluded_block(ip_to_u32(10, 0, 0, 1)));
        assert!(is_excluded_block(ip_to_u32(10, 255, 255, 255)));
        // 172.16.0.0/12 (second octet 16-31)
        assert!(is_excluded_block(ip_to_u32(172, 16, 0, 0)));
        assert!(is_excluded_block(ip_to_u32(172, 31, 255, 255)));
        // 172.32 is NOT in the block
        assert!(!is_excluded_block(ip_to_u32(172, 32, 0, 1)));
        // normal unicast stays
        assert!(!is_excluded_block(ip_to_u32(1, 2, 3, 4)));
        assert!(!is_excluded_block(ip_to_u32(192, 168, 1, 1)));
        assert!(!is_excluded_block(ip_to_u32(223, 255, 255, 255)));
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
