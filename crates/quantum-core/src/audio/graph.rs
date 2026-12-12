//! Generation of the filter-chain configurations (game, surround, mic) and live control values.

use std::path::Path;

use serde_json::{json, Value};

use super::eq::{filter_chain, preamp_db};
use super::{AudioSettings, GAME_SINK, MIC_SOURCE, RNNOISE_PLUGIN, SURROUND_SINK};

/// Node list of a chain `pre → eq0..eq9` with a prefix (e.g. "L" in the surround graph).
fn chain_nodes(prefix: &str, settings: &AudioSettings) -> (Vec<Value>, Vec<Value>, String, String) {
    let mut nodes = vec![json!({
        "type": "builtin", "label": "linear", "name": format!("pre{prefix}"),
        "control": { "Mult": db_to_lin(preamp_db(settings)), "Add": 0.0 }
    })];
    let chain = filter_chain(settings);
    let mut names = vec![format!("pre{prefix}")];
    for (i, b) in chain.iter().enumerate() {
        let name = format!("eq{prefix}{i}");
        nodes.push(json!({
            "type": "builtin", "label": b.kind.label(), "name": name,
            "control": { "Freq": b.freq, "Q": b.q, "Gain": b.gain_db }
        }));
        names.push(name);
    }
    let links = names
        .windows(2)
        .map(|w| json!({ "output": format!("{}:Out", w[0]), "input": format!("{}:In", w[1]) }))
        .collect();
    let first = format!("{}:In", names[0]);
    let last = format!("{}:Out", names.last().unwrap());
    (nodes, links, first, last)
}

fn db_to_lin(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// Control values that can be set live via `pw-cli set-param`.
pub fn live_params(settings: &AudioSettings, prefixes: &[&str]) -> Vec<(String, f64)> {
    let chain = filter_chain(settings);
    let pre = db_to_lin(preamp_db(settings));
    let mut out = Vec::new();
    for p in prefixes {
        out.push((format!("pre{p}:Mult"), pre));
        for (i, b) in chain.iter().enumerate() {
            out.push((format!("eq{p}{i}:Gain"), b.gain_db));
        }
    }
    out
}

fn context(filter_chain_args: Value) -> Value {
    json!({
        "context.properties": { "log.level": 0 },
        "context.spa-libs": {
            "audio.convert.*": "audioconvert/libspa-audioconvert",
            "support.*": "support/libspa-support"
        },
        "context.modules": [
            { "name": "libpipewire-module-rt", "args": {}, "flags": ["ifexists", "nofail"] },
            { "name": "libpipewire-module-protocol-native" },
            { "name": "libpipewire-module-client-node" },
            { "name": "libpipewire-module-adapter" },
            { "name": "libpipewire-module-filter-chain", "args": filter_chain_args }
        ]
    })
}

/// Stereo sink with EQ. filter-chain duplicates the mono graph per channel.
pub fn game_config(settings: &AudioSettings, target: &str) -> Value {
    let (nodes, links, _, _) = chain_nodes("", settings);
    context(json!({
        "node.description": "Q810 Control: Game (EQ)",
        "media.name": "Q810 Control: Game (EQ)",
        "filter.graph": { "nodes": nodes, "links": links },
        "audio.channels": 2,
        "audio.position": ["FL", "FR"],
        "capture.props": {
            "node.name": GAME_SINK,
            "media.class": "Audio/Sink",
            "device.icon-name": "audio-headset"
        },
        "playback.props": {
            "node.name": format!("{GAME_SINK}.output"),
            "node.passive": true,
            "target.object": target,
            "stream.dont-remix": true
        }
    }))
}

/// Channel → (azimuth in degrees, mixer gain). Layout as in the PipeWire spatializer example.
const SURROUND_LAYOUT: [(&str, f64, f64); 8] = [
    ("FL", 30.0, 1.0),
    ("FR", 330.0, 1.0),
    ("FC", 0.0, 1.0),
    ("LFE", 0.0, 0.5),
    ("RL", 150.0, 1.0),
    ("RR", 210.0, 1.0),
    ("SL", 90.0, 1.0),
    ("SR", 270.0, 1.0),
];

/// 8-channel sink → HRTF per channel → L/R mixer → EQ chain per ear.
pub fn surround_config(settings: &AudioSettings, target: &str, hrtf: &Path) -> Value {
    let mut nodes = Vec::new();
    let mut links = Vec::new();
    let mut inputs = Vec::new();
    for (ch, az, _) in SURROUND_LAYOUT {
        nodes.push(json!({
            "type": "sofa", "label": "spatializer", "name": format!("sp{ch}"),
            "config": { "filename": hrtf.to_string_lossy() },
            "control": { "Azimuth": az, "Elevation": 0.0, "Radius": 3.0 }
        }));
        inputs.push(json!(format!("sp{ch}:In")));
    }
    let mut outputs = Vec::new();
    for (side, port) in [("L", "Out L"), ("R", "Out R")] {
        let mut gains = serde_json::Map::new();
        for (i, (ch, _, gain)) in SURROUND_LAYOUT.iter().enumerate() {
            gains.insert(format!("Gain {}", i + 1), json!(gain));
            links.push(json!({ "output": format!("sp{ch}:{port}"), "input": format!("mix{side}:In {}", i + 1) }));
        }
        nodes.push(json!({ "type": "builtin", "label": "mixer", "name": format!("mix{side}"), "control": gains }));
        let (n, l, first, last) = chain_nodes(side, settings);
        links.push(json!({ "output": format!("mix{side}:Out"), "input": first }));
        nodes.extend(n);
        links.extend(l);
        outputs.push(json!(last));
    }
    let positions: Vec<&str> = SURROUND_LAYOUT.iter().map(|(c, _, _)| *c).collect();
    context(json!({
        "node.description": "Q810 Control: 7.1 Surround",
        "media.name": "Q810 Control: 7.1 Surround",
        "filter.graph": { "nodes": nodes, "links": links, "inputs": inputs, "outputs": outputs },
        "capture.props": {
            "node.name": SURROUND_SINK,
            "media.class": "Audio/Sink",
            "audio.channels": 8,
            "audio.position": positions,
            "device.icon-name": "audio-headset"
        },
        "playback.props": {
            "node.name": format!("{SURROUND_SINK}.output"),
            "node.passive": true,
            "audio.channels": 2,
            "audio.position": ["FL", "FR"],
            "target.object": target,
            "stream.dont-remix": true
        }
    }))
}

/// Chat microphone → RNNoise → virtual source.
pub fn mic_config(settings: &AudioSettings, source: &str) -> Value {
    context(json!({
        "node.description": "Q810 Control: Microphone (noise suppression)",
        "media.name": "Q810 Control: Microphone (noise suppression)",
        "filter.graph": { "nodes": [{
            "type": "ladspa", "name": "rnnoise", "plugin": RNNOISE_PLUGIN,
            "label": "noise_suppressor_mono",
            "control": { "VAD Threshold (%)": settings.mic_vad_threshold }
        }]},
        "audio.channels": 1,
        "audio.position": ["MONO"],
        "capture.props": {
            "node.name": format!("{MIC_SOURCE}.capture"),
            "node.passive": true,
            "target.object": source,
            "stream.dont-remix": true
        },
        "playback.props": {
            "node.name": MIC_SOURCE,
            "media.class": "Audio/Source",
            "device.icon-name": "audio-input-microphone"
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configs_are_valid_and_linked() {
        let s = AudioSettings::default();
        let g = game_config(&s, "alsa_output.x");
        let fc = &g["context.modules"][4]["args"];
        assert_eq!(
            fc["filter.graph"]["nodes"].as_array().unwrap().len(),
            1 + 10
        );
        assert_eq!(fc["playback.props"]["target.object"], "alsa_output.x");

        let sr = surround_config(&s, "alsa_output.x", Path::new("/tmp/h.sofa"));
        let args = &sr["context.modules"][4]["args"];
        // every link refers to existing nodes
        let names: Vec<&str> = args["filter.graph"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["name"].as_str().unwrap())
            .collect();
        for l in args["filter.graph"]["links"].as_array().unwrap() {
            for k in ["output", "input"] {
                let node = l[k].as_str().unwrap().split(':').next().unwrap();
                assert!(names.contains(&node), "{node}");
            }
        }
        assert_eq!(
            args["filter.graph"]["outputs"],
            json!(["eqL9:Out", "eqR9:Out"])
        );

        let m = mic_config(&s, "alsa_input.x");
        assert_eq!(
            m["context.modules"][4]["args"]["playback.props"]["node.name"],
            MIC_SOURCE
        );
    }

    #[test]
    fn live_params_cover_both_ears() {
        let s = AudioSettings::default();
        let p = live_params(&s, &["L", "R"]);
        assert!(p.iter().any(|(k, _)| k == "eqR9:Gain"));
        assert!(p.iter().any(|(k, _)| k == "preL:Mult"));
        assert_eq!(p.len(), 2 * (1 + 10));
    }
}
