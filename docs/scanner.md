# Scanner Architecture

## Overview

The scanner works in two phases connected by a Tokio `mpsc` channel:

```
SYN Scanner (producer)  ──[found_tx]──>  Probe Workers (consumer)  ──> PostgreSQL
     raw_scanner.rs                           scanner.rs                    db.rs
```

## Phase 1: Raw SYN Scan (`raw_scanner.rs`)

### Socket Setup

The scanner opens **two** raw sockets:

**TX socket** — `AF_INET` + `SOCK_RAW` + `IPPROTO_RAW` with `IP_HDRINCL`:
- The kernel handles Ethernet framing and ARP resolution (route to gateway MAC)
- We provide our own IP + TCP headers
- `sendto()` uses `sockaddr_in` with the destination IP — kernel routes it

**RX socket** — `AF_PACKET` + `SOCK_RAW` + `ETH_P_ALL`:
- Receives ALL Ethernet frames on the interface
- No BPF filter — `drain_rx()` parses every packet inline
- 100ms receive timeout via `SO_RCVTIMEO`

### Packet Construction

Each SYN packet is 40 bytes (no Ethernet header):

```
IP header (20 bytes):
  0x45  | 0x00  | total_length(40) | id | 0x4000 (DF) | ttl(64) | protocol(6)
  src_ip(4) | dst_ip(4) | checksum(2)

TCP header (20 bytes):
  src_port(2) | dst_port(2) | seq_num(4) | ack=0 | data_offset=5 | flags=0x02(SYN)
  window=65535 | checksum(2) | urgent=0
```

- Source port wraps from 30000, skipping <1024
- Sequence number increments per packet
- IP ID is atomically incremented per packet

### Rate Limiting

- `BATCH_SIZE = 65536` packets per batch
- Batch interval = `BATCH_SIZE / config.rate` (e.g. 65536/10000 ≈ 6.5s)
- After sending a batch + draining RX, sleeps for `batch_ival - elapsed`

### LCG Permutor (`IpPermutor`)

Randomly permutes the scan range to avoid sequential detection:

```
state = state.wrapping_mul(6364136223846793005)
       .wrapping_add(1442695040888963407)
index = state & (modulus - 1)   // modulus is next power of 2 ≥ count
```

- `modulus` = next power of 2 ≥ range count (e.g. 3.7B → 2^32 = 4.29B)
- Accepts `index` if `index < count`, else retries (up to 10k attempts)
- On cycle completion, creates a new `IpPermutor` with a fresh seed

### IP Exclusions

The `is_dod_block()` function skips 17 DoD /8 ranges:
`6, 7, 11, 21, 22, 26, 28, 29, 30, 33, 40, 44, 50, 55, 56, 214, 215`
Called inline during the batch-building loop — excluded IPs never get a packet built.

### Receive Path (`drain_rx`)

Reads up to 4096 packets from the RX socket per drain cycle:

```
offset  0-13:  Ethernet header (14 bytes)
offset 14-33:  IP header (20 bytes)
offset 34-53:  TCP header (20 bytes)
```

Filter chain:
1. `buf[23] != 6` → skip (not TCP)
2. `buf[47] & 0x12 != 0x12` → skip (not SYN+ACK)
   - offset 47 = 14 (eth) + 20 (ip) + 13 (tcp_flags)
3. `buf[34..36] != port` → skip (not from our target port)
   - offset 34 = 14 (eth) + 20 (ip) + 0 (tcp_src_port)
4. `found.insert(src_ip)` → new discovery → send via `found_tx`

## Phase 2: Probe Workers (`scanner.rs`)

### `run_scanner()`

- Resets state counters (`servers_scanned`, `discovered`, `is_running`)
- Starts the raw SYN scanner as a Tokio task (producer)
- Starts probe workers as a Tokio task (consumer)
- Waits on both via `tokio::join!`

### `probe_task()`

- Receives IPs from `found_rx` channel (capacity 10,000)
- Uses a semaphore to limit concurrent probes (`probe_concurrency`, default 50)
- Spawns each probe as a Tokio task
- Maintains a handle list, pruning finished handles every `concurrency * 2` tasks

### `probe_one()`

For each discovered IP, attempts a Minecraft protocol handshake:

1. Increments `servers_scanned`
2. Parses `ip:port` into `SocketAddr`
3. Tries protocol versions in descending order from newest to oldest:

```
[776, 775, 774, 773, 772, 771, 770, 769, 768, 767,
 766, 765, 764, 763, 762, 761, 760, 759, 758, 757,
 ...
 47]
```

4. On success (`query_server` returns `Ok`):
   - Increments `discovered`
   - UPSERTS into `servers` table (ON CONFLICT updates `last_seen`)
   - Inserts into `scan_history`
   - Inserts each player sample into `player_samples`
   - Logs the result with version, player count, and latency

5. On `Timeout` error → silent return (no DB update)
6. On other errors → `continue` to try next protocol

## Source IP Detection (`detect_iface()`)

Reads `/proc/net/fib_trie` to find the first non-loopback, non-private `/32 host LOCAL` IP:

- Skips `127.x.x.x`, `10.x.x.x`, `172.16-31.x.x`, `192.168.x.x`, `0.0.0.0`
- Returns the first public IP found
- Also detects the interface name from `/proc/net/route` for logging

## Background Refresh (`refresh_all_servers()`)

- Runs every 6 hours in a Tokio task
- Reads all servers ordered by `last_seen ASC`
- Re-probes each via `probe_one()` with a 100ms delay between probes
- Offline servers: no DB update (stale `last_seen` persists, server stays in DB)
