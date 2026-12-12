//! Core of an independent Linux control for the JBL Quantum 810 Wireless.
//! Not an official product of the manufacturer; for the protocol see PROTOCOL.md.
//!
//! - [`protocol`] – report IDs, value types, notifications
//! - [`hidraw`] – device discovery and feature reports via /dev/hidrawN
//! - [`headset`] – high-level API (read status, ANC, sidetone, lighting …)
//! - [`presets`] – EQ and lighting presets (own examples + user-defined)
//! - [`audio`] – PipeWire filter-chain configuration (EQ, virtual 7.1, mic noise suppression)
//! - [`ipc`] – messages between daemon and clients (CLI, GUI)

pub mod audio;
pub mod headset;
pub mod hidraw;
pub mod ipc;
pub mod presets;
pub mod protocol;

use std::path::PathBuf;

pub use headset::Headset;
pub use hidraw::{find_devices, DryRun, HidRaw, Transport};

#[derive(Debug, Clone, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum Error {
    #[error("No JBL Quantum 810 found (is the dongle plugged in?)")]
    NotFound,
    #[error("Permission denied for {0}. Install the udev rule (see README).")]
    Permission(PathBuf),
    #[error("Dongle was disconnected")]
    Disconnected,
    #[error("Report 0x{0:02X}: no data (headset off or not connected?)")]
    NoData(u8),
    #[error("Report 0x{0:02X}: unexpected value {1}")]
    Unexpected(u8, u8),
    #[error("Report 0x{0:02X} is blocked (firmware/reset/reboot)")]
    Blocked(u8),
    #[error("Invalid value: {0}")]
    InvalidValue(String),
    #[error("{0}")]
    Io(String),
}

/// Configuration directory `$XDG_CONFIG_HOME/quantum810` (default `~/.config/quantum810`).
pub fn config_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|d| d.join("quantum810"))
}
