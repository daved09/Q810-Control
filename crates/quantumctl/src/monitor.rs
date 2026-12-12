//! Live display of the input reports from the headset.

use anyhow::Result;
use quantum_core::protocol::{self, Event};
use quantum_core::{Headset, HidRaw};

use crate::util::{hex, time_hms};

pub fn cmd_monitor(dev: &mut HidRaw, json: bool) -> Result<()> {
    eprintln!("Waiting for events from the headset (Ctrl+C to quit) …");
    loop {
        let Some(data) = dev.read_input(None)? else {
            continue;
        };
        let Some(ev) = protocol::parse_input(&data) else {
            continue;
        };
        let now = time_hms();
        // The notification carries no name; read it right away.
        let bt_device = match ev {
            Event::Bluetooth(true) => Headset::new(&mut *dev).bluetooth_device().ok().flatten(),
            _ => None,
        };
        if json {
            let mut line = serde_json::json!({ "time": now, "event": ev, "raw": hex(&data) });
            if let Some(name) = &bt_device {
                line["bluetooth_device"] = name.as_str().into();
            }
            println!("{line}");
        } else {
            let extra = bt_device.map(|n| format!("  {n}")).unwrap_or_default();
            println!("{now}  {ev:?}{extra}   (raw: {})", hex(&data));
        }
    }
}
