//! Starts and supervises the PipeWire filter-chain processes (game, surround, mic).

mod live;
mod process;
mod slot;
mod supervise;

use quantum_core::audio::{self, AudioSettings, PwNode};
use quantum_core::ipc::AudioStatus;

use process::stop;
use slot::{idx, Slot, SlotState};

#[derive(Default)]
pub struct AudioManager {
    slots: [SlotState; 3],
    /// Settings whose EQ values were last applied live.
    live: Option<AudioSettings>,
    /// Which virtual sink we last made the default.
    default_sink: Option<String>,
    default_source: Option<String>,
}

impl AudioManager {
    /// Reconciles the running processes with the settings and the available devices.
    /// Returns the new audio state.
    pub fn reconcile(&mut self, settings: &AudioSettings) -> AudioStatus {
        let mut status = AudioStatus {
            rnnoise_available: audio::rnnoise_available(),
            hrtf_files: audio::find_hrtf_files(),
            preamp_db: audio::preamp_db(settings),
            ..Default::default()
        };
        let nodes: Vec<PwNode> = match audio::pw_nodes() {
            Ok(n) => n,
            Err(e) => {
                status
                    .errors
                    .push(format!("PipeWire not reachable: {e}"));
                Vec::new()
            }
        };
        let jbl = audio::jbl_nodes(&nodes);
        status.nodes = jbl.clone();

        let hrtf = settings
            .hrtf_file
            .clone()
            .or_else(|| status.hrtf_files.first().cloned());
        let desired: [(Slot, Option<String>); 3] = [
            (
                Slot::Game,
                if settings.enabled {
                    jbl.game_sink.clone()
                } else {
                    None
                },
            ),
            (
                Slot::Surround,
                match (&jbl.game_sink, &hrtf) {
                    (Some(t), Some(h)) if settings.enabled && settings.surround => {
                        Some(format!("{t}|{}", h.display()))
                    }
                    _ => None,
                },
            ),
            (
                Slot::Mic,
                match &jbl.chat_source {
                    Some(src) if settings.mic_noise_suppression && status.rnnoise_available => {
                        Some(format!("{src}|{}", settings.mic_vad_threshold))
                    }
                    _ => None,
                },
            ),
        ];
        if settings.surround && hrtf.is_none() {
            status
                .errors
                .push("7.1 surround needs a SOFA HRTF file (see README)".into());
        }
        if settings.mic_noise_suppression && !status.rnnoise_available {
            status.errors.push(
                "Mic noise suppression needs the package noise-suppression-for-voice".into(),
            );
        }

        let mut started_any = false;
        for (slot, key) in desired {
            started_any |= self.reconcile_slot(slot, key, settings, &jbl, hrtf.as_ref());
        }

        // Apply EQ live if only the gains changed.
        if !started_any {
            self.apply_live(settings, &nodes);
        } else {
            self.live = Some(settings.clone());
        }

        if settings.make_default {
            self.update_defaults(settings, &jbl);
        }

        let s = &self.slots;
        status.game_running = s[idx(Slot::Game)].proc.is_some();
        status.surround_running = s[idx(Slot::Surround)].proc.is_some();
        status.mic_running = s[idx(Slot::Mic)].proc.is_some();
        for slot in &self.slots {
            if let Some(e) = &slot.error {
                status.errors.push(e.clone());
            }
        }
        status
    }

    pub fn shutdown(&mut self) {
        for st in &mut self.slots {
            if let Some(p) = st.proc.take() {
                stop(p);
            }
        }
    }
}
