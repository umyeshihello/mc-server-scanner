# Database Schema

## `servers`

Discovered Minecraft servers. One row per (ip, port) pair.

```sql
CREATE TABLE IF NOT EXISTS servers (
    id              BIGSERIAL PRIMARY KEY,
    ip              INET NOT NULL,
    port            INTEGER NOT NULL DEFAULT 25565,
    version_name    TEXT,
    protocol        INTEGER,
    motd            TEXT,
    icon            TEXT,             -- base64 PNG as data: URL
    players_online  INTEGER,
    players_max     INTEGER,
    latency_ms      DOUBLE PRECISION,
    first_seen      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_seen       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (ip, port)
);
```

### Indexes

| Name | Type | Columns | Purpose |
|------|------|---------|---------|
| `idx_servers_ip` | B-tree | `ip` | Fast lookup by IP |
| `idx_servers_version` | B-tree | `version_name` | Sort/filter by version |
| `idx_servers_last_seen` | B-tree | `last_seen` | Sort by recency, background refresh order |
| `idx_servers_motd_trgm` | GIN (trigram) | `motd` | ILIKE search on MOTD |
| `idx_servers_version_trgm` | GIN (trigram) | `version_name` | ILIKE search on version |

Trigram indexes require the `pg_trgm` extension (created by migration).

## `scan_history`

Historical snapshots of each server's state at probe time.

```sql
CREATE TABLE IF NOT EXISTS scan_history (
    id              BIGSERIAL PRIMARY KEY,
    server_id       BIGINT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    version_name    TEXT,
    motd            TEXT,
    icon            TEXT,
    players_online  INTEGER,
    players_max     INTEGER,
    latency_ms      DOUBLE PRECISION,
    scanned_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

### Indexes

| Name | Type | Columns | Purpose |
|------|------|---------|---------|
| `idx_scan_history_server` | B-tree | `server_id` | Fast lookup by server |

## `player_samples`

Player samples captured during each probe. Each online player at the time of probing
generates a row.

```sql
CREATE TABLE IF NOT EXISTS player_samples (
    id              BIGSERIAL PRIMARY KEY,
    server_id       BIGINT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    player_name     TEXT NOT NULL,
    player_uuid     TEXT NOT NULL,
    scanned_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

### Indexes

| Name | Type | Columns | Purpose |
|------|------|---------|---------|
| `idx_player_samples_server` | B-tree | `server_id` | Fast lookup by server |

## Data Flow

```
probe_one() succeeds
    │
    ├─ UPSERT into servers (ON CONFLICT updates last_seen + current data)
    │
    ├─ INSERT into scan_history (one row per probe)
    │
    └─ for each player in sample:
         └─ INSERT into player_samples
                 (cascading FK: DELETE server → DELETE history + samples)

POST /api/servers/clear
    └─ DELETE FROM servers → CASCADE deletes history + samples

DELETE /api/servers/:ip
    └─ DELETE FROM servers WHERE ip = $1::inet → CASCADE
```

## Scan History Queries

### Latest players (for server detail page)

```sql
SELECT * FROM player_samples WHERE server_id = $1
  AND scanned_at > (SELECT MAX(scanned_at) FROM player_samples WHERE server_id = $1)
                   - interval '2 seconds'
  ORDER BY player_name
```

Uses a 2-second window because player samples within the same scan batch have
microsecond-different timestamps.

### Historical scan players

```sql
SELECT * FROM player_samples WHERE server_id = $1
  AND scanned_at BETWEEN $2::timestamptz - interval '2 seconds'
                    AND $2::timestamptz + interval '2 seconds'
  ORDER BY player_name
```

Same ±2s window to handle the same timestamp skew.

## Trigram Extension

The migration runs `CREATE EXTENSION IF NOT EXISTS pg_trgm` to enable trigram-based
ILIKE searching on `ip::text`, `version_name`, and `motd`. This powers the search bar
on the frontend.
