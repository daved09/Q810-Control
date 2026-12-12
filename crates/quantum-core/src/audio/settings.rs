use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    /// Set up sound processing for the game signal at all.
    pub enabled: bool,
    pub eq_gains: [f32; 10],
    /// Name of the last selected preset (display only), `None` = custom.
    pub eq_preset: Option<String>,
    /// Offer a virtual 7.1 sink (needs a SOFA HRTF file).
    pub surround: bool,
    pub hrtf_file: Option<PathBuf>,
    pub mic_noise_suppression: bool,
    /// RNNoise "VAD Threshold (%)": the signal is muted below it.
    pub mic_vad_threshold: f32,
    /// Make the matching virtual device the default on startup.
    pub make_default: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        AudioSettings {
            enabled: true,
            eq_gains: [0.0; 10],
            eq_preset: Some("Flat".into()),
            surround: false,
            hrtf_file: None,
            mic_noise_suppression: false,
            mic_vad_threshold: 50.0,
            make_default: true,
        }
    }
}
