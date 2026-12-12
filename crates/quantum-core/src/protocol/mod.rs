//! Control protocol of the JBL Quantum 810 Wireless (see PROTOCOL.md).
//!
//! Frame format: byte 0 = report ID, followed by the value as a packed struct (little-endian).
//! Reading/writing via feature reports; notifications arrive as input reports.

pub mod id;

mod enums;
mod event;
mod lighting;
mod status;
mod values;

pub use enums::{Anc, Effect, LedGroup, Sidetone};
pub use event::{parse_input, Event};
pub use lighting::{
    lighting_reports, KeyFrame, LightingGroup, LIGHT_SEND_INTERVAL_MS, LIGHT_SPEEDS, MAX_KEYFRAMES,
};
pub use status::Status;
pub use values::{
    decode_auto_off, decode_bt_name, decode_firmware, decode_string, encode_auto_off, mic_muted,
    AUTO_OFF_CHOICES, BALANCE_MAX, BT_DEVICE_NAME_LEN,
};

pub const VENDOR_ID: u16 = 0x0ECB;
/// 2.4 GHz dongle. Only this one is supported.
pub const PRODUCT_ID_DONGLE: u16 = 0x2069;
/// Vendor-specific usage page of the HID control interface.
pub const USAGE_PAGE: u16 = 0xFF13;

/// Firmware update, factory reset and reboot: never sent by this software.
pub fn is_blocked(report_id: u8) -> bool {
    matches!(report_id, 0x53 | 0x59 | 0x60) || (0xF0..=0xF6).contains(&report_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocklist() {
        assert!(is_blocked(0x53) && is_blocked(0xF4) && is_blocked(0x60));
        assert!(!is_blocked(0x49));
    }
}
