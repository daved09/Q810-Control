//! Supervision and (re)start of the filter processes per slot.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use quantum_core::audio::{self, AudioSettings, JblNodes};

use super::process::{spawn, stop, Proc};
use super::slot::{idx, Slot, MAX_FAILURES};
use super::AudioManager;

impl AudioManager {
    /// true if a process was restarted.
    pub(super) fn reconcile_slot(
        &mut self,
        slot: Slot,
        key: Option<String>,
        settings: &AudioSettings,
        jbl: &JblNodes,
        hrtf: Option<&PathBuf>,
    ) -> bool {
        let st = &mut self.slots[idx(slot)];
        if st.key != key {
            st.failures = 0;
            st.error = None;
            st.key = key.clone();
        }
        // Crashed?
        if let Some(p) = &mut st.proc {
            if let Ok(Some(code)) = p.child.try_wait() {
                let short = p.started.elapsed() < Duration::from_secs(5);
                st.failures += if short { 1 } else { 0 };
                st.error = Some(format!(
                    "PipeWire filter '{}' exited ({code})",
                    slot.name()
                ));
                st.proc = None;
            }
        }
        // Wrong configuration or no longer wanted → stop.
        if st
            .proc
            .as_ref()
            .is_some_and(|p| Some(&p.key) != key.as_ref())
        {
            stop(st.proc.take().unwrap());
        }
        let Some(key) = key else { return false };
        if st.proc.is_some() || st.failures >= MAX_FAILURES {
            return false;
        }
        let conf = match slot {
            Slot::Game => {
                audio::game_config(settings, jbl.game_sink.as_deref().unwrap_or_default())
            }
            Slot::Surround => audio::surround_config(
                settings,
                jbl.game_sink.as_deref().unwrap_or_default(),
                hrtf.unwrap(),
            ),
            Slot::Mic => {
                audio::mic_config(settings, jbl.chat_source.as_deref().unwrap_or_default())
            }
        };
        match spawn(slot, &conf) {
            Ok(child) => {
                eprintln!("quantumd: filter '{}' started", slot.name());
                st.proc = Some(Proc {
                    child,
                    key,
                    started: Instant::now(),
                });
                st.error = None;
                true
            }
            Err(e) => {
                st.failures += 1;
                st.error = Some(format!(
                    "filter '{}' cannot be started: {e}",
                    slot.name()
                ));
                false
            }
        }
    }
}
