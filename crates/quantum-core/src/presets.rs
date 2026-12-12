//! EQ and lighting presets.
//!
//! A few own example presets are bundled (`data/*.json`, values chosen freely).
//! Custom presets in the same format can be placed in `~/.config/quantum810/eq_presets.json` or
//! `lighting_presets.json`; a custom preset with the same name replaces a bundled one.

use std::path::PathBuf;

use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::protocol::LightingGroup;
use crate::Error;

const EQ_JSON: &str = include_str!("../../../data/eq_presets.json");
const LIGHT_JSON: &str = include_str!("../../../data/lighting_presets.json");

pub const USER_EQ_FILE: &str = "eq_presets.json";
pub const USER_LIGHT_FILE: &str = "lighting_presets.json";

/// Band centers of the 10-band EQ (octave bands per ISO 266), peaking filters with Q = 1.
pub const EQ_FREQS: [u32; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
pub const EQ_Q: f32 = 1.0;
pub const EQ_GAIN_RANGE: (f32, f32) = (-12.0, 12.0);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqPreset {
    pub name: String,
    pub gains: [f32; 10],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LightPreset {
    pub name: String,
    pub groups: Vec<LightingGroup>,
}

trait Named {
    fn name(&self) -> &str;
}
impl Named for EqPreset {
    fn name(&self) -> &str {
        &self.name
    }
}
impl Named for LightPreset {
    fn name(&self) -> &str {
        &self.name
    }
}

fn parse<T: DeserializeOwned>(json: &str, what: &str) -> Result<Vec<T>, Error> {
    serde_json::from_str(json.trim_start_matches('\u{feff}'))
        .map_err(|e| Error::InvalidValue(format!("{what}: {e}")))
}

/// Bundled presets plus custom ones; custom ones replace those with the same name (case-insensitive).
fn merge<T: Named>(mut base: Vec<T>, user: Vec<T>) -> Vec<T> {
    for u in user {
        match base
            .iter_mut()
            .find(|b| b.name().eq_ignore_ascii_case(u.name()))
        {
            Some(b) => *b = u,
            None => base.push(u),
        }
    }
    base
}

fn user_file(name: &str) -> Option<PathBuf> {
    crate::config_dir().map(|d| d.join(name))
}

/// Reads a user preset file. A missing file is not an error.
fn load_user<T: DeserializeOwned>(file: &str) -> Result<Vec<T>, Error> {
    let Some(path) = user_file(file) else {
        return Ok(Vec::new());
    };
    match std::fs::read_to_string(&path) {
        Ok(s) => parse(&s, &path.display().to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(Error::Io(format!("{}: {e}", path.display()))),
    }
}

/// Problems with the user preset files (for display at startup); faulty files are ignored.
pub fn user_preset_errors() -> Vec<String> {
    let mut out = Vec::new();
    if let Err(e) = load_user::<EqPreset>(USER_EQ_FILE) {
        out.push(e.to_string());
    }
    if let Err(e) = load_user::<LightPreset>(USER_LIGHT_FILE) {
        out.push(e.to_string());
    }
    if let Ok(l) = load_user::<LightPreset>(USER_LIGHT_FILE) {
        for p in l {
            if let Err(e) = crate::protocol::lighting_reports(&p.groups) {
                out.push(format!("lighting preset '{}': {e}", p.name));
            }
        }
    }
    out
}

pub fn builtin_eq_presets() -> Vec<EqPreset> {
    parse(EQ_JSON, "data/eq_presets.json").expect("embedded EQ presets are valid")
}

pub fn builtin_light_presets() -> Vec<LightPreset> {
    parse(LIGHT_JSON, "data/lighting_presets.json").expect("embedded lighting presets are valid")
}

pub fn eq_presets() -> Vec<EqPreset> {
    let user: Vec<EqPreset> = load_user(USER_EQ_FILE).unwrap_or_default();
    let (lo, hi) = EQ_GAIN_RANGE;
    let user = user
        .into_iter()
        .filter(|p| {
            p.gains
                .iter()
                .all(|g| g.is_finite() && (lo..=hi).contains(g))
        })
        .collect();
    merge(builtin_eq_presets(), user)
}

pub fn eq_preset(name: &str) -> Option<EqPreset> {
    eq_presets()
        .into_iter()
        .find(|p| p.name.eq_ignore_ascii_case(name))
}

pub fn light_presets() -> Vec<LightPreset> {
    let user: Vec<LightPreset> = load_user(USER_LIGHT_FILE).unwrap_or_default();
    let user = user
        .into_iter()
        .filter(|p| crate::protocol::lighting_reports(&p.groups).is_ok())
        .collect();
    merge(builtin_light_presets(), user)
}

pub fn light_preset(name: &str) -> Option<LightPreset> {
    light_presets()
        .into_iter()
        .find(|p| p.name.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{Effect, LedGroup};

    #[test]
    fn builtin_eq_presets_are_valid() {
        let p = builtin_eq_presets();
        assert!(!p.is_empty());
        let flat = p
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case("flat"))
            .expect("Flat exists");
        assert!(flat.gains.iter().all(|&g| g == 0.0));
        let (lo, hi) = EQ_GAIN_RANGE;
        assert!(p
            .iter()
            .all(|p| p.gains.iter().all(|g| (lo..=hi).contains(g))));
    }

    #[test]
    fn builtin_light_presets_are_valid() {
        let p = builtin_light_presets();
        assert!(!p.is_empty());
        assert!(p.iter().all(|pr| !pr.groups.is_empty()));
        assert!(p
            .iter()
            .all(|pr| crate::protocol::lighting_reports(&pr.groups).is_ok()));
    }

    #[test]
    fn names_are_unique() {
        for names in [
            builtin_eq_presets()
                .into_iter()
                .map(|p| p.name.to_lowercase())
                .collect::<Vec<_>>(),
            builtin_light_presets()
                .into_iter()
                .map(|p| p.name.to_lowercase())
                .collect(),
        ] {
            let mut sorted = names.clone();
            sorted.sort();
            sorted.dedup();
            assert_eq!(sorted.len(), names.len(), "{names:?}");
        }
    }

    #[test]
    fn user_presets_override_and_extend() {
        let user: Vec<LightPreset> = parse(
            r#"[{"name":"white","groups":[{"group":"ring","speed":30,"key_frames":[{"r":1,"g":2,"b":3,"effect":"glitch"}]}]},
                {"name":"Mine","groups":[{"group":"logo","speed":100,"key_frames":[{"r":9,"g":9,"b":9,"effect":"rise","start_segment":2}]}]}]"#,
            "test",
        )
        .unwrap();
        let base = builtin_light_presets();
        let n = base.len();
        let merged = merge(base, user);
        assert_eq!(merged.len(), n + 1);
        let w = merged.iter().find(|p| p.name == "white").unwrap();
        assert_eq!(w.groups[0].group, LedGroup::Ring);
        assert_eq!(w.groups[0].key_frames[0].effect, Effect::Glitch);
        assert_eq!(
            merged.last().unwrap().groups[0].key_frames[0].start_segment,
            2
        );
    }

    #[test]
    fn invalid_json_is_an_error() {
        assert!(parse::<EqPreset>(r#"[{"name":"x","gains":[1,2]}]"#, "test").is_err());
    }
}
