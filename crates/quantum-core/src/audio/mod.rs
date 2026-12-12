//! Sound processing as a PipeWire filter-chain (own implementation, no vendor parameters).
//!
//! Three graphs, each running as its own `pipewire -c <file>` process:
//! - **Game (stereo):** virtual sink → preamp → 10-band EQ → headset game output
//! - **Surround (7.1):** virtual 8-channel sink → HRTF (SOFA) → L/R mixer → the same EQ → headset game output
//! - **Mic:** headset chat microphone → RNNoise → virtual source
//!
//! EQ and preamp can be changed at runtime ([`live_params`]),
//! without the nodes disappearing and applications being re-routed.

mod env;
mod eq;
mod graph;
mod pipewire;
mod settings;

pub use env::{data_dir, find_hrtf_files, rnnoise_available};
pub use eq::{filter_chain, preamp_db, response_curve, Biquad, FilterKind};
pub use graph::{game_config, live_params, mic_config, surround_config};
pub use pipewire::{
    jbl_nodes, pw_nodes, set_default_sink, set_default_source, set_live_params, JblNodes, PwNode,
};
pub use settings::AudioSettings;

pub const GAME_SINK: &str = "quantum_game";
pub const SURROUND_SINK: &str = "quantum_surround";
pub const MIC_SOURCE: &str = "quantum_mic";
pub const RNNOISE_PLUGIN: &str = "librnnoise_ladspa";
