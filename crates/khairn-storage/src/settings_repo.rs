use khairn_domain::{
    HardwareProfile, SettingsRepository, StorageError, ThemePreference, UserSettings,
};
use rusqlite::params;

use crate::db::StorageDb;

impl SettingsRepository for StorageDb {
    fn get_settings(&self) -> Result<UserSettings, StorageError> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT retain_audio_by_default, theme, active_profile, loopback_endpoint
                 FROM app_settings
                 WHERE id = 1",
                [],
                |row| {
                    let retain: i64 = row.get(0)?;
                    let theme_str: String = row.get(1)?;
                    let profile_str: String = row.get(2)?;
                    let endpoint: Option<String> = row.get(3)?;
                    Ok(UserSettings {
                        retain_audio_by_default: retain != 0,
                        theme: ThemePreference::from_db(&theme_str),
                        active_profile: HardwareProfile::from_db(&profile_str),
                        loopback_endpoint: endpoint,
                    })
                },
            )
            .map_err(|err| StorageError::Database(format!("read settings: {err}")))
        })
    }

    fn update_settings(&self, settings: &UserSettings) -> Result<UserSettings, StorageError> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE app_settings
                 SET retain_audio_by_default = ?1,
                     theme = ?2,
                     active_profile = ?3,
                     loopback_endpoint = ?4
                 WHERE id = 1",
                params![
                    i64::from(settings.retain_audio_by_default),
                    settings.theme.as_str(),
                    settings.active_profile.as_str(),
                    settings.loopback_endpoint.as_deref(),
                ],
            )
            .map_err(|err| StorageError::Database(format!("update settings: {err}")))?;
            Ok(settings.clone())
        })
    }
}
