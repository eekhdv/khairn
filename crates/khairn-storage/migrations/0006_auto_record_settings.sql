-- Migration 0006: Persist Auto-Record settings, watched apps, device switching, and meeting trigger metadata
ALTER TABLE app_settings ADD COLUMN auto_record_enabled INTEGER NOT NULL DEFAULT 0;
ALTER TABLE app_settings ADD COLUMN auto_record_mode TEXT NOT NULL DEFAULT 'ask' CHECK (auto_record_mode IN ('ask', 'auto'));
ALTER TABLE app_settings ADD COLUMN auto_record_grace_secs INTEGER NOT NULL DEFAULT 20;
ALTER TABLE app_settings ADD COLUMN watched_apps_json TEXT NOT NULL DEFAULT '[]';
ALTER TABLE app_settings ADD COLUMN suppressed_apps_json TEXT NOT NULL DEFAULT '[]';
ALTER TABLE app_settings ADD COLUMN follow_device_switches INTEGER NOT NULL DEFAULT 1;
ALTER TABLE meetings ADD COLUMN trigger_source TEXT NOT NULL DEFAULT 'manual' CHECK (trigger_source IN ('manual', 'auto'));
ALTER TABLE meetings ADD COLUMN detected_app TEXT;
