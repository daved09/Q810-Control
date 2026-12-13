//! Equalizer commands (via the daemon).

use anyhow::Result;
use quantum_core::ipc::Command as Ipc;
use quantum_core::presets::{self, EQ_FREQS};

use crate::cli::EqCmd;
use crate::daemon::{request, update_audio};

pub fn cmd_eq(c: &EqCmd, json: bool) -> Result<()> {
    match c {
        EqCmd::Presets => {
            for p in presets::eq_presets() {
                let g: Vec<String> = p.gains.iter().map(|g| format!("{g:+}")).collect();
                let tag = if p.custom { " (custom)" } else { "" };
                println!("{:<30} {}", format!("{}{tag}", p.name), g.join(" "));
            }
        }
        EqCmd::Preset { name } => {
            request(Ipc::ApplyEqPreset { name: name.clone() })?;
        }
        EqCmd::Save { name } => {
            let st = request(Ipc::SaveEqPreset { name: name.clone() })?;
            println!(
                "Saved as '{}'",
                st.audio.eq_preset.as_deref().unwrap_or(name)
            );
        }
        EqCmd::Delete { name } => {
            request(Ipc::DeleteEqPreset { name: name.clone() })?;
        }
        EqCmd::Set { gains } => {
            let mut arr = [0f32; 10];
            arr.copy_from_slice(gains);
            update_audio(|s| {
                s.eq_gains = arr;
                s.eq_preset = None;
            })?;
        }
        EqCmd::Show => show(json)?,
    }
    Ok(())
}

fn show(json: bool) -> Result<()> {
    let st = request(Ipc::GetState)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&st.audio)?);
        return Ok(());
    }
    println!(
        "Preset: {}",
        st.audio.eq_preset.as_deref().unwrap_or("custom")
    );
    println!("Preamp: {:.1} dB", st.audio_status.preamp_db);
    for (f, g) in EQ_FREQS.iter().zip(st.audio.eq_gains) {
        let bar = "█".repeat((g.abs() * 2.0) as usize);
        println!(
            "{:>6} Hz {:+5.1} dB {}{}",
            f,
            g,
            if g < 0.0 { "-" } else { "+" },
            bar
        );
    }
    Ok(())
}
