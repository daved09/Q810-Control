//! High-level API for the headset over any [`Transport`].

use std::thread::sleep;
use std::time::Duration;

use crate::hidraw::Transport;
use crate::protocol::{self, id, Anc, LightingGroup, Sidetone, Status};
use crate::Error;

pub struct Headset<T: Transport> {
    t: T,
    /// Delay between lighting reports; 0 in tests.
    pub light_interval: Duration,
}

impl<T: Transport> Headset<T> {
    pub fn new(t: T) -> Self {
        Headset {
            t,
            light_interval: Duration::from_millis(protocol::LIGHT_SEND_INTERVAL_MS),
        }
    }

    pub fn transport(&self) -> &T {
        &self.t
    }

    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.t
    }

    pub fn into_inner(self) -> T {
        self.t
    }

    pub fn get_u8(&mut self, report_id: u8) -> Result<u8, Error> {
        Ok(self.t.get_feature(report_id, 1)?[0])
    }

    fn set_u8(&mut self, report_id: u8, v: u8) -> Result<(), Error> {
        self.t.set_feature(&[report_id, v])
    }

    /// Raw read; firmware/reset/reboot IDs are blocked.
    pub fn raw_get(&mut self, report_id: u8, len: usize) -> Result<Vec<u8>, Error> {
        if protocol::is_blocked(report_id) {
            return Err(Error::Blocked(report_id));
        }
        self.t.get_feature(report_id, len)
    }

    pub fn raw_set(&mut self, data: &[u8]) -> Result<(), Error> {
        match data.first() {
            None => Err(Error::InvalidValue("empty report".into())),
            Some(&rid) if protocol::is_blocked(rid) => Err(Error::Blocked(rid)),
            Some(_) => self.t.set_feature(data),
        }
    }

    pub fn battery(&mut self) -> Result<u8, Error> {
        self.get_u8(id::BATTERY)
    }

    /// Name of the Bluetooth device connected to the headset, `None` if there is none.
    pub fn bluetooth_device(&mut self) -> Result<Option<String>, Error> {
        Ok(protocol::decode_bt_name(&self.t.get_feature(
            id::BT_DEVICE_NAME,
            protocol::BT_DEVICE_NAME_LEN,
        )?))
    }

    pub fn status(&mut self) -> Status {
        let mut st = Status::default();
        let mut errors = Vec::new();
        macro_rules! read {
            ($field:ident, $e:expr) => {
                match $e {
                    Ok(v) => st.$field = Some(v),
                    Err(err) => {
                        // With the dongle unplugged, don't collect the same error 10 times.
                        let disconnected = matches!(err, Error::Disconnected);
                        errors.push(err.to_string());
                        if disconnected {
                            st.errors = errors;
                            return st;
                        }
                    }
                }
            };
        }
        read!(
            wireless_connected,
            self.get_u8(id::WIRELESS).map(|v| v == 1)
        );
        read!(battery_percent, self.get_u8(id::BATTERY));
        read!(
            anc,
            self.get_u8(id::ANC_GET)
                .and_then(|v| Anc::from_u8(v).ok_or(Error::Unexpected(id::ANC_GET, v)))
        );
        read!(
            sidetone,
            self.get_u8(id::SIDETONE_GET)
                .and_then(|v| Sidetone::from_u8(v).ok_or(Error::Unexpected(id::SIDETONE_GET, v)))
        );
        read!(
            auto_off_minutes,
            self.get_u8(id::AUTO_OFF).map(protocol::decode_auto_off)
        );
        read!(light_on, self.get_u8(id::LIGHT_GET).map(|v| v == 1));
        read!(mic_state_raw, self.get_u8(id::MIC_STATE));
        read!(game_chat_balance_raw, self.get_u8(id::BALANCE));
        read!(
            bluetooth_connected,
            self.get_u8(id::BT_STATE).map(|v| v == 1)
        );
        if st.bluetooth_connected == Some(true) {
            match self.bluetooth_device() {
                Ok(name) => st.bluetooth_device = name,
                Err(err) => errors.push(err.to_string()),
            }
        }
        read!(
            firmware,
            self.t
                .get_feature(id::FW_VERSION, 12)
                .map(|r| protocol::decode_firmware(&r))
        );
        st.errors = errors;
        st
    }

    pub fn serial(&mut self) -> Result<String, Error> {
        Ok(protocol::decode_string(
            &self.t.get_feature(id::SERIAL, 16)?,
        ))
    }

    pub fn set_anc(&mut self, mode: Anc) -> Result<(), Error> {
        if mode == Anc::AmbientAware {
            return Err(Error::InvalidValue(
                "Ambient Aware is not supported by the Q810".into(),
            ));
        }
        self.set_u8(id::ANC_SET, mode.as_u8())
    }

    pub fn set_sidetone(&mut self, level: Sidetone) -> Result<(), Error> {
        self.set_u8(id::SIDETONE_SET, level.as_u8())
    }

    pub fn set_auto_off(&mut self, minutes: u16) -> Result<(), Error> {
        let raw = protocol::encode_auto_off(minutes)?;
        self.set_u8(id::AUTO_OFF, raw)
    }

    pub fn set_light(&mut self, on: bool) -> Result<(), Error> {
        self.set_u8(id::LIGHT_SET, on as u8)
    }

    /// For the sequence see PROTOCOL.md ("Lighting"). The light stays on afterwards,
    /// because whoever sets a color wants to see it.
    pub fn apply_lighting(&mut self, groups: &[LightingGroup]) -> Result<(), Error> {
        let reports = protocol::lighting_reports(groups)?;
        let on = self.get_u8(id::LIGHT_GET).unwrap_or(0) == 1;
        if !on {
            self.set_light(true)?;
            sleep(self.light_interval);
        }
        for r in reports {
            self.t.set_feature(&r)?;
            sleep(self.light_interval);
        }
        self.set_light(true)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::protocol::{Effect, LedGroup};
    use std::collections::HashMap;

    /// Simulated device: GET returns stored values, SET is logged and stored.
    #[derive(Default)]
    pub struct Fake {
        pub values: HashMap<u8, Vec<u8>>,
        pub sent: Vec<Vec<u8>>,
    }

    impl Transport for Fake {
        fn get_feature(&mut self, rid: u8, len: usize) -> Result<Vec<u8>, Error> {
            let mut v = self.values.get(&rid).cloned().ok_or(Error::NoData(rid))?;
            v.resize(len, 0);
            Ok(v)
        }
        fn set_feature(&mut self, data: &[u8]) -> Result<(), Error> {
            self.sent.push(data.to_vec());
            // SET IDs whose value can be read via a GET ID
            let get = match data[0] {
                id::ANC_SET => id::ANC_GET,
                id::SIDETONE_SET => id::SIDETONE_GET,
                id::LIGHT_SET => id::LIGHT_GET,
                other => other,
            };
            self.values.insert(get, data[1..].to_vec());
            Ok(())
        }
    }

    fn fake() -> Headset<Fake> {
        let mut f = Fake::default();
        for (k, v) in [
            (id::WIRELESS, vec![1]),
            (id::BATTERY, vec![0x5A]),
            (id::ANC_GET, vec![1]),
            (id::SIDETONE_GET, vec![0]),
            (id::AUTO_OFF, vec![6]),
            (id::LIGHT_GET, vec![0]),
            (id::MIC_STATE, vec![0]),
            (id::BALANCE, vec![15]),
            (id::BT_STATE, vec![1]),
            (id::BT_DEVICE_NAME, b"\x09\x00Pixel 10a".to_vec()),
            (id::FW_VERSION, vec![0, 3, 2, 0, 3, 2, 1, 0, 2, 0, 3, 2]),
        ] {
            f.values.insert(k, v);
        }
        let mut h = Headset::new(f);
        h.light_interval = Duration::ZERO;
        h
    }

    #[test]
    fn status_reads_all_fields() {
        let st = fake().status();
        assert!(st.errors.is_empty(), "{:?}", st.errors);
        assert_eq!(st.battery_percent, Some(90));
        assert_eq!(st.anc, Some(Anc::Anc));
        assert_eq!(st.auto_off_minutes, Some(30));
        assert_eq!(st.bluetooth_connected, Some(true));
        assert_eq!(st.bluetooth_device.as_deref(), Some("Pixel 10a"));
        assert_eq!(st.firmware.unwrap()[2], "2.0.1");
    }

    #[test]
    fn setters_send_expected_reports() {
        let mut h = fake();
        h.set_anc(Anc::TalkThrough).unwrap();
        h.set_sidetone(Sidetone::Medium).unwrap();
        h.set_auto_off(60).unwrap();
        assert_eq!(
            h.transport().sent,
            vec![vec![0x46, 2], vec![0x5D, 2], vec![0x75, 12]]
        );
        assert!(h.set_anc(Anc::AmbientAware).is_err());
        assert!(h.raw_set(&[0x60, 0]).is_err());
        assert!(h.raw_get(0xF4, 63).is_err());
    }

    #[test]
    fn lighting_turns_light_on_first() {
        let mut h = fake();
        h.apply_lighting(&[LightingGroup::solid(
            LedGroup::Ring,
            255,
            0,
            0,
            Effect::Solid,
            100,
        )])
        .unwrap();
        let sent = &h.transport().sent;
        assert_eq!(sent.first().unwrap(), &vec![0x4B, 1]);
        assert_eq!(sent[1], vec![0x4C, 1, 100, 1]);
        assert_eq!(sent[2], vec![0x4D, 1, 0, 255, 0, 0, 1, 0]);
        assert_eq!(sent.last().unwrap(), &vec![0x4B, 1]);
    }
}
