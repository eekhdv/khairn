-- Migration 0005: Persist floating Quick Notes window preference on recording start (enabled by default)
ALTER TABLE app_settings ADD COLUMN open_quick_notes_on_record INTEGER NOT NULL DEFAULT 1;
