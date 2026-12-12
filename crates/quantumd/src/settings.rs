// --- Settings ----------------------------------------------------------------

use std::path::PathBuf;

use quantum_core::audio::AudioSettings;

fn settings_path() -> PathBuf {
    quantum_core::config_dir()
        .unwrap_or_else(|| PathBuf::from(".config/quantum810"))
        .join("settings.json")
}

pub(crate) fn load_settings() -> AudioSettings {
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub(crate) fn save_settings(s: &AudioSettings) {
    let p = settings_path();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Err(e) = std::fs::write(&p, serde_json::to_string_pretty(s).unwrap_or_default()) {
        eprintln!("quantumd: settings not saved: {e}");
    }
}
