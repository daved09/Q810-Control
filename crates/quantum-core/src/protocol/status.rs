//! Cached overall state of the headset.

use serde::{Deserialize, Serialize};

use super::enums::{Anc, Sidetone};
use super::event::Event;

/// Overall state as read by `status`. Fields are `None` if reading failed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub wireless_connected: Option<bool>,
    pub battery_percent: Option<u8>,
    pub anc: Option<Anc>,
    pub sidetone: Option<Sidetone>,
    pub auto_off_minutes: Option<u16>,
    pub light_on: Option<bool>,
    pub mic_state_raw: Option<u8>,
    pub game_chat_balance_raw: Option<u8>,
    /// A Bluetooth device (e.g. a phone) is connected to the headset.
    pub bluetooth_connected: Option<bool>,
    /// Name of that Bluetooth device, if one is connected.
    pub bluetooth_device: Option<String>,
    pub firmware: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<String>,
}

impl Status {
    /// Applies a notification to the cached state.
    pub fn apply(&mut self, ev: &Event) {
        match *ev {
            Event::Anc(v) => self.anc = Anc::from_u8(v),
            Event::Bluetooth(v) => {
                self.bluetooth_connected = Some(v);
                // The name is not part of the notification; the caller re-reads it.
                self.bluetooth_device = None;
            }
            Event::Mic(v) => self.mic_state_raw = Some(v),
            Event::Light(v) => self.light_on = Some(v),
            Event::Battery(v) => self.battery_percent = Some(v),
            Event::Wireless(v) => self.wireless_connected = Some(v),
            Event::Balance(v) => self.game_chat_balance_raw = Some(v),
            Event::Sidetone(v) => self.sidetone = Sidetone::from_u8(v),
            Event::Unknown { .. } => {}
        }
    }
}
