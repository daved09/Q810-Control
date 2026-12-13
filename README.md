# Q810 Control

An independent Linux application for controlling the **JBL Quantum 810 Wireless** headset through its USB dongle:
noise control, sidetone, auto power-off, battery and microphone status, RGB lighting, plus a PipeWire-based
equalizer, virtual 7.1 surround and microphone noise suppression.

> **Disclaimer**
>
> This is an independent, community-developed Linux application for controlling compatible JBL Quantum headsets.
> It is not affiliated with, endorsed by, or supported by JBL, Harman International, or their parent companies.
> JBL and Quantum are trademarks of their respective owners.

The project contains no software, firmware, presets, configuration files, logos or other assets from the
manufacturer. How the control protocol was determined is documented openly in [PROTOCOL.md](PROTOCOL.md).

## Supported hardware

| Device | Status |
|---|---|
| JBL Quantum 810 Wireless, 2.4 GHz USB dongle `0ECB:2069` | **Tested** on the author's own device (one unit, firmware 2.3.0 / 2.3.0 / 2.0.1 / 2.3.0) |
| Quantum 810 connected directly via USB‑C | Not supported |
| Any other JBL Quantum model | **Not tested, no compatibility promised.** The software only binds to `0ECB:2069`. |

Other models are not supported just because they look similar. If you own one and want to help, see
[Development](#development).

## Features

| Area | What works |
|---|---|
| Headset | Noise control (off / ANC / talk-through), sidetone (4 levels), auto power-off (off / 30 / 60 / 120 min), battery, firmware version, microphone mute state, game/chat balance wheel, dongle ↔ headset link state, Bluetooth device connected to the headset (state and name) |
| Events | Live notifications for battery, mute button, balance wheel, ANC button and Bluetooth connect/disconnect (verified); headset on/off, lighting and sidetone changes (implemented, not fully verified) |
| Lighting | On/off, colour + effect (solid, breathing, wave, glitch, spin, rise) per LED group (logo, ring), multi-key-frame presets |
| Presets | A few example presets shipped with the project (own values, see [Presets](#presets)); user-defined EQ and lighting presets via JSON files |
| Equalizer | 10 bands (31 Hz – 16 kHz, ±12 dB), automatic negative pre-gain against clipping, changes apply live without audio dropouts |
| Virtual 7.1 | 8-channel virtual sink, rendered binaurally to stereo with a user-supplied SOFA HRTF file |
| Microphone | Noise suppression with RNNoise as an additional virtual source |
| Interfaces | CLI (`quantumctl`), user service (`quantumd`), desktop app (Tauri + Vue), KDE Plasma 6 widget |

The headset itself does not process audio for EQ/surround. These features run on the PC as PipeWire
`filter-chain` processes started by `quantumd`, which create the virtual devices
`Q810 Control: Game (EQ)`, `Q810 Control: 7.1 Surround` and `Q810 Control: Microphone (noise suppression)`.

Firmware update, factory reset and reboot are deliberately **not** implemented and are blocked even for raw
commands.

## Requirements

- Linux with `snd-usb-audio` and `usbhid` (any current kernel; the dongle needs a quirk that has been upstream
  since kernel 6.2)
- PipeWire ≥ 1.0 with `pw-cli`, `pw-dump`, `pactl`
- Optional, for virtual 7.1: the PipeWire SOFA filter plugin (`libspa-filter-graph-plugin-sofa`; included in the
  `pipewire` package on Arch) and a SOFA file. `libmysofa` ships `MIT_KEMAR_normal_pinna.sofa`; own files go to
  `~/.local/share/quantum810/hrtf/`.
- Optional, for microphone noise suppression: [`noise-suppression-for-voice`](https://github.com/werman/noise-suppression-for-voice)
  (RNNoise LADSPA plugin)
- To build: Rust (edition 2021, recent stable), for the desktop app additionally Node.js, pnpm and `webkit2gtk-4.1`
- For the widget: KDE Plasma 6 and `kpackagetool6`

## Build

```bash
make                    # build CLI, service and desktop app (release)
make GUI=0              # CLI and service only
cargo build --release -p quantumctl -p quantumd   # same without make
```

## Installation

```bash
make install            # build, install to ~/.local/bin, set up and start the systemd user service
make install GUI=0      # without the desktop app
make install PREFIX=…   # different prefix (default: ~/.local)
make uninstall          # remove the user installation
make help               # all targets
```

Once, as root, so that the logged-in user may access the headset's control interface:

```bash
sudo make udev
```

This installs `dist/70-jbl-quantum810.rules`. The name must sort before `73-seat-late.rules`; an older
`99-jbl-quantum810.rules` does not work and is removed by this target.

## Command line

`quantumctl` talks to the headset directly; `eq` and `audio` go through the `quantumd` service.

```bash
quantumctl list                       # detected dongles
quantumctl status                     # read everything (--json for scripts)
quantumctl anc off|anc|talkthrough
quantumctl sidetone off|low|medium|high
quantumctl autooff off|30|60|120
quantumctl light on|off
quantumctl light color FF6600 --group ring --effect breathing --speed 50
quantumctl light presets
quantumctl light preset Ocean
quantumctl monitor                    # live events
quantumctl raw 0x51 --length 12       # read a feature report

# via the service
quantumctl eq presets
quantumctl eq preset Warm
quantumctl eq set -2 0 0 0 0 0 2 3 1 0
quantumctl eq save "My Sound"          # current values as a custom preset
quantumctl eq delete "My Sound"
quantumctl eq show
quantumctl audio status
quantumctl audio surround on [--hrtf file.sofa]
quantumctl audio mic on [--threshold 60]
quantumctl audio config game|surround|mic        # print the generated PipeWire config
quantumctl ipc '{"cmd":"set_light","on":true}'   # raw service request, prints the state as JSON
quantumctl ipc --wait 30                         # wait for the next state change (max. 30 s)
```

`--dry-run` only prints what would be sent. The user interface texts are currently in German.

## Desktop app

`quantum-gui` (installed by `make install`, menu entry *Q810 Control*) shows headset status, equalizer with
frequency-response curve, surround/microphone settings and lighting. It talks to `quantumd` and starts it if
necessary.

## Plasma widget

```bash
make install-applet     # installs quantumctl/quantumd and the widget
make uninstall-applet
```

Add it via right-click on the panel → *Add Widgets…* → *Q810 Control*, or enable it in the system tray settings.
The icon and tooltip show battery and microphone state; the popup switches noise control, sidetone and lighting
(on/off, presets). Middle-click cycles noise control. Notifications are shown when the headset or dongle
connects/disconnects, when a Bluetooth device (e.g. a phone) connects to or disconnects from the headset, and on
low battery (each configurable). The gear button opens the desktop app.

The widget needs the running `quantumd` service and talks to it through `quantumctl ipc` (QML cannot open Unix
sockets). If the service is not running, the popup offers to start it.

## Presets

The shipped presets in [`data/`](data) are simple examples with values chosen for this project
(EQ: *Flat, Low End, Warm, Bright, Voice, Late Night*; lighting: *White, Ocean, Ember, Rainbow*). They are **not**
the manufacturer's presets.

EQ presets can be saved and deleted in the GUI (*Equalizer → Save as …*) or with `quantumctl eq save/delete`.
Own presets are read from `~/.config/quantum810/eq_presets.json` and `~/.config/quantum810/lighting_presets.json`
in the same format as the files in `data/`. A user preset with the same name replaces a shipped one. Invalid files
are ignored and reported in the `quantumd` log; after editing, use *refresh* (↻) in the app or restart the service.

```json
[
  { "name": "My EQ", "gains": [2, 1, 0, 0, 0, 0, 1, 2, 2, 1] }
]
```

```json
[
  {
    "name": "My light",
    "groups": [
      { "group": "logo", "speed": 50, "key_frames": [{ "r": 255, "g": 0, "b": 80, "effect": "solid" }] },
      { "group": "ring", "speed": 75, "key_frames": [
        { "r": 255, "g": 0, "b": 0, "effect": "spin_cw" },
        { "r": 0, "g": 0, "b": 255, "effect": "spin_cw" }
      ] }
    ]
  }
]
```

Gains are in dB for 31, 62, 125, 250, 500, 1k, 2k, 4k, 8k, 16k Hz (range −12 … +12). Lighting groups are `logo`
and `ring`, speed 1–100, at most 10 key frames per group, effects as listed in [PROTOCOL.md](PROTOCOL.md#lighting).

## Known limitations

- Tested with a single headset/dongle and one firmware version only.
- Unknown: the lighting `start_segment` field (see [PROTOCOL.md](PROTOCOL.md#open-questions)).
- There is no device-specific factory sound correction; the equalizer starts flat.
- Virtual surround quality depends entirely on the chosen HRTF file.
- Game/chat mixing: the default PipeWire profile exposes only the game output and the chat microphone. The profile
  with game output + chat output + chat input enables both outputs.
- Tray icon only as a Plasma widget; nothing for other desktops yet.
- The user interface and CLI messages are in German.

## Development

```bash
cargo fmt --check
cargo test --workspace          # protocol, presets, filter graphs, IPC – no hardware required
cargo run -p quantumd           # service in the foreground
cd app && pnpm install && pnpm tauri dev   # desktop app with hot reload
cd app && pnpm dev              # browser only, with demo data
```

| Path | Purpose |
|---|---|
| `crates/quantum-core` | library: protocol, hidraw access, presets, PipeWire filter graphs, IPC types |
| `crates/quantumctl` | command line |
| `crates/quantumd` | background service: hotplug, events, PipeWire filters, socket API |
| `app/` | desktop app (Tauri 2 + Vue 3) |
| `plasmoid/` | Plasma 6 widget |
| `data/` | example presets |
| `dist/` | udev rule, systemd user unit, desktop entry |

Socket API: `$XDG_RUNTIME_DIR/quantum810.sock`, one JSON message per line, e.g.
`{"id":1,"cmd":"set_anc","mode":"anc"}` → `{"type":"reply","id":1,"state":{…}}`. All commands are defined in
`crates/quantum-core/src/ipc.rs`. Settings: `~/.config/quantum810/settings.json`.

Contributions of protocol observations should come from your own device (e.g. `quantumctl monitor`,
`quantumctl raw`, `usbhid-dump`). Please do not submit material taken from the manufacturer's software.

## License

The code and documentation in this repository are licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option. Third-party dependencies (Rust crates, npm packages) keep their own licenses. Trademarks
mentioned in this repository belong to their respective owners and are used only to describe compatibility.
