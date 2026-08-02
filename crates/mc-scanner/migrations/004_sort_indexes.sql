-- Sort-column indexes for the servers list.
-- ORDER BY latency_ms / players_online / first_seen previously forced a full
-- seq scan of the icon-heavy servers table (~9s cold). These make every
-- sortable column an index scan instead.
--
-- Idempotent: CREATE INDEX IF NOT EXISTS, safe to run on every boot.
-- (Live upgrades use CREATE INDEX CONCURRENTLY so nothing blocks writes.)
CREATE INDEX IF NOT EXISTS idx_servers_latency ON servers (latency_ms);
CREATE INDEX IF NOT EXISTS idx_servers_players ON servers (players_online);
CREATE INDEX IF NOT EXISTS idx_servers_first_seen ON servers (first_seen);
CREATE INDEX IF NOT EXISTS idx_servers_port ON servers (port);
CREATE INDEX IF NOT EXISTS idx_servers_protocol ON servers (protocol);
CREATE INDEX IF NOT EXISTS idx_servers_players_max ON servers (players_max);
