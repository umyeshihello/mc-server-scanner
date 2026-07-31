-- Initial schema for mc-scanner
CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE TABLE IF NOT EXISTS servers (
    id BIGSERIAL PRIMARY KEY,
    ip INET NOT NULL,
    port INTEGER NOT NULL DEFAULT 25565,
    version_name TEXT,
    protocol INTEGER,
    motd TEXT,
    icon BYTEA,
    players_online INTEGER,
    players_max INTEGER,
    latency_ms DOUBLE PRECISION,
    first_seen TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_seen TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(ip, port)
);

CREATE TABLE IF NOT EXISTS scan_history (
    id BIGSERIAL PRIMARY KEY,
    server_id BIGINT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    version_name TEXT,
    motd TEXT,
    success BOOLEAN NOT NULL DEFAULT TRUE,
    players_online INTEGER,
    players_max INTEGER,
    latency_ms DOUBLE PRECISION,
    scanned_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS player_samples (
    id BIGSERIAL PRIMARY KEY,
    server_id BIGINT NOT NULL REFERENCES servers(id) ON DELETE CASCADE,
    player_name TEXT NOT NULL,
    player_uuid TEXT NOT NULL,
    scanned_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_servers_ip ON servers(ip);
CREATE INDEX IF NOT EXISTS idx_servers_version ON servers(version_name);
CREATE INDEX IF NOT EXISTS idx_servers_last_seen ON servers(last_seen DESC);
CREATE INDEX IF NOT EXISTS idx_scan_history_server ON scan_history(server_id, scanned_at DESC);
CREATE INDEX IF NOT EXISTS idx_player_samples_server ON player_samples(server_id, scanned_at DESC);
CREATE INDEX IF NOT EXISTS idx_servers_motd_trgm ON servers USING gin(motd gin_trgm_ops);
CREATE INDEX IF NOT EXISTS idx_servers_version_trgm ON servers USING gin(version_name gin_trgm_ops);
