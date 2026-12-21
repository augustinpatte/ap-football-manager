use log::info;
use ofm_core::currency::{self, CurrencyDefinition};
use std::sync::Arc;
use tauri::Manager as TauriManager;

use crate::SAVE_MANAGER_UNAVAILABLE_ERROR;

const SETTINGS_LOAD_FAILED_ERROR: &str = "be.error.settings.loadFailed";
const SETTINGS_PARSE_FAILED_ERROR: &str = "be.error.settings.parseFailed";
const SETTINGS_SAVE_FAILED_ERROR: &str = "be.error.settings.saveFailed";

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AppSettings {
    pub theme: String, // "dark" | "light" | "system"
    #[serde(default = "default_language")]
    pub language: String, // "en" | "es" | "pt" | "fr" | "de"
    pub currency: String, // "EUR" | "GBP" | "USD"
    pub default_match_mode: String, // "live" | "spectator" | "delegate"
    pub auto_save: bool,
    pub match_speed: String, // "slow" | "normal" | "fast"
    pub show_match_commentary: bool,
    pub confirm_advance: bool,
    #[serde(default = "default_ui_scale")]
    pub ui_scale: String, // "small" | "normal" | "large" | "xlarge"
    #[serde(default)]
    pub high_contrast: bool,
    /// When true, the Continue button rolls forward several days until the next
    /// event (user match, blocker, transfer deadline, high-priority inbox).
    #[serde(default)]
    pub continue_to_next_event: bool,
    /// The open sidebar's width: "compact" | "standard" | "wide".
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width: String,
    /// How the sidebar opens: "normal" | "hover" | "click" | "icons".
    #[serde(default = "default_sidebar_behaviour")]
    pub sidebar_behaviour: String,
    /// Whether the player folded the sidebar to its icon rail, remembered across launches.
    #[serde(default)]
    pub sidebar_collapsed: bool,
    /// Columns the player hid in the squad table, by the screen's own column id. It lists what is
    /// hidden, not what is shown, so an older file (no list) and a column added later both show.
    #[serde(default)]
    pub squad_hidden_columns: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AppSettingsResponse {
    pub settings: AppSettings,
    pub currency: CurrencyDefinition,
    pub supported_currencies: Vec<CurrencyDefinition>,
}

fn default_language() -> String {
    "en".to_string()
}
fn default_ui_scale() -> String {
    "normal".to_string()
}

const SIDEBAR_WIDTHS: [&str; 3] = ["compact", "standard", "wide"];
const SIDEBAR_BEHAVIOURS: [&str; 4] = ["normal", "hover", "click", "icons"];

fn default_sidebar_width() -> String {
    "standard".to_string()
}
fn default_sidebar_behaviour() -> String {
    "normal".to_string()
}

/// A sidebar value this build doesn't know (one written by a newer build) falls back to its
/// default, so the setting is lost rather than the whole settings file failing to load.
/// The longest column id and the most ids the file keeps. The ids are the screen's to define, so an
/// id this build does not know is kept (a newer build may), but a damaged or hostile file cannot
/// grow the setting without bound.
const MAX_HIDDEN_COLUMN_ID_LEN: usize = 32;
const MAX_HIDDEN_COLUMNS: usize = 32;

fn normalize_squad_columns(settings: &mut AppSettings) {
    let mut kept: Vec<String> = Vec::new();
    for id in settings.squad_hidden_columns.drain(..) {
        let usable = !id.is_empty() && id.len() <= MAX_HIDDEN_COLUMN_ID_LEN;
        if usable && !kept.contains(&id) && kept.len() < MAX_HIDDEN_COLUMNS {
            kept.push(id);
        }
    }
    settings.squad_hidden_columns = kept;
}

fn normalize_sidebar(settings: &mut AppSettings) {
    if !SIDEBAR_WIDTHS.contains(&settings.sidebar_width.as_str()) {
        settings.sidebar_width = default_sidebar_width();
    }
    if !SIDEBAR_BEHAVIOURS.contains(&settings.sidebar_behaviour.as_str()) {
        settings.sidebar_behaviour = default_sidebar_behaviour();
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            language: "en".to_string(),
            currency: "EUR".to_string(),
            default_match_mode: "live".to_string(),
            auto_save: true,
            match_speed: "normal".to_string(),
            show_match_commentary: true,
            confirm_advance: false,
            ui_scale: "normal".to_string(),
            high_contrast: false,
            continue_to_next_event: false,
            sidebar_width: default_sidebar_width(),
            sidebar_behaviour: default_sidebar_behaviour(),
            sidebar_collapsed: false,
            squad_hidden_columns: Vec::new(),
        }
    }
}

fn response_for_settings(settings: AppSettings) -> AppSettingsResponse {
    let currency = currency::currency_definition(&settings.currency)
        .unwrap_or_else(|| currency::currency_definition(currency::DEFAULT_CURRENCY_CODE).unwrap());

    AppSettingsResponse {
        settings,
        currency,
        supported_currencies: currency::supported_currencies(),
    }
}

fn normalize_loaded_settings(mut settings: AppSettings) -> AppSettings {
    settings.currency = currency::normalize_currency_code(&settings.currency)
        .unwrap_or(currency::DEFAULT_CURRENCY_CODE)
        .to_string();
    normalize_sidebar(&mut settings);
    normalize_squad_columns(&mut settings);
    settings
}

fn validate_settings(mut settings: AppSettings) -> Result<AppSettings, String> {
    settings.currency = currency::normalize_currency_code(&settings.currency)
        .ok_or("be.error.settings.invalidCurrency".to_string())?
        .to_string();
    normalize_sidebar(&mut settings);
    normalize_squad_columns(&mut settings);
    Ok(settings)
}

fn settings_path(
    app_handle: &tauri::AppHandle,
    error_key: &str,
) -> Result<std::path::PathBuf, String> {
    let dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|_| error_key.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|_| error_key.to_string())?;
    Ok(dir.join("settings.json"))
}

/// Whether Auto-Save is on. A missing file is the default (on); a file that cannot be read or parsed
/// also reads as on, because a career that is not saved is the worse way to be wrong.
pub(crate) fn auto_save_enabled(app_handle: &tauri::AppHandle) -> bool {
    let Ok(path) = settings_path(app_handle, SETTINGS_LOAD_FAILED_ERROR) else {
        return AppSettings::default().auto_save;
    };
    let Ok(json) = std::fs::read_to_string(&path) else {
        return AppSettings::default().auto_save;
    };
    serde_json::from_str::<AppSettings>(&json)
        .map(|settings| settings.auto_save)
        .unwrap_or(AppSettings::default().auto_save)
}

#[tauri::command]
pub fn get_settings(app_handle: tauri::AppHandle) -> Result<AppSettingsResponse, String> {
    log::debug!("[cmd] get_settings");
    let path = settings_path(&app_handle, SETTINGS_LOAD_FAILED_ERROR)?;
    if !path.exists() {
        return Ok(response_for_settings(AppSettings::default()));
    }
    let json =
        std::fs::read_to_string(&path).map_err(|_| SETTINGS_LOAD_FAILED_ERROR.to_string())?;
    let settings =
        serde_json::from_str(&json).map_err(|_| SETTINGS_PARSE_FAILED_ERROR.to_string())?;
    Ok(response_for_settings(normalize_loaded_settings(settings)))
}

#[tauri::command]
pub fn save_settings(app_handle: tauri::AppHandle, settings: AppSettings) -> Result<(), String> {
    let settings = validate_settings(settings)?;
    info!(
        "[cmd] save_settings: theme={}, lang={}",
        settings.theme, settings.language
    );
    let path = settings_path(&app_handle, SETTINGS_SAVE_FAILED_ERROR)?;
    let json = serde_json::to_string_pretty(&settings)
        .map_err(|_| SETTINGS_SAVE_FAILED_ERROR.to_string())?;
    std::fs::write(&path, json).map_err(|_| SETTINGS_SAVE_FAILED_ERROR.to_string())
}

#[tauri::command]
pub fn clear_all_saves(
    sm_state: tauri::State<'_, Arc<crate::SaveManagerState>>,
) -> Result<(), String> {
    log::warn!("[cmd] clear_all_saves: deleting all save data!");
    let mut sm = sm_state
        .0
        .lock()
        .map_err(|_| SAVE_MANAGER_UNAVAILABLE_ERROR.to_string())?;
    let save_ids: Vec<String> = sm.load_saves()?.into_iter().map(|s| s.id).collect();
    for id in save_ids {
        sm.delete_save(&id)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{normalize_loaded_settings, response_for_settings, validate_settings, AppSettings};

    fn make_settings(currency: &str) -> AppSettings {
        AppSettings {
            currency: currency.to_string(),
            ..AppSettings::default()
        }
    }

    #[test]
    fn normalizes_loaded_settings_to_supported_currency() {
        let settings = normalize_loaded_settings(make_settings("gbp"));

        assert_eq!(settings.currency, "GBP");
    }

    #[test]
    fn falls_back_to_default_currency_when_loaded_settings_are_invalid() {
        let settings = normalize_loaded_settings(make_settings("CAD"));

        assert_eq!(settings.currency, "EUR");
    }

    #[test]
    fn rejects_invalid_currency_when_saving_settings() {
        let result = validate_settings(make_settings("CAD"));

        assert_eq!(result.unwrap_err(), "be.error.settings.invalidCurrency");
    }

    /// Given a settings file written before the sidebar settings existed
    /// When it is loaded
    /// Then the sidebar is today's: standard width, normal behaviour, not folded.
    #[test]
    fn a_settings_file_from_before_the_sidebar_settings_opens_todays_sidebar() {
        let json = r#"{"theme":"dark","language":"en","currency":"EUR","default_match_mode":"live",
            "auto_save":true,"match_speed":"normal","show_match_commentary":true,
            "confirm_advance":false,"ui_scale":"normal","high_contrast":false}"#;

        let settings: AppSettings = serde_json::from_str(json).expect("an older settings file");

        assert_eq!(settings.sidebar_width, "standard");
        assert_eq!(settings.sidebar_behaviour, "normal");
        assert!(!settings.sidebar_collapsed);
    }

    /// Given a settings file with sidebar values this build doesn't know (written by a newer build)
    /// When it is loaded, or saved
    /// Then each falls back to its default rather than failing the whole file.
    #[test]
    fn an_unknown_sidebar_value_falls_back_to_its_default() {
        let unknown = AppSettings {
            sidebar_width: "enormous".to_string(),
            sidebar_behaviour: "teleport".to_string(),
            ..AppSettings::default()
        };

        let loaded = normalize_loaded_settings(unknown.clone());
        assert_eq!(loaded.sidebar_width, "standard");
        assert_eq!(loaded.sidebar_behaviour, "normal");

        let saved = validate_settings(unknown).expect("an unknown sidebar value is not an error");
        assert_eq!(saved.sidebar_width, "standard");
        assert_eq!(saved.sidebar_behaviour, "normal");
    }

    /// Given a compact sidebar that expands on click and that the player folded
    /// When the settings are written and read back
    /// Then all three survive, and a known value is left as it is.
    #[test]
    fn the_sidebar_settings_survive_a_save_and_a_load() {
        let chosen = AppSettings {
            sidebar_width: "compact".to_string(),
            sidebar_behaviour: "click".to_string(),
            sidebar_collapsed: true,
            ..AppSettings::default()
        };

        let json = serde_json::to_string(&validate_settings(chosen).expect("valid")).expect("json");
        let read: AppSettings = serde_json::from_str(&json).expect("read back");
        let read = normalize_loaded_settings(read);

        assert_eq!(read.sidebar_width, "compact");
        assert_eq!(read.sidebar_behaviour, "click");
        assert!(read.sidebar_collapsed);
    }

    /// Given a settings file written before the squad column chooser existed
    /// When it is loaded
    /// Then no column is hidden: the squad table looks as it always did.
    #[test]
    fn a_settings_file_from_before_the_column_chooser_hides_no_column() {
        let json = r#"{"theme":"dark","language":"en","currency":"EUR","default_match_mode":"live",
            "auto_save":true,"match_speed":"normal","show_match_commentary":true,
            "confirm_advance":false,"ui_scale":"normal","high_contrast":false,
            "sidebar_collapsed":true}"#;

        let settings: AppSettings = serde_json::from_str(json).expect("an older settings file");

        assert!(settings.squad_hidden_columns.is_empty());
        assert!(
            settings.sidebar_collapsed,
            "the neighbouring setting is read as before"
        );
    }

    /// Given a player who hid the age and morale columns
    /// When the settings are written and read back
    /// Then those two are still hidden, in the order they were hidden.
    #[test]
    fn the_hidden_squad_columns_survive_a_save_and_a_load() {
        let chosen = AppSettings {
            squad_hidden_columns: vec!["age".to_string(), "morale".to_string()],
            ..AppSettings::default()
        };

        let json = serde_json::to_string(&validate_settings(chosen).expect("valid")).expect("json");
        let read: AppSettings = serde_json::from_str(&json).expect("read back");
        let read = normalize_loaded_settings(read);

        assert_eq!(read.squad_hidden_columns, vec!["age", "morale"]);
    }

    /// Given a file whose hidden-column list repeats an id, holds an empty one, an overlong one
    ///       and far more entries than the table has columns
    /// When it is loaded, or saved
    /// Then the repeats, the empty and the overlong ids are dropped and the list is capped, while
    ///      an id this build does not know is kept (a newer build may have written it).
    #[test]
    fn the_hidden_column_list_is_bounded_and_cleaned() {
        let mut ids = vec![
            "age".to_string(),
            "age".to_string(),
            String::new(),
            "x".repeat(33),
            "column-from-a-newer-build".to_string(),
        ];
        ids.extend((0..40).map(|n| format!("c{n}")));
        let messy = AppSettings {
            squad_hidden_columns: ids,
            ..AppSettings::default()
        };

        for cleaned in [
            normalize_loaded_settings(messy.clone()).squad_hidden_columns,
            validate_settings(messy)
                .expect("valid")
                .squad_hidden_columns,
        ] {
            assert_eq!(cleaned.len(), 32);
            assert_eq!(cleaned[0], "age");
            assert_eq!(cleaned[1], "column-from-a-newer-build");
            assert_eq!(cleaned.iter().filter(|id| id.as_str() == "age").count(), 1);
            assert!(cleaned.iter().all(|id| !id.is_empty() && id.len() <= 32));
        }
    }

    #[test]
    fn includes_supported_currency_metadata_in_settings_response() {
        let response = response_for_settings(make_settings("USD"));

        assert_eq!(response.currency.code, "USD");
        assert_eq!(response.currency.symbol, "$");
        assert_eq!(response.supported_currencies.len(), 3);
    }
}
