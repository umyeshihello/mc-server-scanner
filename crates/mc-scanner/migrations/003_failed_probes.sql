-- Failed-probe tracking:
-- scan_history gains a `success` flag so failed reprobe attempts are recorded.
-- Existing rows (all from successful probes) default to TRUE.
--
-- Idempotent: guarded with information_schema checks so this file can be run
-- on every container start alongside 001/002.

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.columns
        WHERE table_name = 'scan_history' AND column_name = 'success'
    ) THEN
        ALTER TABLE scan_history ADD COLUMN success BOOLEAN NOT NULL DEFAULT TRUE;
    END IF;
END $$;
