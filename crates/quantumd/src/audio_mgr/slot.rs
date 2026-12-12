use quantum_core::audio::{GAME_SINK, MIC_SOURCE, SURROUND_SINK};

use super::process::Proc;

pub(super) const MAX_FAILURES: u32 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Slot {
    Game,
    Surround,
    Mic,
}

impl Slot {
    pub(super) fn name(self) -> &'static str {
        match self {
            Slot::Game => "game",
            Slot::Surround => "surround",
            Slot::Mic => "mic",
        }
    }
    pub(super) fn node(self) -> &'static str {
        match self {
            Slot::Game => GAME_SINK,
            Slot::Surround => SURROUND_SINK,
            Slot::Mic => MIC_SOURCE,
        }
    }
}

#[derive(Default)]
pub(super) struct SlotState {
    pub(super) proc: Option<Proc>,
    /// Configuration the process was last started with / should be started with.
    pub(super) key: Option<String>,
    pub(super) failures: u32,
    pub(super) error: Option<String>,
}

pub(super) fn idx(s: Slot) -> usize {
    s as usize
}
