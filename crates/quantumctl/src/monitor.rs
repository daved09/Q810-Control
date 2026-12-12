//! Live display of the input reports from the headset.

use anyhow::Result;
use quantum_core::protocol;
use quantum_core::HidRaw;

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
        if json {
            println!(
                "{}",
                serde_json::json!({ "time": now, "event": ev, "raw": hex(&data) })
            );
        } else {
            println!("{now}  {ev:?}   (raw: {})", hex(&data));
        }
    }
}
