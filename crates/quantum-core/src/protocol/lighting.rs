//! Lighting animations: keyframes, groups and the corresponding SET reports.

use serde::{Deserialize, Serialize};

use super::enums::{Effect, LedGroup};
use super::id;
use crate::Error;

/// Steps for the GUI; the device accepts 1–100.
pub const LIGHT_SPEEDS: [u8; 4] = [25, 50, 75, 100];
pub const MAX_KEYFRAMES: usize = 10;
/// Delay between two lighting reports (see PROTOCOL.md).
pub const LIGHT_SEND_INTERVAL_MS: u64 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyFrame {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub effect: Effect,
    #[serde(default)]
    pub start_segment: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightingGroup {
    pub group: LedGroup,
    pub speed: u8,
    pub key_frames: Vec<KeyFrame>,
}

impl LightingGroup {
    pub fn solid(group: LedGroup, r: u8, g: u8, b: u8, effect: Effect, speed: u8) -> Self {
        LightingGroup {
            group,
            speed,
            key_frames: vec![KeyFrame {
                r,
                g,
                b,
                effect,
                start_segment: 0,
            }],
        }
    }
}

/// The SET reports (incl. report ID) for a lighting animation, in sending order.
/// Switching on/off (0x4B) is not included; the caller handles that.
pub fn lighting_reports(groups: &[LightingGroup]) -> Result<Vec<Vec<u8>>, Error> {
    let mut out = Vec::new();
    for g in groups {
        if !(1..=100).contains(&g.speed) {
            return Err(Error::InvalidValue(format!(
                "speed {}; allowed: 1–100",
                g.speed
            )));
        }
        if g.key_frames.is_empty() {
            return Err(Error::InvalidValue("lighting group without keyframes".into()));
        }
        let frames = &g.key_frames[..g.key_frames.len().min(MAX_KEYFRAMES)];
        out.push(vec![
            id::LIGHT_ANIMATION,
            g.group.as_u8(),
            g.speed,
            frames.len() as u8,
        ]);
        for (i, kf) in frames.iter().enumerate() {
            out.push(vec![
                id::LIGHT_KEYFRAME,
                g.group.as_u8(),
                i as u8,
                kf.r,
                kf.g,
                kf.b,
                kf.effect.as_u8(),
                kf.start_segment,
            ]);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lighting_report_layout() {
        // Example from PROTOCOL.md: logo, speed 50, one red "solid" keyframe.
        let g = LightingGroup::solid(LedGroup::Logo, 0xFF, 0, 0, Effect::Solid, 50);
        let r = lighting_reports(&[g]).unwrap();
        assert_eq!(
            r,
            vec![
                vec![0x4C, 0x00, 0x32, 0x01],
                vec![0x4D, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x01, 0x00]
            ]
        );
        // Multiple keyframes: consecutive index, effect code per keyframe.
        let kf = KeyFrame {
            r: 1,
            g: 2,
            b: 3,
            effect: Effect::Wave,
            start_segment: 4,
        };
        let g = LightingGroup {
            group: LedGroup::Ring,
            speed: 75,
            key_frames: vec![kf; 3],
        };
        let r = lighting_reports(&[g]).unwrap();
        assert_eq!(r[0], vec![0x4C, 0x01, 75, 3]);
        assert_eq!(r[3], vec![0x4D, 0x01, 0x02, 1, 2, 3, 0x02, 4]);
    }

    #[test]
    fn lighting_caps_keyframes_and_checks_speed() {
        let kf = KeyFrame {
            r: 1,
            g: 2,
            b: 3,
            effect: Effect::Solid,
            start_segment: 0,
        };
        let g = LightingGroup {
            group: LedGroup::Ring,
            speed: 50,
            key_frames: vec![kf; 14],
        };
        assert_eq!(lighting_reports(&[g]).unwrap().len(), 1 + MAX_KEYFRAMES);
        let bad = LightingGroup {
            group: LedGroup::Ring,
            speed: 0,
            key_frames: vec![kf],
        };
        assert!(lighting_reports(&[bad]).is_err());
    }
}
