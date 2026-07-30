use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use byteorder::{BigEndian, ReadBytesExt, WriteBytesExt};
use tokio::sync::mpsc;
use tracing::{info, warn};

const BATCH_SIZE: usize = 65536;
const TX_BUF_SIZE: usize = 1024;
const ETH_HDR: usize = 14;
const IP_HDR: usize = 20;
const TCP_HDR: usize = 20;
const PACKET_SIZE: usize = ETH_HDR + IP_HDR + TCP_HDR;

static IP_ID: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);

pub struct RawScanConfig {
    pub start_ip: u32,
    pub end_ip: u32,
    pub port: u16,
    pub rate: u32,
    pub iface: String,
    pub src_ip: u32,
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
    sum = sum.wrapping_add((src >> 16) as u32);
    sum = sum.wrapping_add((src & 0xFFFF) as u32);
    sum = sum.wrapping_add((dst >> 16) as u32);
    sum = sum.wrapping_add((dst & 0xFFFF) as u32);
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

// ── Packet builder ──

fn build_syn(
    src_mac: &[u8; 6], dst_mac: &[u8; 6],
    src_ip: u32, dst_ip: u32,
    src_port: u16, dst_port: u16,
    seq: u32,
) -> [u8; PACKET_SIZE] {
    let mut b = [0u8; PACKET_SIZE];
    // Ethernet
    b[0..6].copy_from_slice(dst_mac);
    b[6..12].copy_from_slice(src_mac);
    b[12..14].copy_from_slice(&[0x08, 0x00]);
    // IP
    b[14] = 0x45;
    b[15] = 0x00;
    (&mut b[16..18]).write_u16::<BigEndian>(40).unwrap();
    (&mut b[18..20]).write_u16::<BigEndian>(IP_ID.fetch_add(1, Ordering::Relaxed)).unwrap();
    b[20..22].copy_from_slice(&[0x40, 0x00]);
    b[22] = 64;
    b[23] = 6;
    (&mut b[26..30]).write_u32::<BigEndian>(src_ip).unwrap();
    (&mut b[30..34]).write_u32::<BigEndian>(dst_ip).unwrap();
    let ck = ipv4_checksum(&b[14..34]);
    (&mut b[24..26]).write_u16::<BigEndian>(ck).unwrap();
    // TCP
    (&mut b[34..36]).write_u16::<BigEndian>(src_port).unwrap();
    (&mut b[36..38]).write_u16::<BigEndian>(dst_port).unwrap();
    (&mut b[38..42]).write_u32::<BigEndian>(seq).unwrap();
    (&mut b[42..46]).write_u32::<BigEndian>(0).unwrap();
    b[46] = 0x50;
    b[47] = 0x02; // SYN
    (&mut b[48..50]).write_u16::<BigEndian>(65535).unwrap();
    b[52..54].copy_from_slice(&[0x00, 0x00]);
    let ck = tcp_checksum(src_ip, dst_ip, &b[34..54]);
    (&mut b[50..52]).write_u16::<BigEndian>(ck).unwrap();
    b
}

// ── Interface helpers ──

fn get_mac(iface: &str) -> Option<[u8; 6]> {
    let data = std::fs::read_to_string(format!("/sys/class/net/{iface}/address")).ok()?;
    let s = data.trim();
    let mut mac = [0u8; 6];
    for (i, b) in s.split(':').enumerate().take(6) {
        mac[i] = u8::from_str_radix(b, 16).ok()?;
    }
    Some(mac)
}

fn mk_filter(code: u32, jt: u8, jf: u8, k: u32) -> libc::sock_filter {
    libc::sock_filter { code: code as u16, jt, jf, k }
}

fn bpf_filter_code(port: u16) -> Vec<libc::sock_filter> {
    vec![
        mk_filter(libc::BPF_LD | libc::BPF_W | libc::BPF_LEN, 0, 0, 0),
        mk_filter(libc::BPF_JMP | libc::BPF_JGE | libc::BPF_K, 7, 0, 54),
        mk_filter(libc::BPF_LD | libc::BPF_H | libc::BPF_ABS, 0, 0, 12),
        mk_filter(libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K, 5, 0, 0x0800),
        mk_filter(libc::BPF_LD | libc::BPF_B | libc::BPF_ABS, 0, 0, 23),
        mk_filter(libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K, 3, 0, 6),
        mk_filter(libc::BPF_LD | libc::BPF_B | libc::BPF_ABS, 0, 0, 33),
        mk_filter(libc::BPF_JMP | libc::BPF_JSET | libc::BPF_K, 1, 0, 0x12),
        mk_filter(libc::BPF_LD | libc::BPF_H | libc::BPF_ABS, 0, 0, 36),
        mk_filter(libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K, 1, 0, port as u32),
        mk_filter(libc::BPF_RET | libc::BPF_K, 0, 0, 65535),
        mk_filter(libc::BPF_RET | libc::BPF_K, 0, 0, 0),
    ]
}

/// Attach a BPF filter to a raw socket to receive SYN-ACK packets.
/// Must be called before any .await since sock_fprog contains a raw pointer.
fn setup_bpf(rx_sock: i32, port: u16) {
    let filter_code = bpf_filter_code(port);
    let prog = libc::sock_fprog {
        len: filter_code.len() as u16,
        filter: filter_code.as_ptr() as *mut libc::sock_filter,
    };
    unsafe {
        libc::setsockopt(rx_sock, libc::SOL_SOCKET, libc::SO_ATTACH_FILTER,
            &prog as *const _ as *const libc::c_void,
            std::mem::size_of::<libc::sock_fprog>() as u32);
        let tv = libc::timeval { tv_sec: 0, tv_usec: 100_000 };
        libc::setsockopt(rx_sock, libc::SOL_SOCKET, libc::SO_RCVTIMEO,
            &tv as *const _ as *const libc::c_void,
            std::mem::size_of::<libc::timeval>() as u32);
    }
    // prog.filter is consumed by kernel — the local variables drop safely after
}

// ── Main scanner ──

pub async fn run_raw_scanner(
    config: RawScanConfig,
    stop_flag: Arc<AtomicBool>,
    found_tx: mpsc::Sender<String>,
) {
    info!(
        "Raw SYN scanner: {} -> {} port {}, rate={} pkt/s, iface={}",
        ip_to_str(config.start_ip), ip_to_str(config.end_ip),
        config.port, config.rate, config.iface,
    );

    let src_mac = get_mac(&config.iface).unwrap_or([0u8; 6]);
    let dst_mac = [0xFFu8; 6];

    let tx_sock = unsafe {
        let fd = libc::socket(libc::AF_PACKET, libc::SOCK_RAW, (libc::ETH_P_ALL as u16).to_be() as i32);
        if fd < 0 { warn!("TX socket failed — need CAP_NET_RAW"); return; }
        fd
    };
    let rx_sock = unsafe {
        let fd = libc::socket(libc::AF_PACKET, libc::SOCK_RAW, (libc::ETH_P_IP as u16).to_be() as i32);
        if fd < 0 { warn!("RX socket failed"); return; }
        fd
    };

    // BPF — must be done before any .await (raw pointer in sock_fprog)
    setup_bpf(rx_sock, config.port);

    let mut permutor = IpPermutor::new(config.start_ip, config.end_ip);
    let mut seq = 12345u32;
    let mut sport = 30000u16;
    let mut found_set = std::collections::HashSet::new();
    let mut total_sent = 0u64;
    let mut total_found = 0u64;
    let mut last_report = Instant::now();
    let batch_ival = Duration::from_secs_f64(BATCH_SIZE as f64 / config.rate as f64);
    let mut batch_buf = Vec::with_capacity(TX_BUF_SIZE);

    let addr = libc::sockaddr_ll {
        sll_family: libc::AF_PACKET as u16,
        sll_protocol: (libc::ETH_P_ALL as u16).to_be(),
        sll_ifindex: 0,
        sll_hatype: 0,
        sll_pkttype: 0,
        sll_halen: 6,
        sll_addr: [0xFF; 8],
    };

    while !stop_flag.load(Ordering::SeqCst) {
        let batch_start = Instant::now();
        batch_buf.clear();

        for _ in 0..BATCH_SIZE.min(TX_BUF_SIZE) {
            match permutor.next() {
                Some(ip) => {
                    let pkt = build_syn(&src_mac, &dst_mac, config.src_ip, ip, sport, config.port, seq);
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

        for pkt in &batch_buf {
            if stop_flag.load(Ordering::SeqCst) { break; }
            unsafe {
                libc::sendto(tx_sock, pkt.as_ptr() as *const libc::c_void, PACKET_SIZE, 0,
                    &addr as *const _ as *const libc::sockaddr,
                    std::mem::size_of::<libc::sockaddr_ll>() as u32);
            }
        }
        total_sent += batch_buf.len() as u64;

        drain_rx(rx_sock, &mut found_set, &mut total_found, &found_tx, config.port);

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
    tx: &mpsc::Sender<String>,
    port: u16,
) {
    let mut buf = [0u8; 128];
    for _ in 0..1024 {
        let n = unsafe {
            libc::recvfrom(rx_sock, buf.as_mut_ptr() as *mut libc::c_void, 128, 0,
                std::ptr::null_mut(), std::ptr::null_mut())
        };
        if n <= 0 { break; }
        if (n as usize) < 38 { continue; }
        let src_ip = (&buf[26..30]).read_u32::<BigEndian>().unwrap();
        let tcp_flags = buf[33];
        if tcp_flags & 0x12 != 0x12 { continue; }
        let dst_port = (&buf[36..38]).read_u16::<BigEndian>().unwrap();
        if dst_port != port { continue; }
        if found.insert(src_ip) {
            *total += 1;
            let _ = tx.try_send(ip_to_str(src_ip));
        }
    }
}

fn ip_to_str(v: u32) -> String {
    format!("{}.{}.{}.{}", v >> 24, (v >> 16) & 0xFF, (v >> 8) & 0xFF, v & 0xFF)
}

fn ip_to_u32(a: u8, b: u8, c: u8, d: u8) -> u32 {
    ((a as u32) << 24) | ((b as u32) << 16) | ((c as u32) << 8) | (d as u32)
}

// ── Tests ──

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_permutor() {
        let mut p = IpPermutor::new(ip_to_u32(10,0,0,0), ip_to_u32(10,0,0,10));
        let mut seen = std::collections::HashSet::new();
        while let Some(ip) = p.next() {
            assert!(seen.insert(ip), "dupe {ip}");
        }
        assert_eq!(seen.len(), 10);
    }

    #[test]
    fn test_syn_packet() {
        let sm = [0x00, 0x11, 0x22, 0x33, 0x44, 0x55];
        let dm = [0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB];
        let pkt = build_syn(&sm, &dm, 0xC0A80001, 0x0A000001, 40000, 25565, 100);
        assert_eq!(pkt.len(), 54);
        assert_eq!(&pkt[0..6], &dm);
        assert_eq!(&pkt[6..12], &sm);
        assert_eq!(pkt[23], 6);
        assert_eq!(pkt[47], 0x02);
    }

    #[test]
    fn test_checksum_not_zero() {
        let tcp = [0u8; 20];
        let ck = tcp_checksum(0xC0A80001, 0x0A000001, &tcp);
        assert_ne!(ck, 0);
    }

    #[test]
    fn test_mac() {
        let _ = get_mac("lo");
    }
}
