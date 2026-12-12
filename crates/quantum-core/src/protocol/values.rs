//! Encoding of simple single values: auto-off, balance, microphone, firmware, serial number,
//! Bluetooth device name.

use crate::Error;

/// Auto power-off. The device stores minutes / 5; only these values are tested on the device.
pub const AUTO_OFF_CHOICES: [u16; 4] = [0, 30, 60, 120];

pub fn encode_auto_off(minutes: u16) -> Result<u8, Error> {
    if AUTO_OFF_CHOICES.contains(&minutes) {
        Ok((minutes / 5) as u8)
    } else {
        Err(Error::InvalidValue(format!(
            "auto-off {minutes} min; allowed: 0, 30, 60, 120"
        )))
    }
}

pub fn decode_auto_off(raw: u8) -> u16 {
    raw as u16 * 5
}

/// Game/chat dial: 0 = full chat, 16 = full game, center 8 (measured on the device).
pub const BALANCE_MAX: u8 = 16;

/// Microphone state (0x67 / input 0x06): 0 = muted, 1 = active (confirmed on the device).
pub fn mic_muted(raw: u8) -> bool {
    raw == 0
}

/// Firmware version: 12 bytes = 4× (build, minor, major) for IC1…IC4.
pub fn decode_firmware(raw: &[u8]) -> Vec<String> {
    raw.as_chunks::<3>()
        .0
        .iter()
        .take(4)
        .map(|c| format!("{}.{}.{}", c[2], c[1], c[0]))
        .collect()
}

/// Serial number: ASCII, padded with null bytes.
pub fn decode_string(raw: &[u8]) -> String {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    String::from_utf8_lossy(&raw[..end]).trim().to_string()
}

/// Length of the Bluetooth device name report (0x5B) without the ID.
pub const BT_DEVICE_NAME_LEN: usize = 63;

/// Bluetooth device name (0x5B): byte 0 = name length, byte 1 = unknown (0 so far),
/// then the name as UTF-8. `None` if the length is 0.
pub fn decode_bt_name(raw: &[u8]) -> Option<String> {
    let (&len, rest) = raw.split_first()?;
    let name = rest.get(1..)?;
    let name = &name[..(len as usize).min(name.len())];
    let s = String::from_utf8_lossy(name)
        .trim_end_matches('\0')
        .trim()
        .to_string();
    (!s.is_empty()).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_off() {
        assert_eq!(encode_auto_off(30).unwrap(), 6);
        assert_eq!(encode_auto_off(120).unwrap(), 24);
        assert!(encode_auto_off(45).is_err());
        assert_eq!(decode_auto_off(12), 60);
    }

    #[test]
    fn firmware_and_mic() {
        let raw = [0, 3, 2, 0, 3, 2, 1, 0, 2, 0, 3, 2];
        assert_eq!(
            decode_firmware(&raw),
            vec!["2.3.0", "2.3.0", "2.0.1", "2.3.0"]
        );
        assert!(mic_muted(0) && !mic_muted(1));
    }

    #[test]
    fn bt_name() {
        // As read from the device, including stale bytes after the name.
        let mut raw = vec![9, 0];
        raw.extend_from_slice(b"Pixel 10a");
        raw.extend_from_slice(&[2, 0, 0]);
        assert_eq!(decode_bt_name(&raw).as_deref(), Some("Pixel 10a"));
        assert_eq!(decode_bt_name(&[0; 63]), None);
        assert_eq!(decode_bt_name(&[200, 0, b'A']).as_deref(), Some("A"));
        assert_eq!(decode_bt_name(&[]), None);
    }
}
