//! Environment: installed plugins, HRTF files, data directory.

use std::path::{Path, PathBuf};

use super::RNNOISE_PLUGIN;

/// Is the RNNoise LADSPA plugin installed (package noise-suppression-for-voice)?
pub fn rnnoise_available() -> bool {
    let dirs = std::env::var("LADSPA_PATH")
        .unwrap_or_else(|_| "/usr/lib/ladspa:/usr/local/lib/ladspa:/usr/lib64/ladspa".into());
    dirs.split(':')
        .any(|d| Path::new(d).join(format!("{RNNOISE_PLUGIN}.so")).exists())
}

/// Common locations for SOFA files; the first one found is suggested.
pub fn find_hrtf_files() -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from("/usr/share/sofa"),
        PathBuf::from("/usr/share/libmysofa"),
    ];
    if let Some(d) = data_dir() {
        dirs.insert(0, d.join("hrtf"));
    }
    let mut out = Vec::new();
    for d in dirs {
        if let Ok(rd) = std::fs::read_dir(&d) {
            let mut files: Vec<_> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("sofa"))
                })
                .collect();
            files.sort();
            out.extend(files);
        }
    }
    out
}

pub fn data_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .map(|d| d.join("quantum810"))
}
