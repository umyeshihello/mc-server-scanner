use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use byteorder::{BigEndian, ReadBytesExt, WriteBytesExt};
use tracing::{info, warn};

use crate::scanner::{is_excluded_block, IpChannel};

static IP_ID: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);

pub struct RawScanConfig {
    pub start_ip: u32,
    pub end_ip: u32,
    pub port: u16,
    pub rate: u32,
    pub src_ip: u32,
    pub hosts_found: Arc<std::sync::atomic::AtomicU64>,
}

// ── LCG Permutor ──

struct IpPermutor {
    state: u64,
    count: u64,
    start: u64,
    modulus: u64,
    returned: u64,
}

impl IpPermutor {
    fn new(start: u32, end: u32) -> Self {
        let start = start as u64;
        let count = (end as u64).saturating_sub(start);
        let m = count.next_power_of_two().max(1);
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos() as u64;
        Self { state: seed, count, start, modulus: m, returned: 0 }
    }

    fn next(&mut self) -> Option<u32> {
        if self.returned >= self.count { return None; }
        for _ in 0..self.modulus.min(10_000) {
            self.state = self.state.wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let idx = self.state & (self.modulus - 1);
            if idx < self.count {
                self.returned += 1;
                return Some((self.start + idx) as u32);
            }
        }
        None
    }
}

// ── Checksums ──

fn ipv4_checksum(buf: &[u8]) -> u16 {
    let mut sum = 0u32;
    for w in buf.chunks(2) {
        let word = if w.len() == 2 { (w[0] as u16) << 8 | w[1] as u16 }
                   else { (w[0] as u16) << 8 };
        sum = sum.wrapping_add(word as u32);
    }
    while sum >> 16 != 0 { sum = (sum & 0xFFFF) + (sum >> 16); }
    !(sum as u16)
}

fn tcp_checksum(src: u32, dst: u32, tcp: &[u8]) -> u16 {
    let mut sum = 0u32;
    let len = tcp.len() as u32;
    sum = sum.wrapping_add(src >> 16);
    sum = sum.wrapping_add(src & 0xFFFF);
    sum = sum.wrapping_add(dst >> 16);
    sum = sum.wrapping_add(dst & 0xFFFF);
    sum = sum.wrapping_add(6);
    sum = sum.wrapping_add(len);
    for w in tcp.chunks(2) {
        let word = if w.len() == 2 { (w[0] as u16) << 8 | w[1] as u16 }
                   else { (w[0] as u16) << 8 };
        sum = sum.wrapping_add(word as u32);
    }
    while sum >> 16 != 0 { sum = (sum & 0xFFFF) + (sum >> 16); }
    !(sum as u16)
}

fn build_syn_eth(
    src_mac: &[u8; 6], dst_mac: &[u8; 6],
    src_ip: u32, dst_ip: u32,
    src_port: u16, dst_port: u16, seq: u32,
) -> [u8; 54] {
    let mut b = [0u8; 54];
    b[0..6].copy_from_slice(dst_mac);
    b[6..12].copy_from_slice(src_mac);
    b[12..14].copy_from_slice(&[0x08, 0x00]);
    b[14] = 0x45; b[15] = 0x00;
    (&mut b[16..18]).write_u16::<BigEndian>(40).unwrap();
    (&mut b[18..20]).write_u16::<BigEndian>(IP_ID.fetch_add(1, Ordering::Relaxed)).unwrap();
    b[20..22].copy_from_slice(&[0x40, 0x00]);
    b[22] = 64; b[23] = 6;
    (&mut b[26..30]).write_u32::<BigEndian>(src_ip).unwrap();
    (&mut b[30..34]).write_u32::<BigEndian>(dst_ip).unwrap();
    let ck = ipv4_checksum(&b[14..34]);
    (&mut b[24..26]).write_u16::<BigEndian>(ck).unwrap();
    (&mut b[34..36]).write_u16::<BigEndian>(src_port).unwrap();
    (&mut b[36..38]).write_u16::<BigEndian>(dst_port).unwrap();
    (&mut b[38..42]).write_u32::<BigEndian>(seq).unwrap();
    (&mut b[42..46]).write_u32::<BigEndian>(0).unwrap();
    b[46] = 0x50; b[47] = 0x02;
    (&mut b[48..50]).write_u16::<BigEndian>(65535).unwrap();
    let ck = tcp_checksum(src_ip, dst_ip, &b[34..54]);
    (&mut b[50..52]).write_u16::<BigEndian>(ck).unwrap();
    b
}

/// Build a raw IPv4+TCP SYN packet (no ethernet header) for tunnel (tun)
/// interfaces — AF_PACKET on ARPHRD_NONE devices requires sll_halen=0 and an
/// L3-only frame.
fn build_syn_l3(
    src_ip: u32,
    dst_ip: u32,
    src_port: u16,
    dst_port: u16,
    seq: u32,
) -> [u8; 40] {
    let mut b = [0u8; 40];
    // IP header (20 bytes)
    b[0] = 0x45; b[1] = 0x00;
    (&mut b[2..4]).write_u16::<BigEndian>(40).unwrap();
    (&mut b[4..6]).write_u16::<BigEndian>(IP_ID.fetch_add(1, Ordering::Relaxed)).unwrap();
    b[6..8].copy_from_slice(&[0x40, 0x00]); // DF
    b[8] = 64; b[9] = 6;
    (&mut b[12..16]).write_u32::<BigEndian>(src_ip).unwrap();
    (&mut b[16..20]).write_u32::<BigEndian>(dst_ip).unwrap();
    let ck = ipv4_checksum(&b[0..20]);
    (&mut b[10..12]).write_u16::<BigEndian>(ck).unwrap();
    // TCP header (20 bytes)
    (&mut b[20..22]).write_u16::<BigEndian>(src_port).unwrap();
    (&mut b[22..24]).write_u16::<BigEndian>(dst_port).unwrap();
    (&mut b[24..28]).write_u32::<BigEndian>(seq).unwrap();
    (&mut b[28..32]).write_u32::<BigEndian>(0).unwrap();
    b[32] = 0x50; b[33] = 0x02; // data offset 5, SYN
    (&mut b[34..36]).write_u16::<BigEndian>(65535).unwrap();
    let ck = tcp_checksum(src_ip, dst_ip, &b[20..40]);
    (&mut b[36..38]).write_u16::<BigEndian>(ck).unwrap();
    b
}

const ETH_PKT_SIZE: usize = 54;
const L3_PKT_SIZE: usize = 40;

// ── Gateway / MAC helpers ──

fn get_gateway_ip() -> Option<String> {
    let data = std::fs::read_to_string("/proc/net/route").ok()?;
    for line in data.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 && parts[1] == "00000000" {
            let gw = u32::from_str_radix(parts[2], 16).ok()?;
            let ip = gw.to_le_bytes();
            return Some(format!("{}.{}.{}.{}", ip[0], ip[1], ip[2], ip[3]));
        }
    }
    None
}

fn resolve_gateway_mac(gw_ip: &str) -> Option<[u8; 6]> {
    if let Ok(data) = std::fs::read_to_string("/proc/net/arp") {
        for line in data.lines().skip(1) {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 4 && p[0] == gw_ip && p[3].len() == 17 && p[3] != "00:00:00:00:00:00" {
                let mac: Vec<u8> = p[3].split(':').filter_map(|x| u8::from_str_radix(x, 16).ok()).collect();
                if mac.len() == 6 { let mut a = [0u8; 6]; a.copy_from_slice(&mac); return Some(a); }
            }
        }
    }
    let _ = std::process::Command::new("ping")
        .args(["-c", "1", "-W", "1", gw_ip])
        .output();
    std::thread::sleep(Duration::from_millis(300));
    if let Ok(data) = std::fs::read_to_string("/proc/net/arp") {
        for line in data.lines().skip(1) {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 4 && p[0] == gw_ip && p[3].len() == 17 && p[3] != "00:00:00:00:00:00" {
                let mac: Vec<u8> = p[3].split(':').filter_map(|x| u8::from_str_radix(x, 16).ok()).collect();
                if mac.len() == 6 { let mut a = [0u8; 6]; a.copy_from_slice(&mac); return Some(a); }
            }
        }
    }
    None
}

fn get_src_mac(iface: &str) -> Option<[u8; 6]> {
    let path = format!("/sys/class/net/{iface}/address");
    let data = std::fs::read_to_string(&path).ok()?;
    let mac: Vec<u8> = data.trim().split(':').filter_map(|x| u8::from_str_radix(x, 16).ok()).collect();
    if mac.len() == 6 { let mut a = [0u8; 6]; a.copy_from_slice(&mac); return Some(a); }
    None
}

fn get_iface_index(iface: &str) -> u32 {
    let c = std::ffi::CString::new(iface).ok();
    c.and_then(|c| unsafe {
        let idx = libc::if_nametoindex(c.as_ptr());
        if idx > 0 { Some(idx) } else { None }
    }).unwrap_or(0)
}

fn detect_iface_name() -> String {
    // Explicit override wins — used when the scanner runs inside gluetun's
    // network namespace (SCAN_IFACE=tun0).
    if let Ok(iface) = std::env::var("SCAN_IFACE") {
        if !iface.is_empty() { return iface; }
    }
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

/// Get the IPv4 address assigned to an interface via SIOCGIFADDR.
pub(crate) fn iface_ipv4(iface: &str) -> Option<u32> {
    unsafe {
        let fd = libc::socket(libc::AF_INET, libc::SOCK_DGRAM, 0);
        if fd < 0 { return None; }
        let mut ifr: libc::ifreq = std::mem::zeroed();
        let cname = std::ffi::CString::new(iface).ok()?;
        let name_len = iface.len().min(libc::IFNAMSIZ - 1);
        std::ptr::copy_nonoverlapping(
            cname.as_ptr(),
            ifr.ifr_name.as_mut_ptr(),
            name_len,
        );
        let ret = libc::ioctl(fd, libc::SIOCGIFADDR, &mut ifr);
        libc::close(fd);
        if ret != 0 { return None; }
        let sin = &ifr.ifr_ifru.ifru_addr as *const libc::sockaddr as *const libc::sockaddr_in;
        Some(u32::from_be((*sin).sin_addr.s_addr))
    }
}

fn ip_to_str(v: u32) -> String {
    format!("{}.{}.{}.{}", v >> 24, (v >> 16) & 0xFF, (v >> 8) & 0xFF, v & 0xFF)
}

// ── Main scanner (sync, runs on spawn_blocking thread) ──

pub fn run_raw_scanner_blocking(
    config: RawScanConfig,
    stop_flag: Arc<AtomicBool>,
    ip_chan: Arc<IpChannel>,
) {
    let iface = detect_iface_name();
    let iface_idx = get_iface_index(&iface);
    // tun interfaces are ARPHRD_NONE (type 65534) — no L2 header, no MACs.
    // AF_PACKET on them requires sll_halen=0 and raw IP frames.
    let iface_type = std::fs::read_to_string(format!("/sys/class/net/{iface}/type"))
        .ok()
        .and_then(|t| t.trim().parse::<u32>().ok())
        .unwrap_or(1);
    let l3_mode = iface_type != 1;
    let src_mac = if !l3_mode { get_src_mac(&iface).unwrap_or([0u8; 6]) } else { [0u8; 6] };
    let gw_ip = if !l3_mode { get_gateway_ip().unwrap_or_default() } else { String::new() };
    let dst_mac = if !l3_mode {
        resolve_gateway_mac(&gw_ip).unwrap_or([0xFFu8; 6])
    } else { [0u8; 6] };
    info!(
        "AF_PACKET on {iface} idx={iface_idx} l3_mode={l3_mode} src={}",
        ip_to_str(config.src_ip)
    );

    if !l3_mode && dst_mac == [0xFFu8; 6] {
        warn!("Gateway MAC not resolved, AF_PACKET won't route through gateway");
    }

    let tx_sock = unsafe {
        let fd = libc::socket(libc::AF_PACKET, libc::SOCK_RAW, (libc::ETH_P_ALL as u16).to_be() as i32);
        if fd < 0 { warn!("TX socket failed"); return; }
        fd
    };

    let rx_sock = unsafe {
        let fd = libc::socket(libc::AF_PACKET, libc::SOCK_RAW, (libc::ETH_P_ALL as u16).to_be() as i32);
        if fd < 0 { warn!("RX socket failed"); return; }
        let flags = libc::fcntl(fd, libc::F_GETFL, 0);
        libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
        fd
    };

    let dst_ll = libc::sockaddr_ll {
        sll_family: libc::AF_PACKET as u16,
        sll_protocol: (libc::ETH_P_ALL as u16).to_be(),
        sll_ifindex: iface_idx as i32,
        sll_hatype: 0, sll_pkttype: 0,
        sll_halen: if l3_mode { 0 } else { 6 },
        sll_addr: if l3_mode {
            [0u8; 8]
        } else {
            [dst_mac[0], dst_mac[1], dst_mac[2], dst_mac[3], dst_mac[4], dst_mac[5], 0, 0]
        },
    };
    let pkt_size = if l3_mode { L3_PKT_SIZE } else { ETH_PKT_SIZE };

    let mut permutor = IpPermutor::new(config.start_ip, config.end_ip);
    let mut seq = 12345u32;
    let mut sport = 30000u16;
    let mut found_set = std::collections::HashSet::new();
    let mut total_sent = 0u64;
    let mut total_found = 0u64;
    let mut prev_sent = 0u64;
    let mut last_report = Instant::now();
    let batch_size = (config.rate / 10).max(1000) as usize;
    let batch_ival_ns = (batch_size as f64 / config.rate as f64 * 1_000_000_000.0) as u64;
    let mut batch_buf = Vec::with_capacity(batch_size);

    loop {
        if stop_flag.load(Ordering::SeqCst) { break; }
        let batch_start = Instant::now();
        batch_buf.clear();

        for _ in 0..batch_size {
            // Retry until we get a non-DoD IP (or the range is exhausted)
            let ip = loop {
                match permutor.next() {
                    Some(ip) if !is_excluded_block(ip) => break Some(ip),
                    Some(_) => continue, // DoD block — skip and retry
                    None => break None,  // range exhausted
                }
            };
            match ip {
                Some(ip) => {
                    if l3_mode {
                        let mut pkt = [0u8; ETH_PKT_SIZE];
                        pkt[..L3_PKT_SIZE].copy_from_slice(
                            &build_syn_l3(config.src_ip, ip, sport, config.port, seq),
                        );
                        batch_buf.push(pkt);
                    } else {
                        batch_buf.push(build_syn_eth(&src_mac, &dst_mac, config.src_ip, ip, sport, config.port, seq));
                    }
                    seq = seq.wrapping_add(1);
                    sport = sport.wrapping_add(1);
                    if sport < 1024 { sport = 30000; }
                }
                None => {
                    info!("Cycle complete: sent={total_sent}, found={total_found}");
                    permutor = IpPermutor::new(config.start_ip, config.end_ip);
                    break;
                }
            }
        }

        if batch_buf.is_empty() { continue; }

        let batch_n = batch_buf.len();
        // Build msghdr array once
        let mut iovs = Vec::<libc::iovec>::with_capacity(batch_n);
        for pkt in &batch_buf {
            if stop_flag.load(Ordering::SeqCst) { break; }
            iovs.push(libc::iovec { iov_base: pkt.as_ptr() as *mut libc::c_void, iov_len: pkt_size });
        }
        if !iovs.is_empty() {
            let mut msgvec: Vec<libc::mmsghdr> = iovs.iter().map(|iov| {
                libc::mmsghdr {
                    msg_hdr: libc::msghdr {
                        msg_name: &dst_ll as *const _ as *mut libc::c_void,
                        msg_namelen: std::mem::size_of::<libc::sockaddr_ll>() as u32,
                        msg_iov: iov as *const _ as *mut libc::iovec,
                        msg_iovlen: 1,
                        msg_control: std::ptr::null_mut(),
                        msg_controllen: 0,
                        msg_flags: 0,
                    },
                    msg_len: 0,
                }
            }).collect();
            // Sendmmsg may return fewer than requested if the TX ring is full.
            // Retry until all are sent or stop is requested.
            let mut remaining = msgvec.len();
            while remaining > 0 {
                if stop_flag.load(Ordering::SeqCst) { break; }
                let start_idx = msgvec.len() - remaining;
                let n = unsafe {
                    libc::sendmmsg(tx_sock,
                        msgvec.as_mut_ptr().add(start_idx),
                        remaining as u32, 0)
                };
                if n <= 0 {
                    if n == 0 { break; }
                    // EAGAIN etc — small yield then retry
                    std::thread::sleep(Duration::from_micros(100));
                    continue;
                }
                total_sent += n as u64;
                remaining -= n as usize;
            }
        }

        // Non-blocking drain — only real SYN-ACKs (loopback filtered by kernel)
        drain_rx_nonblock(rx_sock, &mut found_set, &mut total_found, &ip_chan, config.port, &config.hosts_found, l3_mode);

        // 3-second progress report with rolling pkt/s
        let report_elapsed = last_report.elapsed();
        if report_elapsed >= Duration::from_secs(3) {
            let delta = total_sent - prev_sent;
            let rate = delta as f64 / report_elapsed.as_secs_f64();
            info!("Scan: {total_sent} pkts sent ({rate:.0}/s), {total_found} hosts found");
            last_report = Instant::now();
            prev_sent = total_sent;
        }

        // Rate limiter sleep
        let elapsed_ns = batch_start.elapsed().as_nanos() as u64;
        if elapsed_ns < batch_ival_ns {
            std::thread::sleep(Duration::from_nanos(batch_ival_ns - elapsed_ns));
        }
    }

    info!("Scanner stopped: sent={total_sent}, found={total_found}");
    unsafe { libc::close(tx_sock); libc::close(rx_sock); }
}

fn drain_rx_nonblock(
    rx_sock: i32,
    found: &mut std::collections::HashSet<u32>,
    total: &mut u64,
    ip_chan: &Arc<IpChannel>,
    port: u16,
    hosts_found: &Arc<std::sync::atomic::AtomicU64>,
    l3_mode: bool,
) {
    let mut buf = [0u8; 128];
    // L2 (ethernet) frames have the IP header at offset 14; L3 (tun) packets
    // start at offset 0.
    let off = if l3_mode { 0usize } else { 14usize };
    let min_len = if l3_mode { 40 } else { 54 };
    for _ in 0..4096 {
        let n = unsafe {
            libc::recvfrom(rx_sock, buf.as_mut_ptr() as *mut libc::c_void, 128, 0,
                std::ptr::null_mut(), std::ptr::null_mut())
        };
        if n < 0 { break; }
        if (n as usize) < min_len { continue; }
        if buf[off + 9] != 6 { continue; }          // IP protocol = TCP
        if buf[off + 33] & 0x12 != 0x12 { continue; } // SYN-ACK flags
        let dport = (&buf[off + 20..off + 22]).read_u16::<BigEndian>().unwrap();
        if dport != port { continue; }
        let src_ip = (&buf[off + 12..off + 16]).read_u32::<BigEndian>().unwrap();
        if found.insert(src_ip) {
            *total += 1;
            hosts_found.fetch_add(1, Ordering::SeqCst);
            ip_chan.queue.lock().unwrap().push_back(ip_to_str(src_ip));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip_to_u32(a: u8, b: u8, c: u8, d: u8) -> u32 {
        ((a as u32) << 24) | ((b as u32) << 16) | ((c as u32) << 8) | (d as u32)
    }

    #[test]
    fn test_permutor() {
        let mut p = IpPermutor::new(ip_to_u32(10,0,0,0), ip_to_u32(10,0,0,10));
        let mut seen = std::collections::HashSet::new();
        while let Some(ip) = p.next() { assert!(seen.insert(ip), "dupe {ip}"); }
        assert_eq!(seen.len(), 10);
    }

    #[test]
    fn test_syn_packet() {
        let pkt = build_syn_eth(
            &[0x00,0x11,0x22,0x33,0x44,0x55],
            &[0x66,0x77,0x88,0x99,0xAA,0xBB],
            0xC0A80001, 0x0A000001, 40000, 25565, 100,
        );
        assert_eq!(pkt.len(), 54);
        assert_eq!(pkt[47], 0x02);
    }
}
