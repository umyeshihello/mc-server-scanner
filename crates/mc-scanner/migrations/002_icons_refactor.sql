-- Icon storage refactor:
--   1. scan_history.icon is a duplicated favicon on every probe (avg row 3.7KB)
--      and is unused by the UI — drop it.
--   2. servers.icon is stored as base64 TEXT (with data-URI prefix); store raw
--      bytes as BYTEA instead (~25% smaller). The API re-encodes to a data URI
--      at read time, so nothing external changes.
--
-- Idempotent: guarded with information_schema checks so this file can be run
-- on every container start alongside 001 (fresh installs already get the new
-- schema from 001, and these blocks then no-op).

DO $$
BEGIN
    IF EXISTS (
        SELECT 1 FROM information_schema.columns
        WHERE table_name = 'scan_history' AND column_name = 'icon'
    ) THEN
        ALTER TABLE scan_history DROP COLUMN icon;
    END IF;
END $$;

DO $$
BEGIN
    IF EXISTS (
        SELECT 1 FROM information_schema.columns
        WHERE table_name = 'servers' AND column_name = 'icon' AND data_type = 'text'
    ) THEN
        ALTER TABLE servers ALTER COLUMN icon TYPE BYTEA USING (
            CASE
                WHEN icon ~ '^data:[a-z0-9+./-]+;base64,[A-Za-z0-9+/=]+$'
                THEN decode(substring(icon FROM position(',' IN icon) + 1), 'base64')
                ELSE NULL
            END
        );
    END IF;
END $$;
