//! Notifications from the headset (input reports) and their parser.

use serde::{Deserialize, Serialize};

use super::id;

/// Notification from the headset (input report).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", content = "value", rename_all = "snake_case")]
pub enum Event {
    Anc(u8),
    /// Bluetooth device connected to the headset (true) or disconnected (false).
    Bluetooth(bool),
    Mic(u8),
    Light(bool),
    Battery(u8),
    Wireless(bool),
    Balance(u8),
    Sidetone(u8),
    Unknown { id: u8, data: Vec<u8> },
}

pub fn parse_input(data: &[u8]) -> Option<Event> {
    let (&rid, rest) = data.split_first()?;
    let v = rest.first().copied();
    Some(match (rid, v) {
        (id::IN_ANC, Some(v)) => Event::Anc(v),
        (id::IN_BT_STATE, Some(v)) => Event::Bluetooth(v == 1),
        (id::IN_MIC, Some(v)) => Event::Mic(v),
        (id::IN_LIGHT, Some(v)) => Event::Light(v == 1),
        (id::IN_BATTERY, Some(v)) => Event::Battery(v),
        (id::IN_WIRELESS, Some(v)) => Event::Wireless(v == 1),
        (id::IN_BALANCE, Some(v)) => Event::Balance(v),
        (id::SIDETONE_GET, Some(v)) => Event::Sidetone(v),
        _ => Event::Unknown {
            id: rid,
            data: rest.to_vec(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_parsing() {
        assert_eq!(parse_input(&[0x08, 0x5A]), Some(Event::Battery(90)));
        assert_eq!(parse_input(&[0x09, 0x01]), Some(Event::Wireless(true)));
        assert_eq!(parse_input(&[0x03, 0x00]), Some(Event::Bluetooth(false)));
        assert_eq!(parse_input(&[0x03, 0x01]), Some(Event::Bluetooth(true)));
        assert_eq!(
            parse_input(&[0x42, 0x01]),
            Some(Event::Unknown {
                id: 0x42,
                data: vec![1]
            })
        );
        assert_eq!(parse_input(&[]), None);
    }
}
