# Minecraft Protocol Library (`mc-proto`)

## Overview

`mc-proto` is a minimal async Minecraft protocol implementation in Rust. It handles
the Server List Ping handshake (protocol state `1`) for discovering server metadata.

## Codec (`codec.rs`)

### VarInt Encoding

Minecraft uses a variable-length integer format (similar to LEB128 but with 7-bit
segments and a 1-bit continuation flag):

```
value = 0x000000A5
bytes = [0xA5, 0x01]
```

- `write_varint(w, value)` — writes signed 32-bit value as unsigned VarInt
- `read_varint(r)` — reads a VarInt, up to 5 bytes, raises `Protocol` error on overflow
- Uses `u32` shift (not `i32`) to handle negative protocol IDs correctly

### String Encoding

- Length-prefixed with a VarInt (max 65535 bytes)
- `read_string(r)` — reads VarInt length, reads that many bytes, decodes UTF-8
- `send_string(w, s)` — writes VarInt length + UTF-8 bytes

### Packet Format

```
[VarInt: packet_length] [VarInt: packet_id] [payload ...]
```

- `send_packet(w, pid, data)` — writes length prefix + packet ID + payload
- `read_packet(r)` — reads length prefix, then reads that many bytes

### Byte Reading

- `read_bytes(r, len)` — reads exactly `len` bytes, returns `Vec<u8>`
- Used for reading the full status response after length-prefix

## Probe (`probe.rs`)

### Server List Ping Flow

The probe follows the Minecraft protocol's Server List Ping (SLP):

```
Client → Server:  [Handshake Packet]
  Protocol Version = -1 (auto-detect)
  Server Address = target IP (string)
  Server Port = target port (u16)
  Next State = 1 (status)

Client → Server:  [Request Packet]
  Packet ID = 0x00
  Empty payload

Server → Client:  [Response Packet]
  Packet ID = 0x00
  JSON string payload containing server metadata
```

### Handshake Construction

```rust
fn build_handshake(addr, port) → Vec<u8>
```

1. Concatenate: protocol_version(-1 as VarInt) + addr + port(u16 BE) + next_state(1 as VarInt)
2. Wrap in a packet with PID=0x00
3. Prepend with VarInt length

### Request Construction

```rust
fn build_request() → Vec<u8>
```

- Empty 1-byte payload (0x00 as VarInt = single byte)
- Wrapped in packet PID=0x00 with length prefix

### Response Parsing

```rust
fn read_status_response(r) → Result<StatusResponse>
```

Field | Type | Description
------|------|------------
`version.name` | String | e.g. "Paper 1.21.1"
`version.protocol` | i32 | Protocol version number
`players.max` | i32 | Max player slots
`players.online` | i32 | Current online count
`players.sample` | Option<Vec<Player>> | Player sample (name + UUID)
`description` | NBT/JSON | Server MOTD
`favicon` | Option<String> | Base64 PNG icon (data: URL)
`latency_ms` | f64 | Round-trip time (set by probe)

### Query Execution

```rust
pub async fn query_server(addr, protocol_version) → Result<StatusResponse>
```

1. Opens TCP connection with 5-second timeout
2. Sends handshake + request
3. Reads response packet
4. Parses JSON (with duplicate-key handling for NBT-style JSON)
5. Extracts MOTD from nested `text` fields
6. Returns `StatusResponse` with measured latency

## Error Handling (`error.rs`)

```rust
pub enum Error {
    Io(std::io::Error),           // Network errors
    Protocol(String),             // Protocol violations
    Timeout,                      // Connection/read timeout
    InvalidData(String),          // Bad response data
    Json(String),                 // JSON parsing errors
}
```

- `Timeout` is special-cased in `scanner.rs::probe_one()` — triggers a silent return
- Protocol errors extract version strings by taking the last space-split segment
