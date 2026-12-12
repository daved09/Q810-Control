//! Encoding of simple single values: auto-off, balance, microphone, firmware, serial number.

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

/// Game/chat dial: end stops 0 and 16, center 8 (measured on the device).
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
}
