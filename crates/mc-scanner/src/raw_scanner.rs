use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use byteorder::{BigEndian, ReadBytesExt, WriteBytesExt};
use tracing::{info, warn};

use crate::scanner::{is_dod_block, IpChannel};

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

// ── Packet builder (IP + TCP only — kernel adds Ethernet) ──

fn build_syn(src_ip: u32, dst_ip: u32, src_port: u16, dst_port: u16, seq: u32) -> [u8; 40] {
    let mut b = [0u8; 40];
    // IP header (20 bytes)
    b[0] = 0x45;
    b[1] = 0x00;
    (&mut b[2..4]).write_u16::<BigEndian>(40).unwrap();
    (&mut b[4..6]).write_u16::<BigEndian>(IP_ID.fetch_add(1, Ordering::Relaxed)).unwrap();
    b[6..8].copy_from_slice(&[0x40, 0x00]);
    b[8] = 64;
    b[9] = 6;
    (&mut b[12..16]).write_u32::<BigEndian>(src_ip).unwrap();
    (&mut b[16..20]).write_u32::<BigEndian>(dst_ip).unwrap();
    let ck = ipv4_checksum(&b[..20]);
    (&mut b[10..12]).write_u16::<BigEndian>(ck).unwrap();
    // TCP header (20 bytes)
    (&mut b[20..22]).write_u16::<BigEndian>(src_port).unwrap();
    (&mut b[22..24]).write_u16::<BigEndian>(dst_port).unwrap();
    (&mut b[24..28]).write_u32::<BigEndian>(seq).unwrap();
    (&mut b[28..32]).write_u32::<BigEndian>(0).unwrap();
    b[32] = 0x50;
    b[33] = 0x02; // SYN
    (&mut b[34..36]).write_u16::<BigEndian>(65535).unwrap();
    b[38..40].copy_from_slice(&[0x00, 0x00]);
    let ck = tcp_checksum(src_ip, dst_ip, &b[20..40]);
    (&mut b[36..38]).write_u16::<BigEndian>(ck).unwrap();
    b
}

/// Packet size (IP+TCP).
const PACKET_SIZE: usize = 40;

// ── Main scanner ──

pub async fn run_raw_scanner(
    config: RawScanConfig,
    stop_flag: Arc<AtomicBool>,
    ip_chan: Arc<IpChannel>,
) {
    info!(
        "Raw SYN scanner: {} -> {} port {}, rate={} pkt/s",
        ip_to_str(config.start_ip), ip_to_str(config.end_ip),
        config.port, config.rate,
    );

    // TX: raw IP socket, IP_HDRINCL lets us provide our own IP header.
    let tx_sock = unsafe {
        let fd = libc::socket(libc::AF_INET, libc::SOCK_RAW, libc::IPPROTO_RAW);
        if fd < 0 { warn!("TX socket failed — need CAP_NET_RAW"); return; }
        let val: libc::c_int = 1;
        libc::setsockopt(fd, libc::IPPROTO_IP, libc::IP_HDRINCL,
            &val as *const _ as *const libc::c_void,
            std::mem::size_of::<libc::c_int>() as u32);
        fd
    };

    // RX: AF_PACKET to capture incoming SYN-ACKs.
    let rx_sock = unsafe {
        let fd = libc::socket(libc::AF_PACKET, libc::SOCK_RAW, (libc::ETH_P_ALL as u16).to_be() as i32);
        if fd < 0 { warn!("RX socket failed"); return; }
        let tv = libc::timeval { tv_sec: 0, tv_usec: 100_000 };
        libc::setsockopt(fd, libc::SOL_SOCKET, libc::SO_RCVTIMEO,
            &tv as *const _ as *const libc::c_void,
            std::mem::size_of::<libc::timeval>() as u32);
        fd
    };

    let mut permutor = IpPermutor::new(config.start_ip, config.end_ip);
    let mut seq = 12345u32;
    let mut sport = 30000u16;
    let mut found_set = std::collections::HashSet::new();
    let mut total_sent = 0u64;
    let mut total_found = 0u64;
    let mut last_report = Instant::now();
    let batch_size = (config.rate / 10).max(1000) as usize;
    let batch_ival = Duration::from_secs_f64(batch_size as f64 / config.rate as f64);
    let mut batch_buf = Vec::with_capacity(batch_size);

    while !stop_flag.load(Ordering::SeqCst) {
        let batch_start = Instant::now();
        batch_buf.clear();

        for _ in 0..batch_size {
            match permutor.next() {
                Some(ip) => {
                    if is_dod_block(ip) { continue; }
                    let pkt = build_syn(config.src_ip, ip, sport, config.port, seq);
                    batch_buf.push(pkt);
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

        // ── Send entire batch in ONE sendmmsg syscall ──
        let sent = {
            let n = batch_buf.len();
            let mut addrs = Vec::<libc::sockaddr_in>::with_capacity(n);
            let mut iovs = Vec::<libc::iovec>::with_capacity(n);
            for pkt in &batch_buf {
                if stop_flag.load(Ordering::SeqCst) { break; }
                let dst_ip = ((pkt[16] as u32) << 24) | ((pkt[17] as u32) << 16) |
                             ((pkt[18] as u32) << 8) | (pkt[19] as u32);
                addrs.push(libc::sockaddr_in {
                    sin_family: libc::AF_INET as u16, sin_port: 0,
                    sin_addr: libc::in_addr { s_addr: dst_ip.to_be() },
                    sin_zero: [0u8; 8],
                });
                iovs.push(libc::iovec {
                    iov_base: pkt.as_ptr() as *mut libc::c_void,
                    iov_len: PACKET_SIZE,
                });
            }
            let mut msgvec: Vec<libc::mmsghdr> = (0..iovs.len()).map(|i| {
                libc::mmsghdr {
                    msg_hdr: libc::msghdr {
                        msg_name: &mut addrs[i] as *mut _ as *mut libc::c_void,
                        msg_namelen: std::mem::size_of::<libc::sockaddr_in>() as u32,
                        msg_iov: &iovs[i] as *const _ as *mut libc::iovec,
                        msg_iovlen: 1,
                        msg_control: std::ptr::null_mut(),
                        msg_controllen: 0,
                        msg_flags: 0,
                    },
                    msg_len: 0,
                }
            }).collect();
            if msgvec.is_empty() { 0 } else {
                unsafe { libc::sendmmsg(tx_sock, msgvec.as_mut_ptr(), msgvec.len() as u32, 0) }
            }
        };
        if sent > 0 { total_sent += sent as u64; }

        drain_rx(rx_sock, &mut found_set, &mut total_found, &ip_chan, config.port, &config.hosts_found);

        if last_report.elapsed() >= Duration::from_secs(3) {
            info!("Scan: {total_sent} pkts sent, {total_found} hosts found");
            last_report = Instant::now();
        }

        let elapsed = batch_start.elapsed();
        if elapsed < batch_ival {
            tokio::time::sleep(batch_ival - elapsed).await;
        }
    }

    info!("Scanner stopped: sent={total_sent}, found={total_found}");
    unsafe { libc::close(tx_sock); libc::close(rx_sock); }
}


fn drain_rx(
    rx_sock: i32,
    found: &mut std::collections::HashSet<u32>,
    total: &mut u64,
    ip_chan: &Arc<IpChannel>,
    port: u16,
    hosts_found: &Arc<std::sync::atomic::AtomicU64>,
) {
    let mut buf = [0u8; 128];
    for _ in 0..4096 {
        let n = unsafe {
            libc::recvfrom(rx_sock, buf.as_mut_ptr() as *mut libc::c_void, 128, 0,
                std::ptr::null_mut(), std::ptr::null_mut())
        };
        if n <= 0 { break; }
        if (n as usize) < 54 { continue; } // min Ethernet+IP+TCP
        // Check IP protocol = TCP
        if buf[23] != 6 { continue; }
        // Check TCP flags = SYN+ACK (0x12 at L2 offset 47 = 14+20+13)
        if buf[47] & 0x12 != 0x12 { continue; }
        // Check source port = 25565 (L2 offset 34 = 14+20)
        let dport = (&buf[34..36]).read_u16::<BigEndian>().unwrap();
        if dport != port { continue; }
        // Extract source IP (L2 offset 26 = 14+12)
        let src_ip = (&buf[26..30]).read_u32::<BigEndian>().unwrap();
        if found.insert(src_ip) {
            *total += 1;
            hosts_found.fetch_add(1, Ordering::SeqCst);
            ip_chan.queue.lock().unwrap().push_back(ip_to_str(src_ip));
            ip_chan.notify.notify_waiters();
        }
    }
}

fn ip_to_str(v: u32) -> String {
    format!("{}.{}.{}.{}", v >> 24, (v >> 16) & 0xFF, (v >> 8) & 0xFF, v & 0xFF)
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
        let pkt = build_syn(0xC0A80001, 0x0A000001, 40000, 25565, 100);
        assert_eq!(pkt.len(), 40);
        assert_eq!(pkt[9], 6);  // TCP
        assert_eq!(pkt[33], 0x02); // SYN
    }

    #[test]
    fn test_checksum_not_zero() {
        let tcp = [0u8; 20];
        let ck = tcp_checksum(0xC0A80001, 0x0A000001, &tcp);
        assert_ne!(ck, 0);
    }
}
