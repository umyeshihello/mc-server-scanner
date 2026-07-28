# mc-server-scanner

Scans the public IPv4 internet for Minecraft Java Edition servers, detects whitelist status, and provides a searchable web UI with start/stop/rate control.

## Architecture

```
┌──────────┐    ┌──────────┐    ┌───────────┐    ┌──────────┐
│ masscan  │───▶│ scanner  │───▶│ postgres  │◀───│ sveltekit │
│ (SYN)    │    │ (async)  │    │           │    │  (webui)  │
└──────────┘    └──────────┘    └───────────┘    └──────────┘
                                                    │
                                               ┌────┴────┐
                                               │  nginx  │ :8000
                                               │ basic   │
                                               │ auth    │
                                               └─────────┘
```

| Service | Role |
|---|---|
| **masscan** | SYN scans `0.0.0.0/0` on port 25565 at configurable rate |
| **scanner** | Async Python: reads masscan output, probes each IP, checks whitelist, writes to DB |
| **postgres** | Stores all server results + scanner control signals |
| **sveltekit** | Server-rendered web UI with sortable table, search, filters |
| **nginx** | Basic HTTP auth proxy in front of the web UI (port 8000) |

## Features

- **Masscan integration** — whole-IPv4 scan at 10k–100k+ pkts/s
- **Server info** — version, player count, latency for every server found
- **Whitelist detection** — login handshake probe detects whitelist enforcement (supports 1.8 through 26.x)
- **Encryption handshake** — full AES/CFB8 for 1.21.4+ and 26.x servers
- **Web UI** — search by IP/version, sort by any column, filter by whitelist status, pagination
- **Start/Stop/Set Rate** — control the scanner live from the browser
- **Existing servers updated** — re-scanned servers get their row refreshed

## Quick Start

```bash
git clone https://github.com/umyeshihello/mc-server-scanner
cd mc-server-scanner

# Configure
cp .env.example .env
# Edit .env to set HTTP_USER / HTTP_PASS for web UI access

# Launch everything
docker compose up -d

# Open http://localhost:8000
```

## Environment Variables

| Variable | Default | Description |
|---|---|---|
| `PG_PASSWORD` | `mcscanner_pass` | Postgres password (all services) |
| `SCAN_RATE` | `10000` | Default masscan packets/second |
| `HTTP_USER` | `admin` | Web UI basic auth username |
| `HTTP_PASS` | `changeme` | Web UI basic auth password |

The scan rate can also be changed live from the web UI without restarting the stack.

## Controlling the Scanner

From the web UI header bar:
- **▶ Start** — begins the scan (masscan + probes)
- **⏹ Stop** — gracefully stops masscan, scanner idles
- **Rate input + Set Rate** — changes packets/second (applies on next start)

Status indicator shows 🟢 Scanning / 🔴 Stopped in real-time.

## How Whitelist Detection Works

The library (`mc_whitelist.py`) does a Minecraft login handshake with a fake username and inspects the server's response:

1. **Pre-1.19** (< protocol 759): Sends `username` — server disconnects or accepts
2. **1.19–1.21.3** (protocol 759–768): Sends `username + hasSig(false)`
3. **1.21.4+** (protocol 769+): Sends `username + UUID(zeros)`
4. **26.x+** (protocol 774+): Sends `username + UUID(zeros)`, completes AES/CFB8 encryption handshake

| Server says | Result |
|---|---|
| `whitelist` in disconnect | ⚠️ **Whitelisted** |
| Login accepted / Encryption Request | ✅ **Open** |
| Version mismatch / throttled / unknown | ❓ **Unknown** |

## Files

```
├── docker-compose.yml          # orchestrates all services
├── .env / .env.example         # configuration
├── nginx/
│   ├── Dockerfile              # alpine + apache2-utils
│   ├── default.conf            # basic auth proxy config
│   └── entrypoint.sh           # generates .htpasswd from env vars
├── scanner/
│   ├── Dockerfile              # builds masscan + python deps
│   ├── requirements.txt
│   ├── scan.py                 # async scanner with control loop
│   └── mc_whitelist.py         # whitelist detection library
└── sveltekit/
    ├── Dockerfile              # node 22, adapter-node
    ├── package.json
    ├── svelte.config.js / vite.config.ts / tsconfig.json
    └── src/
        ├── app.html
        ├── routes/
        │   ├── +page.svelte           # main UI with controls + table
        │   ├── +page.server.ts         # servers query with sort/search/filter
        │   └── api/
        │       ├── status/+server.ts   # GET scanner running state
        │       └── control/+server.ts  # POST start/stop/rate commands
        └── lib/server/db.ts            # postgres pool
```

## Database Schema

- **`servers`** — scanned server results (upserted on re-scan)
- **`scanner_status`** — current scanner state (is_running, scan_rate, servers_scanned)
- **`scanner_control`** — command queue (acknowledged by scanner)

## Protocol Version Map

Version-to-protocol mapping sourced from [PrismarineJS/minecraft-data](https://github.com/PrismarineJS/minecraft-data). Covers all releases from 1.8 to 26.x (protocols 47–776).
