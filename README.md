# MC Server Scanner

A high-performance Minecraft server scanner written in Rust with a SvelteKit frontend.
Uses raw AF_INET SYN packets for discovery and the Minecraft Server List Ping protocol for probing.

## Architecture

```
Internet ◄─SYN/ACK─► mc-scanner-rust (host network:9123)
                        │
                        │ (found IPs via mpsc channel)
                        │
                    probe_one()
                        │
                        ▼
                   PostgreSQL ◄──── sveltekit:3000 ◄──── nginx:8000 (SSL + Basic Auth)
```

**Four Docker services:**

| Service | Role | Port |
|---------|------|------|
| `mc-scanner-rust` | Raw SYN scanner + Minecraft probe + HTTP API | 9123 (host network) |
| `postgres` | Server data, scan history, player samples | 5432 |
| `sveltekit` | SvelteKit web UI | 3000 |
| `nginx` | SSL termination, HTTP Basic Auth, reverse proxy | 8000 |

## Quick Start

```bash
# Generate credentials (first time only)
python3 -c "import secrets; print(secrets.token_urlsafe(24))" > .env
echo 'HTTP_USER=admin' >> .env
echo "HTTP_PASS=$(cat .env)" >> .env

# Generate self-signed SSL cert
mkdir -p nginx
openssl req -x509 -nodes -days 3650 -newkey rsa:2048 \
  -keyout nginx/selfsigned.key -out nginx/selfsigned.crt \
  -subj "/CN=localhost"

# Create htpasswd file
htpasswd -b -n admin "$(grep HTTP_PASS .env | cut -d= -f2)" > nginx/.htpasswd

# Build and start
docker compose build --no-cache
docker compose up -d

# Open https://your-host:8000
```

## Usage

### Scanning

- The scanner auto-starts on deploy (idle by default)
- Click **Start Scan** or `POST /api/control {"command":"start"}`
- Default range: `0.0.0.1` → `223.255.255.255` port 25565
- Excludes 17 DoD /8 ranges (6,7,11,21,22,26,28,29,30,33,40,44,50,55,56,214,215)

### Status Bar

| Stat | Meaning |
|------|---------|
| **X pkts/s** | Configured SYN packet rate |
| **Y probed** | IPs found with port 25565 open that received a Minecraft probe |
| **Z found** | IPs that responded to the Minecraft handshake this session |
| **W in DB** | Total servers in database across all sessions |

### Pages

- `/` — Main dashboard with server table, search, sort, pagination
- `/server/{ip}` — Server detail: MOTD, icon, info cards, player list, scan history
- `/stats` — Database table sizes and row counts

## Components

### [Scanner](docs/scanner.md) — raw_scanner.rs, scanner.rs

Two-phase scan pipeline:
1. **Raw SYN scan** sends AF_INET SYN packets across the target range using an LCG permutor
2. **Probe workers** receive discovered IPs via channel and query them with the Minecraft Server List Ping protocol

### [Protocol](docs/protocol.md) — mc-proto crate

Minimal async implementation of the Minecraft Server List Ping (SLP):
VarInt encoding, handshake/request/response packets, JSON + NBT parsing, player sample extraction

### [API](docs/api.md) — routes.rs

REST API with endpoints for status, control, server CRUD, scan history, player samples, and database stats

### [Database](docs/database.md) — migrations/001_initial.sql

PostgreSQL schema with three tables (servers, scan_history, player_samples), trigram indexes for ILIKE search, and cascading deletes

## Crate Structure

```
crates/
├── mc-proto/          # Minecraft protocol library (codec, probe, error types)
│   └── src/
│       ├── codec.rs   # VarInt, string, packet encoding
│       ├── probe.rs   # Server List Ping implementation
│       └── error.rs   # Error types
│
└── mc-scanner/        # Scanner binary + API server
    └── src/
        ├── main.rs          # Entrypoint, HTTP server, background refresher
        ├── scanner.rs       # Scan orchestration, probe workers
        ├── raw_scanner.rs   # AF_INET SYN scanner, packet builder, LCG permutor
        ├── db.rs            # Database queries (list, get, insert)
        └── routes.rs        # Axum HTTP handlers
```

## Dependencies

### Rust
- `axum` 0.7 — HTTP framework
- `sqlx` 0.8 — PostgreSQL driver with compile-time queries
- `tokio` — Async runtime
- `tracing` — Structured logging
- `clap` — CLI args
- `byteorder` — Network byte order
- `libc` — Raw socket syscalls

### Frontend
- SvelteKit 2 (adapter-node)
- TypeScript
- Pure CSS (no framework)
- `Mineatar` API for player face avatars

### Infrastructure
- PostgreSQL 16 (Alpine)
- nginx (Alpine) — SSL + auth proxy
- Docker Compose

## Environment

| Variable | Default | Description |
|----------|---------|-------------|
| `HTTP_USER` | `admin` | Basic auth username |
| `HTTP_PASS` | (generated) | Basic auth password |
| `PG_PASSWORD` | `mcscanner_pass` | PostgreSQL password |

## License

Private — umyeshihello/mc-server-scanner
