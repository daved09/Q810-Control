//! quantumd – (unofficial) background daemon for the JBL Quantum 810 Wireless.
//!
//! - watches the dongle (hotplug, notifications such as battery, mute, dial)
//! - manages the PipeWire filters (EQ, 7.1, mic noise suppression)
//! - offers a JSON-lines API on `$XDG_RUNTIME_DIR/quantum810.sock` (CLI, GUI)

mod audio_mgr;
mod commands;
mod device;
mod server;
mod settings;
mod state;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use quantum_core::ipc::{self, State};
use quantum_core::presets;
use tokio::sync::broadcast;

use audio_mgr::AudioManager;
use commands::reconcile_audio;
use device::device_thread;
use server::{bind_socket, serve_client};
use settings::load_settings;
use state::{Inner, Shared};

fn main() -> Result<()> {
    // PDEATHSIG fires when the spawning *thread* exits, so blocking-pool threads must never idle out.
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_keep_alive(Duration::from_secs(u32::MAX.into()))
        .build()?
        .block_on(run())
}

async fn run() -> Result<()> {
    let listener = bind_socket()?;
    let (tx, _) = broadcast::channel(32);
    let state = State {
        audio: load_settings(),
        eq_presets: presets::eq_presets(),
        light_presets: presets::light_presets()
            .into_iter()
            .map(|p| p.name)
            .collect(),
        ..Default::default()
    };
    let shared = Arc::new(Shared {
        inner: Mutex::new(Inner {
            state,
            cmd_dev: None,
        }),
        audio: Mutex::new(AudioManager::default()),
        tx,
    });
    eprintln!("quantumd: listening on {}", ipc::socket_path().display());
    for e in presets::user_preset_errors() {
        eprintln!("quantumd: custom presets: {e} (file is ignored)");
    }

    {
        let sh = shared.clone();
        std::thread::Builder::new()
            .name("device".into())
            .spawn(move || device_thread(sh))?;
    }
    {
        // Adapt filters to devices (hotplug, crashed processes).
        let sh = shared.clone();
        tokio::spawn(async move {
            let mut iv = tokio::time::interval(Duration::from_secs(3));
            loop {
                iv.tick().await;
                let sh2 = sh.clone();
                let _ = tokio::task::spawn_blocking(move || reconcile_audio(&sh2)).await;
            }
        });
    }

    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    loop {
        tokio::select! {
            r = listener.accept() => {
                if let Ok((stream, _)) = r {
                    tokio::spawn(serve_client(shared.clone(), stream));
                }
            }
            _ = tokio::signal::ctrl_c() => break,
            _ = term.recv() => break,
        }
    }
    eprintln!("quantumd: exiting");
    shared.audio.lock().unwrap().shutdown();
    let _ = std::fs::remove_file(ipc::socket_path());
    Ok(())
}
