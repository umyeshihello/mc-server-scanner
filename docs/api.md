# API Reference

All endpoints are behind nginx which adds SSL + HTTP Basic Auth. Internal port is 8000.

Authentication: `Authorization: Basic <base64(admin:password)>` or browser prompt.

## `GET /api/status`

Returns current scanner state.

```json
{
  "is_running": false,
  "discovered": 58,
  "servers_scanned": 2500,
  "scan_rate": 10000
}
```

Field | Description
------|------------
`is_running` | Whether a scan is in progress
`discovered` | Servers found this scan session (written to DB)
`servers_scanned` | IPs probed this scan session (port was open, probe sent)
`scan_rate` | SYN packets per second

## `POST /api/control`

Control the scanner. Body:

```json
{ "command": "start" | "stop" | "rate:100000" }
```

- `start` — begins a full-range scan (0.0.0.1 → 223.255.255.255:25565)
- `stop` — sets the stop flag, scanner halts at next batch boundary
- `rate:N` — changes the SYN packet rate (e.g. `rate:50000`)

Returns `{"ok": true}` or `{"ok": false, "error": "reason"}`.

## `GET /api/servers`

Paginated server list. Query params:

Param | Default | Description
------|---------|------------
`page` | 1 | Page number (100 rows/page)
`sort` | `last_seen` | Sort column
`dir` | `desc` | Sort direction (`asc`/`desc`)
`search` | — | Search by IP, version, or MOTD (trigram ILIKE)

```json
{
  "page": 1,
  "total": 306,
  "total_pages": 4,
  "servers": [
    {
      "id": 1,
      "ip": "188.97.223.252",
      "port": 25565,
      "version_name": "Velocity 1.7.2-26.1.1",
      "protocol": 776,
      "motd": "§aWelcome!",
      "icon": "data:image/png;base64,...",
      "players_online": 0,
      "players_max": 2540,
      "latency_ms": 371.64,
      "first_seen": "2026-07-30T02:36:37Z",
      "last_seen": "2026-07-30T02:36:37Z"
    }
  ]
}
```

## `GET /api/servers/:ip`

Server detail with history and current players.

```json
{
  "server": { /* same shape as list item above */ },
  "history": [
    {
      "id": 59,
      "server_id": 46,
      "version_name": "1.21.1",
      "motd": "A Minecraft Server",
      "icon": null,
      "players_online": 2,
      "players_max": 20,
      "latency_ms": 437.7,
      "scanned_at": "2026-07-30T03:11:52Z"
    }
  ],
  "players": [
    {
      "id": 17,
      "server_id": 46,
      "player_name": "GATImanji",
      "player_uuid": "bf4ff522-16a0-4291-8423-cb198f874c9f",
      "scanned_at": "2026-07-30T03:11:52Z"
    }
  ]
}
```

- `players` contains only the **most recent scan batch** (within 2s window of `MAX(scanned_at)`)
- `history` returns the last 50 scan results ordered by `scanned_at DESC`

## `DELETE /api/servers/:ip`

Deletes a server and its associated history + player samples.

## `GET /api/servers/:ip/history/:scanned_at/players`

Returns players online at a specific historical scan time.

```json
{
  "players": [
    { "id": 17, "server_id": 46, "player_name": "GATImanji", ... }
  ],
  "scanned_at": "2026-07-30T03:11:52Z"
}
```

- `scanned_at` should be URL-encoded ISO 8601 timestamp
- Matches players within ±2 seconds of the given timestamp (to handle microsecond skew)

## `POST /api/rescan`

Manually re-probe a specific server.

```json
{ "ip": "188.97.223.252", "port": 25565 }
```

Port defaults to 25565 if omitted. Spawns a background probe task and returns immediately.

## `POST /api/servers/clear`

Deletes **all** servers, history, and player samples from the database.

## `GET /api/stats`

Database table statistics.

```json
{
  "tables": {
    "servers": { "rows": 306, "size": "1696 kB" },
    "scan_history": { "rows": 306, "size": "1408 kB" },
    "player_samples": { "rows": 70, "size": "48 kB" }
  },
  "total_db_size": "11 MB"
}
```
