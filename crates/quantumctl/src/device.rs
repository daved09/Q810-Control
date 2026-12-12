//! Commands that talk to the dongle directly via hidraw.

use anyhow::{anyhow, bail, Result};
use quantum_core::presets;
use quantum_core::protocol::{self, LightingGroup, Status};
use quantum_core::{find_devices, Headset, Transport};

use crate::cli::{Cli, Cmd, LightCmd};
use crate::util::{hex, parse_color, parse_hex, parse_u8};

pub fn cmd_list(json: bool) -> Result<()> {
    let devs = find_devices();
    if json {
        let v: Vec<_> = devs.iter().map(|d| d.path.display().to_string()).collect();
        println!("{}", serde_json::to_string_pretty(&v)?);
        return Ok(());
    }
    if devs.is_empty() {
        bail!("No JBL Quantum 810 found");
    }
    for d in devs {
        println!(
            "{}  {:04X}:{:04X}  Quantum 810 Wireless (Dongle)",
            d.path.display(),
            d.vendor_id,
            d.product_id
        );
    }
    Ok(())
}

pub fn device_cmd<T: Transport>(h: &mut Headset<T>, cli: &Cli) -> Result<()> {
    match &cli.cmd {
        Cmd::Status => {
            let st = h.status();
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&st)?);
            } else {
                print_status(&st);
            }
        }
        Cmd::Anc { mode } => h.set_anc((*mode).into())?,
        Cmd::Sidetone { level } => h.set_sidetone((*level).into())?,
        Cmd::Autooff { minutes } => {
            let m = if minutes == "off" {
                0
            } else {
                minutes.parse()?
            };
            h.set_auto_off(m)?
        }
        Cmd::Light(lc) => light_cmd(h, lc)?,
        Cmd::Monitor => bail!("monitor needs a real device (no --dry-run)"),
        Cmd::Raw {
            report_id,
            length,
            set,
            force,
        } => raw_cmd(h, report_id, *length, set.as_deref(), *force)?,
        Cmd::List | Cmd::Eq(_) | Cmd::Audio(_) | Cmd::Ipc { .. } => {
            unreachable!("handled in run()")
        }
    }
    Ok(())
}

fn light_cmd<T: Transport>(h: &mut Headset<T>, lc: &LightCmd) -> Result<()> {
    match lc {
        LightCmd::On => h.set_light(true)?,
        LightCmd::Off => h.set_light(false)?,
        LightCmd::Presets => presets::light_presets()
            .iter()
            .for_each(|p| println!("{}", p.name)),
        LightCmd::Preset { name } => {
            let p = presets::light_preset(name).ok_or_else(|| {
                let names: Vec<_> = presets::light_presets()
                    .into_iter()
                    .map(|p| p.name)
                    .collect();
                anyhow!("Unknown preset. Available: {}", names.join(", "))
            })?;
            h.apply_lighting(&p.groups)?
        }
        LightCmd::Color {
            color,
            group,
            effect,
            speed,
        } => {
            let (r, g, b) = parse_color(color)?;
            let eff = (*effect).into();
            let groups: Vec<_> = group
                .led_groups()
                .iter()
                .map(|&g0| LightingGroup::solid(g0, r, g, b, eff, *speed))
                .collect();
            h.apply_lighting(&groups)?
        }
    }
    Ok(())
}

fn raw_cmd<T: Transport>(
    h: &mut Headset<T>,
    report_id: &str,
    length: usize,
    set: Option<&str>,
    force: bool,
) -> Result<()> {
    let rid = parse_u8(report_id)?;
    match set {
        None => {
            let v = h.raw_get(rid, length)?;
            println!("{}", hex(&v));
        }
        Some(hexval) => {
            if !force {
                bail!("Raw SET only with --force");
            }
            let mut data = vec![rid];
            data.extend(parse_hex(hexval)?);
            h.raw_set(&data)?;
        }
    }
    Ok(())
}

fn print_status(st: &Status) {
    fn opt<T>(v: &Option<T>, f: impl Fn(&T) -> String) -> String {
        v.as_ref().map(f).unwrap_or_else(|| "?".into())
    }
    let rows = [
        (
            "Wireless link",
            opt(&st.wireless_connected, |v| {
                if *v { "connected" } else { "disconnected" }.into()
            }),
        ),
        (
            "Battery",
            opt(&st.battery_percent, |v| {
                if *v <= 100 {
                    format!("{v} %")
                } else {
                    format!("unknown (0x{v:02X})")
                }
            }),
        ),
        ("ANC", opt(&st.anc, |v| v.label().into())),
        ("Sidetone", opt(&st.sidetone, |v| v.name().into())),
        (
            "Auto-Off",
            opt(&st.auto_off_minutes, |v| {
                if *v == 0 {
                    "off".into()
                } else {
                    format!("{v} min")
                }
            }),
        ),
        (
            "Lighting",
            opt(&st.light_on, |v| if *v { "on" } else { "off" }.into()),
        ),
        (
            "Microphone",
            opt(&st.mic_state_raw, |v| {
                if protocol::mic_muted(*v) {
                    "muted".into()
                } else {
                    "active".into()
                }
            }),
        ),
        (
            "Game/chat dial",
            opt(&st.game_chat_balance_raw, |v| {
                let mid = protocol::BALANCE_MAX / 2;
                let side = match v.cmp(&mid) {
                    std::cmp::Ordering::Less => "towards chat",
                    std::cmp::Ordering::Equal => "centered",
                    std::cmp::Ordering::Greater => "towards game",
                };
                format!("{v} of {} ({side}; 0 = chat, {} = game)", protocol::BALANCE_MAX, protocol::BALANCE_MAX)
            }),
        ),
        (
            "Bluetooth",
            opt(&st.bluetooth_connected, |v| {
                match (v, &st.bluetooth_device) {
                    (true, Some(name)) => format!("connected ({name})"),
                    (true, None) => "connected".into(),
                    (false, _) => "not connected".into(),
                }
            }),
        ),
        ("Firmware", opt(&st.firmware, |v| v.join(" / "))),
    ];
    for (k, v) in rows {
        println!("{k:<16}: {v}");
    }
    for e in &st.errors {
        eprintln!("  Note: {e}");
    }
}
