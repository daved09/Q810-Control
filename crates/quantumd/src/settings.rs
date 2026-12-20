// --- Settings ----------------------------------------------------------------

use std::path::PathBuf;

use quantum_core::audio::AudioSettings;

fn settings_path() -> PathBuf {
    quantum_core::config_dir()
        .unwrap_or_else(|| PathBuf::from(".config/quantum810"))
        .join("settings.json")
}

pub(crate) fn load_settings() -> AudioSettings {
    let p = settings_path();
    let Ok(s) = std::fs::read_to_string(&p) else {
        return AudioSettings::default();
    };
    serde_json::from_str(&s).unwrap_or_else(|e| {
        eprintln!("quantumd: {} is invalid ({e}), using defaults", p.display());
        AudioSettings::default()
    })
}

pub(crate) fn save_settings(s: &AudioSettings) {
    let json = serde_json::to_string_pretty(s).unwrap_or_default();
    if let Err(e) = quantum_core::presets::write_atomic(&settings_path(), &json) {
        eprintln!("quantumd: settings not saved: {e}");
    }
}
