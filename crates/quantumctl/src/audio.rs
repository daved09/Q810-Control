//! Sound processing: control the PipeWire filters via the daemon.

use anyhow::Result;
use quantum_core::audio;
use quantum_core::ipc::{AudioStatus, Command as Ipc};

use crate::cli::AudioCmd;
use crate::daemon::{audio_settings_or_default, request, update_audio};

pub fn cmd_audio(c: &AudioCmd, json: bool) -> Result<()> {
    let st = match c {
        AudioCmd::Config { which } => return print_config(which),
        AudioCmd::Status => request(Ipc::GetState)?,
        AudioCmd::Enable { state } => update_audio(|s| s.enabled = state.is_on())?,
        AudioCmd::Surround { state, hrtf } => update_audio(|s| {
            s.surround = state.is_on();
            if let Some(h) = hrtf {
                s.hrtf_file = Some(std::fs::canonicalize(h).unwrap_or_else(|_| h.clone()));
            }
        })?,
        AudioCmd::Mic { state, threshold } => update_audio(|s| {
            s.mic_noise_suppression = state.is_on();
            if let Some(t) = threshold {
                s.mic_vad_threshold = t.clamp(0.0, 99.0);
            }
        })?,
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&st.audio_status)?);
    } else {
        print_status(&st.audio_status);
    }
    Ok(())
}

/// Prints the generated PipeWire configuration; works without a running daemon too.
fn print_config(which: &str) -> Result<()> {
    let s = audio_settings_or_default();
    let nodes = audio::jbl_nodes(&audio::pw_nodes().unwrap_or_default());
    let game = nodes.game_sink.unwrap_or_else(|| "<JBL Game>".into());
    let v = match which {
        "game" => audio::game_config(&s, &game),
        "surround" => {
            let hrtf = s
                .hrtf_file
                .clone()
                .or_else(|| audio::find_hrtf_files().into_iter().next());
            audio::surround_config(&s, &game, &hrtf.unwrap_or_else(|| "<hrtf.sofa>".into()))
        }
        _ => audio::mic_config(
            &s,
            &nodes
                .chat_source
                .unwrap_or_else(|| "<JBL chat microphone>".into()),
        ),
    };
    println!("{}", serde_json::to_string_pretty(&v)?);
    Ok(())
}

fn print_status(a: &AudioStatus) {
    let yn = |b: bool| if b { "running" } else { "off" };
    println!("Game (EQ)        : {}", yn(a.game_running));
    println!("7.1 Surround     : {}", yn(a.surround_running));
    println!("Mic-Filter       : {}", yn(a.mic_running));
    println!(
        "RNNoise-Plugin   : {}",
        if a.rnnoise_available {
            "installed"
        } else {
            "missing (package noise-suppression-for-voice)"
        }
    );
    println!(
        "HRTF files       : {}",
        if a.hrtf_files.is_empty() {
            "none found".into()
        } else {
            a.hrtf_files.len().to_string()
        }
    );
    println!(
        "JBL game output  : {}",
        a.nodes.game_sink.as_deref().unwrap_or("?")
    );
    println!(
        "JBL chat mic     : {}",
        a.nodes.chat_source.as_deref().unwrap_or("?")
    );
    for e in &a.errors {
        eprintln!("  Note: {e}");
    }
}
