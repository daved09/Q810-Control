//! EQ and lighting presets.
//!
//! A few own example presets are bundled (`data/*.json`, values chosen freely).
//! Custom presets in the same format can be placed in `~/.config/quantum810/eq_presets.json` or
//! `lighting_presets.json`; a custom preset with the same name replaces a bundled one.
//! Custom EQ presets can also be saved and deleted with [`save_eq_preset`] / [`delete_eq_preset`].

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
    /// Comes from the user file (can be deleted); set on loading, never written to the file.
    #[serde(default)]
    pub custom: bool,
}

/// Maximum length of a preset name (characters).
pub const PRESET_NAME_MAX: usize = 40;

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
    merge(builtin_eq_presets(), mark_custom(user))
}

fn mark_custom(mut user: Vec<EqPreset>) -> Vec<EqPreset> {
    for p in &mut user {
        p.custom = true;
    }
    user
}

/// Writes the user EQ file atomically (temporary file + rename).
fn write_user_eq(presets: &[EqPreset]) -> Result<(), Error> {
    #[derive(Serialize)]
    struct Entry<'a> {
        name: &'a str,
        gains: [f32; 10],
    }
    let path = user_file(USER_EQ_FILE).ok_or(Error::Io("no config directory ($HOME)".into()))?;
    let entries: Vec<Entry> = presets
        .iter()
        .map(|p| Entry {
            name: &p.name,
            gains: p.gains,
        })
        .collect();
    let json = serde_json::to_string_pretty(&entries).map_err(|e| Error::Io(e.to_string()))?;
    write_atomic(&path, &(json + "\n"))
}

/// Writes a file atomically (sibling temporary file + rename); creates the parent directory.
pub fn write_atomic(path: &std::path::Path, contents: &str) -> Result<(), Error> {
    let io = |e: std::io::Error| Error::Io(format!("{}: {e}", path.display()));
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    std::fs::write(&tmp, contents).map_err(io)?;
    std::fs::rename(&tmp, path).map_err(io)
}

/// Checks and normalizes a preset name.
pub fn clean_preset_name(name: &str) -> Result<String, Error> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::InvalidValue("preset name is empty".into()));
    }
    if name.chars().count() > PRESET_NAME_MAX {
        return Err(Error::InvalidValue(format!(
            "preset name is longer than {PRESET_NAME_MAX} characters"
        )));
    }
    if name.chars().any(char::is_control) {
        return Err(Error::InvalidValue(
            "preset name contains control characters".into(),
        ));
    }
    Ok(name.to_string())
}

/// Saves the gains as a custom EQ preset; an existing custom preset with the same name
/// (case-insensitive) is overwritten. Returns the saved name.
/// A faulty user file is not overwritten (error instead), so no presets get lost.
pub fn save_eq_preset(name: &str, gains: [f32; 10]) -> Result<String, Error> {
    let name = clean_preset_name(name)?;
    let (lo, hi) = EQ_GAIN_RANGE;
    if !gains.iter().all(|g| g.is_finite() && (lo..=hi).contains(g)) {
        return Err(Error::InvalidValue(format!(
            "EQ values must be between {lo} and {hi} dB"
        )));
    }
    let mut user: Vec<EqPreset> = load_user(USER_EQ_FILE)?;
    let preset = EqPreset {
        name: name.clone(),
        gains,
        custom: true,
    };
    match user.iter_mut().find(|p| p.name.eq_ignore_ascii_case(&name)) {
        Some(p) => *p = preset,
        None => user.push(preset),
    }
    write_user_eq(&user)?;
    Ok(name)
}

/// Deletes a custom EQ preset. Bundled presets cannot be deleted.
pub fn delete_eq_preset(name: &str) -> Result<(), Error> {
    let mut user: Vec<EqPreset> = load_user(USER_EQ_FILE)?;
    let before = user.len();
    user.retain(|p| !p.name.eq_ignore_ascii_case(name.trim()));
    if user.len() == before {
        return Err(Error::InvalidValue(format!(
            "'{name}' is not a custom EQ preset"
        )));
    }
    write_user_eq(&user)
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
    fn eq_preset_custom_flag() {
        let p: Vec<EqPreset> =
            parse(r#"[{"name":"x","gains":[0,0,0,0,0,0,0,0,0,0]}]"#, "test").unwrap();
        assert!(!p[0].custom);
        assert!(builtin_eq_presets().iter().all(|p| !p.custom));
        assert!(mark_custom(p).iter().all(|p| p.custom));
    }

    #[test]
    fn preset_names_are_checked() {
        assert_eq!(clean_preset_name("  Mein Profil ").unwrap(), "Mein Profil");
        assert!(clean_preset_name("   ").is_err());
        assert!(clean_preset_name("a\nb").is_err());
        assert!(clean_preset_name(&"x".repeat(PRESET_NAME_MAX + 1)).is_err());
        assert!(clean_preset_name(&"ä".repeat(PRESET_NAME_MAX)).is_ok());
    }

    /// The only test that touches the config directory (via `XDG_CONFIG_HOME`).
    #[test]
    fn save_overwrite_and_delete_eq_preset() {
        let dir = std::env::temp_dir().join(format!("quantum810-test-{}", std::process::id()));
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        let mut g = [0.0; 10];
        g[0] = 3.5;
        assert_eq!(save_eq_preset(" Mine ", g).unwrap(), "Mine");
        g[0] = -2.0;
        save_eq_preset("MINE", g).unwrap();
        let all = eq_presets();
        let mine: Vec<_> = all.iter().filter(|p| p.custom).collect();
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].name, "MINE");
        assert_eq!(mine[0].gains[0], -2.0);
        let file = std::fs::read_to_string(dir.join("quantum810").join(USER_EQ_FILE)).unwrap();
        assert!(!file.contains("custom"), "{file}");

        assert!(save_eq_preset("x", [13.0; 10]).is_err());
        assert!(delete_eq_preset("Flat").is_err());
        delete_eq_preset("mine").unwrap();
        assert!(eq_presets().iter().all(|p| !p.custom));

        // A broken user file is never overwritten.
        std::fs::write(dir.join("quantum810").join(USER_EQ_FILE), "[oops").unwrap();
        assert!(save_eq_preset("y", [0.0; 10]).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_json_is_an_error() {
        assert!(parse::<EqPreset>(r#"[{"name":"x","gains":[1,2]}]"#, "test").is_err());
    }
}
