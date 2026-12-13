//! Command-line definition and conversion of the arguments into protocol types.

use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};
use quantum_core::protocol::{Anc, Effect, LedGroup, Sidetone};

#[derive(Parser)]
#[command(
    name = "quantumctl",
    version,
    about = "Unofficial control for the JBL Quantum 810 Wireless on Linux"
)]
pub struct Cli {
    /// hidraw device (default: auto-detect)
    #[arg(short, long, global = true)]
    pub device: Option<PathBuf>,
    /// Only show what would be sent
    #[arg(long, global = true)]
    pub dry_run: bool,
    /// Output as JSON
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub cmd: Cmd,
}

#[derive(Subcommand)]
pub enum Cmd {
    /// Show detected dongles
    List,
    /// Read all values
    Status,
    /// Noise cancelling
    Anc { mode: AncArg },
    /// Sidetone
    Sidetone { level: SidetoneArg },
    /// Switch off automatically after minutes without signal (0 = off)
    Autooff {
        #[arg(value_parser = ["off", "0", "30", "60", "120"])]
        minutes: String,
    },
    /// RGB lighting
    #[command(subcommand)]
    Light(LightCmd),
    /// Show events live (battery, mute button, dial, ANC …)
    Monitor,
    /// Read a raw feature report or write one (with --set and --force)
    Raw {
        /// Report ID, e.g. 0x49
        report_id: String,
        /// Value length in bytes without ID
        #[arg(long, default_value_t = 1)]
        length: usize,
        /// Value bytes as hex, e.g. "01"
        #[arg(long)]
        set: Option<String>,
        #[arg(long)]
        force: bool,
    },
    /// Equalizer (via the daemon)
    #[command(subcommand)]
    Eq(EqCmd),
    /// Sound processing (via the daemon)
    #[command(subcommand)]
    Audio(AudioCmd),
    /// Raw request to the daemon, reply as JSON state (for scripts and the Plasma widget)
    Ipc {
        /// Command as JSON, e.g. '{"cmd":"set_anc","mode":"anc"}' (default: get_state)
        request: Option<String>,
        /// Then wait up to this many seconds for the next state change and print it
        #[arg(long, value_name = "SECONDS")]
        wait: Option<u64>,
        /// With --wait: checksum of the state the caller already knows (FNV-1a, 8 hex digits,
        /// over the printed JSON line). If the current state differs, the reply comes immediately.
        #[arg(long, value_name = "CHECKSUM", requires = "wait")]
        since: Option<String>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum AncArg {
    Off,
    Anc,
    Talkthrough,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum SidetoneArg {
    Off,
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum GroupArg {
    All,
    Logo,
    Ring,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum EffectArg {
    Solid,
    Breathing,
    Wave,
    Glitch,
    SpinCw,
    SpinCcw,
    Rise,
}

#[derive(Subcommand)]
pub enum LightCmd {
    On,
    Off,
    /// Set a single color, e.g. FF6600
    Color {
        color: String,
        #[arg(long, value_enum, default_value_t = GroupArg::All)]
        group: GroupArg,
        #[arg(long, value_enum, default_value_t = EffectArg::Solid)]
        effect: EffectArg,
        /// 1–100 (steps in the GUI: 25, 50, 75, 100)
        #[arg(long, default_value_t = 100, value_parser = clap::value_parser!(u8).range(1..=100))]
        speed: u8,
    },
    /// List lighting presets (bundled and custom)
    Presets,
    /// Apply a lighting preset
    Preset {
        name: String,
    },
}

#[derive(Subcommand)]
pub enum EqCmd {
    /// List presets (bundled and custom)
    Presets,
    /// Apply a preset
    Preset { name: String },
    /// Save the current values as a custom preset (overwrites one with the same name)
    Save { name: String },
    /// Delete a custom preset
    Delete { name: String },
    /// Custom values: 10 gains in dB (31 Hz … 16 kHz)
    Set {
        #[arg(num_args = 10, allow_negative_numbers = true)]
        gains: Vec<f32>,
    },
    /// Show current setting and frequency response
    Show,
}

#[derive(Clone, Copy, ValueEnum, PartialEq)]
pub enum OnOff {
    On,
    Off,
}

impl OnOff {
    pub fn is_on(self) -> bool {
        self == OnOff::On
    }
}

#[derive(Subcommand)]
pub enum AudioCmd {
    /// State of the PipeWire filters
    Status,
    /// Sound processing on/off
    Enable { state: OnOff },
    /// Virtual 7.1 on/off (optionally with a SOFA file)
    Surround {
        state: OnOff,
        #[arg(long)]
        hrtf: Option<PathBuf>,
    },
    /// Mic noise suppression on/off
    Mic {
        state: OnOff,
        /// VAD threshold in %
        #[arg(long)]
        threshold: Option<f32>,
    },
    /// Print the generated PipeWire configuration (for checking/debugging)
    Config {
        #[arg(value_parser = ["game", "surround", "mic"])]
        which: String,
    },
}

// --- Conversion into protocol types -------------------------------------------

impl From<AncArg> for Anc {
    fn from(a: AncArg) -> Self {
        match a {
            AncArg::Off => Anc::Off,
            AncArg::Anc => Anc::Anc,
            AncArg::Talkthrough => Anc::TalkThrough,
        }
    }
}

impl From<SidetoneArg> for Sidetone {
    fn from(s: SidetoneArg) -> Self {
        match s {
            SidetoneArg::Off => Sidetone::Off,
            SidetoneArg::Low => Sidetone::Low,
            SidetoneArg::Medium => Sidetone::Medium,
            SidetoneArg::High => Sidetone::High,
        }
    }
}

impl From<EffectArg> for Effect {
    fn from(e: EffectArg) -> Self {
        match e {
            EffectArg::Solid => Effect::Solid,
            EffectArg::Breathing => Effect::Breathing,
            EffectArg::Wave => Effect::Wave,
            EffectArg::Glitch => Effect::Glitch,
            EffectArg::SpinCw => Effect::SpinCw,
            EffectArg::SpinCcw => Effect::SpinCcw,
            EffectArg::Rise => Effect::Rise,
        }
    }
}

impl GroupArg {
    /// The LED groups covered by this selection.
    pub fn led_groups(self) -> &'static [LedGroup] {
        match self {
            GroupArg::All => &[LedGroup::Logo, LedGroup::Ring],
            GroupArg::Logo => &[LedGroup::Logo],
            GroupArg::Ring => &[LedGroup::Ring],
        }
    }
}
