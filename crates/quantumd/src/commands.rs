// --- Commands ----------------------------------------------------------------

use quantum_core::audio::AudioSettings;
use quantum_core::ipc::Command;
use quantum_core::{presets, Error, Headset, HidRaw};

use crate::settings::save_settings;
use crate::state::{refresh, Shared};

pub(crate) fn handle(shared: &Shared, cmd: Command) -> Result<(), String> {
    let device =
        |f: &dyn Fn(&mut Headset<&mut HidRaw>) -> Result<(), Error>| -> Result<(), String> {
            let mut inner = shared.inner.lock().unwrap();
            let dev = inner
                .cmd_dev
                .as_mut()
                .ok_or_else(|| Error::NotFound.to_string())?;
            let r = f(&mut Headset::new(dev)).map_err(|e| e.to_string());
            refresh(&mut inner);
            shared.publish(&inner);
            r
        };
    match cmd {
        Command::GetState | Command::Subscribe => Ok(()),
        Command::Refresh => {
            let mut inner = shared.inner.lock().unwrap();
            // Custom preset files may have changed.
            inner.state.eq_presets = presets::eq_presets();
            inner.state.light_presets = presets::light_presets()
                .into_iter()
                .map(|p| p.name)
                .collect();
            refresh(&mut inner);
            shared.publish(&inner);
            drop(inner);
            reconcile_audio(shared);
            Ok(())
        }
        Command::SetAnc { mode } => device(&|h| h.set_anc(mode)),
        Command::SetSidetone { level } => device(&|h| h.set_sidetone(level)),
        Command::SetAutoOff { minutes } => device(&|h| h.set_auto_off(minutes)),
        Command::SetLight { on } => device(&|h| h.set_light(on)),
        Command::SetLighting { groups } => device(&|h| h.apply_lighting(&groups)),
        Command::ApplyLightPreset { name } => {
            let p =
                presets::light_preset(&name).ok_or(format!("unknown lighting preset '{name}'"))?;
            device(&|h| h.apply_lighting(&p.groups))
        }
        Command::ApplyEqPreset { name } => {
            let p = presets::eq_preset(&name).ok_or(format!("unknown EQ preset '{name}'"))?;
            let mut s = shared.snapshot().audio;
            s.eq_gains = p.gains;
            s.eq_preset = Some(p.name);
            set_audio(shared, s)
        }
        Command::SaveEqPreset { name } => {
            let gains = shared.snapshot().audio.eq_gains;
            let name = presets::save_eq_preset(&name, gains).map_err(|e| e.to_string())?;
            shared.inner.lock().unwrap().state.eq_presets = presets::eq_presets();
            let mut s = shared.snapshot().audio;
            s.eq_preset = Some(name);
            set_audio(shared, s)
        }
        Command::DeleteEqPreset { name } => {
            presets::delete_eq_preset(&name).map_err(|e| e.to_string())?;
            let list = presets::eq_presets();
            let mut s = shared.snapshot().audio;
            // A bundled preset with the same name may show up again; otherwise the
            // current values stay, as custom ones.
            let still = s
                .eq_preset
                .as_deref()
                .and_then(|n| list.iter().find(|p| p.name.eq_ignore_ascii_case(n)))
                .is_some_and(|p| p.gains == s.eq_gains);
            if !still {
                s.eq_preset = None;
            }
            shared.inner.lock().unwrap().state.eq_presets = list;
            set_audio(shared, s)
        }
        Command::SetAudio { mut settings } => {
            let (lo, hi) = presets::EQ_GAIN_RANGE;
            for g in &mut settings.eq_gains {
                if !g.is_finite() {
                    return Err("EQ value is not a number".into());
                }
                *g = g.clamp(lo, hi);
            }
            settings.mic_vad_threshold = settings.mic_vad_threshold.clamp(0.0, 99.0);
            set_audio(shared, settings)
        }
    }
}

fn set_audio(shared: &Shared, settings: AudioSettings) -> Result<(), String> {
    save_settings(&settings);
    {
        let mut inner = shared.inner.lock().unwrap();
        inner.state.audio = settings;
        shared.publish(&inner);
    }
    reconcile_audio(shared);
    Ok(())
}

pub(crate) fn reconcile_audio(shared: &Shared) {
    // Lock order: audio, then inner. Snapshot under the audio lock so a stale one is never applied.
    let mut audio = shared.audio.lock().unwrap();
    let settings = shared.snapshot().audio;
    let status = audio.reconcile(&settings);
    drop(audio);
    let mut inner = shared.inner.lock().unwrap();
    if inner.state.audio_status != status {
        inner.state.audio_status = status;
        shared.publish(&inner);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio_mgr::AudioManager;
    use crate::state::Inner;
    use quantum_core::ipc::State;
    use std::sync::Mutex;

    #[test]
    fn set_audio_publishes_new_settings() {
        // handle() saves settings; keep that away from the real user config.
        let dir = std::env::temp_dir().join(format!("quantumd-test-{}", std::process::id()));
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let mut audio = AudioSettings::default();
        audio.enabled = false;
        audio.make_default = false;
        let (tx, _) = tokio::sync::broadcast::channel(8);
        let shared = Shared {
            inner: Mutex::new(Inner {
                state: State {
                    audio: audio.clone(),
                    ..Default::default()
                },
                cmd_dev: None,
            }),
            audio: Mutex::new(AudioManager::default()),
            tx,
        };
        let mut rx = shared.tx.subscribe();
        audio.eq_preset = Some("Test".into());
        handle(&shared, Command::SetAudio { settings: audio }).unwrap();
        let st = rx.try_recv().expect("state published");
        assert_eq!(st.audio.eq_preset.as_deref(), Some("Test"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
