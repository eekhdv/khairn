use khairn_domain::{
    normalize_stt_language, HardwareProfile, SettingsRepository, StorageError, ThemePreference,
    UserSettings,
};
use rusqlite::params;

use crate::db::StorageDb;

impl SettingsRepository for StorageDb {
    fn get_settings(&self) -> Result<UserSettings, StorageError> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT retain_audio_by_default, theme, active_profile, loopback_endpoint,
                        stt_language, open_quick_notes_on_record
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
                    Ok(UserSettings {
                        retain_audio_by_default: retain != 0,
                        theme: ThemePreference::from_db(&theme_str),
                        active_profile: HardwareProfile::from_db(&profile_str),
                        loopback_endpoint: endpoint,
                        stt_language: normalize_stt_language(&stt_lang_raw),
                        open_quick_notes_on_record: open_quick_notes != 0,
                    })
                },
            )
            .map_err(|err| StorageError::Database(format!("read settings: {err}")))
        })
    }

    fn update_settings(&self, settings: &UserSettings) -> Result<UserSettings, StorageError> {
        let normalized_lang = normalize_stt_language(&settings.stt_language);
        let mut persisted = settings.clone();
        persisted.stt_language = normalized_lang;
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE app_settings
                 SET retain_audio_by_default = ?1,
                     theme = ?2,
                     active_profile = ?3,
                     loopback_endpoint = ?4,
                     stt_language = ?5,
                     open_quick_notes_on_record = ?6
                 WHERE id = 1",
                params![
                    i64::from(persisted.retain_audio_by_default),
                    persisted.theme.as_str(),
                    persisted.active_profile.as_str(),
                    persisted.loopback_endpoint.as_deref(),
                    persisted.stt_language,
                    i64::from(persisted.open_quick_notes_on_record),
                ],
            )
            .map_err(|err| StorageError::Database(format!("update settings: {err}")))?;
            Ok(persisted)
        })
    }
}
