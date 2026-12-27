-- Migration 0003: Persist speech-to-text language preference
ALTER TABLE app_settings ADD COLUMN stt_language TEXT NOT NULL DEFAULT 'auto';
