-- Migration 0004: Persist automatically generated meeting summary
ALTER TABLE meetings ADD COLUMN summary TEXT;
