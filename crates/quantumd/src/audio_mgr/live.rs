//! Live tracking of EQ parameters and default devices.

use quantum_core::audio::{
    self, AudioSettings, JblNodes, PwNode, GAME_SINK, MIC_SOURCE, SURROUND_SINK,
};

use super::slot::{idx, Slot};
use super::AudioManager;

impl AudioManager {
    pub(super) fn apply_live(&mut self, settings: &AudioSettings, nodes: &[PwNode]) {
        let changed = match &self.live {
            Some(prev) => prev.eq_gains != settings.eq_gains,
            None => true,
        };
        if !changed {
            return;
        }
        let find = |name: &str| nodes.iter().find(|n| n.name == name).map(|n| n.id);
        let mut ok = true;
        for (slot, prefixes) in [(Slot::Game, &[""][..]), (Slot::Surround, &["L", "R"][..])] {
            if self.slots[idx(slot)].proc.is_none() {
                continue;
            }
            match find(slot.node()) {
                Some(id) => {
                    if let Err(e) =
                        audio::set_live_params(id, &audio::live_params(settings, prefixes))
                    {
                        eprintln!("quantumd: setting EQ live failed: {e}");
                        ok = false;
                    }
                }
                None => ok = false, // node not there yet; retry on the next pass
            }
        }
        if ok {
            self.live = Some(settings.clone());
        }
    }

    pub(super) fn update_defaults(&mut self, settings: &AudioSettings, jbl: &JblNodes) {
        let s = &self.slots;
        let want_sink = if s[idx(Slot::Surround)].proc.is_some() && settings.surround {
            Some(SURROUND_SINK.to_string())
        } else if s[idx(Slot::Game)].proc.is_some() {
            Some(GAME_SINK.to_string())
        } else {
            // We had set a virtual sink that no longer exists → back to the headset.
            self.default_sink.as_ref().and(jbl.game_sink.clone())
        };
        if want_sink != self.default_sink {
            if let Some(name) = &want_sink {
                // The node appears shortly after the process starts; retry later until then.
                if audio::set_default_sink(name).is_ok() {
                    self.default_sink = if name.starts_with("quantum_") {
                        want_sink.clone()
                    } else {
                        None
                    };
                }
            } else {
                self.default_sink = None;
            }
        }
        let want_source = if s[idx(Slot::Mic)].proc.is_some() {
            Some(MIC_SOURCE.to_string())
        } else {
            self.default_source.as_ref().and(jbl.chat_source.clone())
        };
        if want_source != self.default_source {
            if let Some(name) = &want_source {
                if audio::set_default_source(name).is_ok() {
                    self.default_source = if name.starts_with("quantum_") {
                        want_source.clone()
                    } else {
                        None
                    };
                }
            } else {
                self.default_source = None;
            }
        }
    }
}
