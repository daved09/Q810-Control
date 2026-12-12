//! Querying and controlling the running PipeWire server (`pw-dump`, `pw-cli`, `pactl`).

use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::Error;

/// ALSA nodes of the dongle, as PipeWire creates them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct JblNodes {
    pub game_sink: Option<String>,
    pub chat_sink: Option<String>,
    pub chat_source: Option<String>,
}

/// Node from `pw-dump` (name, ID, media.class).
#[derive(Debug, Clone, PartialEq)]
pub struct PwNode {
    pub id: u64,
    pub name: String,
    pub media_class: String,
}

pub fn pw_nodes() -> Result<Vec<PwNode>, Error> {
    let out = Command::new("pw-dump")
        .output()
        .map_err(|e| Error::Io(format!("pw-dump: {e}")))?;
    if !out.status.success() {
        return Err(Error::Io(format!(
            "pw-dump: {}",
            String::from_utf8_lossy(&out.stderr)
        )));
    }
    parse_pw_dump(&out.stdout)
}

fn parse_pw_dump(raw: &[u8]) -> Result<Vec<PwNode>, Error> {
    let v: Value = serde_json::from_slice(raw).map_err(|e| Error::Io(format!("pw-dump: {e}")))?;
    let mut out = Vec::new();
    for obj in v.as_array().into_iter().flatten() {
        if obj["type"] != "PipeWire:Interface:Node" {
            continue;
        }
        let props = &obj["info"]["props"];
        let (Some(id), Some(name)) = (obj["id"].as_u64(), props["node.name"].as_str()) else {
            continue;
        };
        out.push(PwNode {
            id,
            name: name.to_string(),
            media_class: props["media.class"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        });
    }
    Ok(out)
}

pub fn jbl_nodes(nodes: &[PwNode]) -> JblNodes {
    let mut j = JblNodes::default();
    for n in nodes
        .iter()
        .filter(|n| n.name.starts_with("alsa_") && n.name.contains("JBL_Quantum810"))
    {
        let chat = n.name.contains("chat");
        match (n.media_class.as_str(), chat) {
            ("Audio/Sink", false) => j.game_sink = Some(n.name.clone()),
            ("Audio/Sink", true) => j.chat_sink = Some(n.name.clone()),
            ("Audio/Source", _) => j.chat_source = Some(n.name.clone()),
            _ => {}
        }
    }
    j
}

/// Sets control values of a filter-chain node live (Props.params).
pub fn set_live_params(node_id: u64, params: &[(String, f64)]) -> Result<(), Error> {
    if params.is_empty() {
        return Ok(());
    }
    let list: Vec<Value> = params
        .iter()
        .flat_map(|(k, v)| [json!(k), json!(v)])
        .collect();
    let pod = json!({ "params": list }).to_string();
    let out = Command::new("pw-cli")
        .args(["set-param", &node_id.to_string(), "Props", &pod])
        .output()
        .map_err(|e| Error::Io(format!("pw-cli: {e}")))?;
    if !out.status.success() {
        return Err(Error::Io(format!(
            "pw-cli set-param: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(())
}

pub fn set_default_sink(name: &str) -> Result<(), Error> {
    run_quiet("pactl", &["set-default-sink", name])
}

pub fn set_default_source(name: &str) -> Result<(), Error> {
    run_quiet("pactl", &["set-default-source", name])
}

fn run_quiet(cmd: &str, args: &[&str]) -> Result<(), Error> {
    let out = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|e| Error::Io(format!("{cmd}: {e}")))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(Error::Io(format!(
            "{cmd}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_jbl_nodes_in_pw_dump() {
        let dump = br#"[
          {"id": 52, "type": "PipeWire:Interface:Node", "info": {"props": {"node.name": "alsa_output.pci.analog-stereo", "media.class": "Audio/Sink"}}},
          {"id": 376, "type": "PipeWire:Interface:Node", "info": {"props": {"node.name": "alsa_output.usb-Harman_International_Inc_JBL_Quantum810_Wireless-00.stereo-game-output", "media.class": "Audio/Sink"}}},
          {"id": 377, "type": "PipeWire:Interface:Node", "info": {"props": {"node.name": "alsa_input.usb-Harman_International_Inc_JBL_Quantum810_Wireless-00.mono-chat-input", "media.class": "Audio/Source"}}},
          {"id": 3, "type": "PipeWire:Interface:Link", "info": {}}
        ]"#;
        let nodes = parse_pw_dump(dump).unwrap();
        let j = jbl_nodes(&nodes);
        assert!(j.game_sink.unwrap().ends_with("stereo-game-output"));
        assert!(j.chat_source.unwrap().ends_with("mono-chat-input"));
        assert_eq!(j.chat_sink, None);
    }
}
