use khairn_domain::{
    default_watched_apps, normalize_grace_period_secs, normalize_stt_language, AutoRecordMode,
    CalendarSourceConfig, HardwareProfile, SettingsRepository, StorageError, ThemePreference,
    UserSettings, WatchedAppRule,
};
use rusqlite::params;

use crate::db::StorageDb;

fn parse_watched_apps(raw: &str) -> Vec<WatchedAppRule> {
    let parsed: Vec<WatchedAppRule> = serde_json::from_str(raw).unwrap_or_default();
    if parsed.is_empty() {
        default_watched_apps()
    } else {
        parsed
    }
}

fn parse_suppressed_apps(raw: &str) -> Vec<String> {
    serde_json::from_str(raw).unwrap_or_default()
}

fn parse_calendar_sources(raw: &str) -> Vec<CalendarSourceConfig> {
    serde_json::from_str(raw).unwrap_or_default()
}

impl SettingsRepository for StorageDb {
    fn get_settings(&self) -> Result<UserSettings, StorageError> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT retain_audio_by_default, theme, active_profile, loopback_endpoint,
                        stt_language, open_quick_notes_on_record,
                        auto_record_enabled, auto_record_mode, auto_record_grace_secs,
                        watched_apps_json, suppressed_apps_json, follow_device_switches,
                        calendar_enabled, calendar_auto_title, calendar_sources_json,
                        diarization_enabled
                 FROM app_settings
                 WHERE id = 1",
                [],
                |row| {
                    let retain: i64 = row.get(0)?;
                    let theme_str: String = row.get(1)?;
                    let profile_str: String = row.get(2)?;
                    let endpoint: Option<String> = row.get(3)?;
                    let stt_lang_raw: String = row.get(4)?;
                    let open_quick_notes: i64 = row.get(5)?;
                    let auto_record_enabled: i64 = row.get(6)?;
                    let auto_record_mode_raw: String = row.get(7)?;
                    let grace_raw: i64 = row.get(8)?;
                    let watched_raw: String = row.get(9)?;
                    let suppressed_raw: String = row.get(10)?;
                    let follow_switches: i64 = row.get(11)?;
                    let calendar_enabled: i64 = row.get(12)?;
                    let calendar_auto_title: i64 = row.get(13)?;
                    let calendar_sources_raw: String = row.get(14)?;
                    let diarization_enabled: i64 = row.get(15)?;
                    let grace_u16 = u16::try_from(grace_raw.max(0)).unwrap_or(20);
                    Ok(UserSettings {
                        retain_audio_by_default: retain != 0,
                        theme: ThemePreference::from_db(&theme_str),
                        active_profile: HardwareProfile::from_db(&profile_str),
                        loopback_endpoint: endpoint,
                        stt_language: normalize_stt_language(&stt_lang_raw),
                        open_quick_notes_on_record: open_quick_notes != 0,
                        auto_record_enabled: auto_record_enabled != 0,
                        auto_record_mode: AutoRecordMode::from_db(&auto_record_mode_raw),
                        auto_record_grace_secs: normalize_grace_period_secs(grace_u16),
                        watched_apps: parse_watched_apps(&watched_raw),
                        suppressed_apps: parse_suppressed_apps(&suppressed_raw),
                        follow_device_switches: follow_switches != 0,
                        calendar_enabled: calendar_enabled != 0,
                        calendar_auto_title: calendar_auto_title != 0,
                        calendar_sources: parse_calendar_sources(&calendar_sources_raw),
                        diarization_enabled: diarization_enabled != 0,
                    })
                },
            )
            .map_err(|err| StorageError::Database(format!("read settings: {err}")))
        })
    }

    fn update_settings(&self, settings: &UserSettings) -> Result<UserSettings, StorageError> {
        let mut persisted = settings.clone();
        persisted.stt_language = normalize_stt_language(&settings.stt_language);
        persisted.auto_record_grace_secs =
            normalize_grace_period_secs(settings.auto_record_grace_secs);
        if persisted.watched_apps.is_empty() {
            persisted.watched_apps = default_watched_apps();
        }
        let watched_json = serde_json::to_string(&persisted.watched_apps)
            .map_err(|err| StorageError::Database(format!("serialize watched_apps: {err}")))?;
        let suppressed_json = serde_json::to_string(&persisted.suppressed_apps)
            .map_err(|err| StorageError::Database(format!("serialize suppressed_apps: {err}")))?;
        let calendar_sources_json = serde_json::to_string(&persisted.calendar_sources)
            .map_err(|err| StorageError::Database(format!("serialize calendar_sources: {err}")))?;

        self.with_conn(|conn| {
            conn.execute(
                "UPDATE app_settings
                 SET retain_audio_by_default = ?1,
                     theme = ?2,
                     active_profile = ?3,
                     loopback_endpoint = ?4,
                     stt_language = ?5,
                     open_quick_notes_on_record = ?6,
                     auto_record_enabled = ?7,
                     auto_record_mode = ?8,
                     auto_record_grace_secs = ?9,
                     watched_apps_json = ?10,
                     suppressed_apps_json = ?11,
                     follow_device_switches = ?12,
                     calendar_enabled = ?13,
                     calendar_auto_title = ?14,
                     calendar_sources_json = ?15,
                     diarization_enabled = ?16
                 WHERE id = 1",
                params![
                    i64::from(persisted.retain_audio_by_default),
                    persisted.theme.as_str(),
                    persisted.active_profile.as_str(),
                    persisted.loopback_endpoint.as_deref(),
                    persisted.stt_language,
                    i64::from(persisted.open_quick_notes_on_record),
                    i64::from(persisted.auto_record_enabled),
                    persisted.auto_record_mode.as_str(),
                    i64::from(persisted.auto_record_grace_secs),
                    watched_json,
                    suppressed_json,
                    i64::from(persisted.follow_device_switches),
                    i64::from(persisted.calendar_enabled),
                    i64::from(persisted.calendar_auto_title),
                    calendar_sources_json,
                    i64::from(persisted.diarization_enabled),
                ],
            )
            .map_err(|err| StorageError::Database(format!("update settings: {err}")))?;
            Ok(persisted)
        })
    }
}
