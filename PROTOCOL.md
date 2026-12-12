# Control protocol – JBL Quantum 810 Wireless (USB dongle)

This document describes the parts of the headset's USB control interface that this project uses to
interoperate with the device on Linux. It is limited to what the Linux implementation needs.

## Where this information comes from

To be transparent about provenance:

- The report IDs, value encodings and the lighting sequence were **first identified by analysing the vendor's
  Windows software** on a Windows machine owned by the author, for the sole purpose of interoperability
  (cf. Art. 6 of Directive 2009/24/EC). No vendor source code, binaries, configuration files, presets or other
  assets are part of this repository, and the Rust implementation was written from this protocol
  description, not from decompiled code.
- Everything marked **verified** below was afterwards **observed and tested on the author's own device under
  Linux** via `/dev/hidraw`.
- Items marked **implemented, not fully verified** are used by the code but have not been exercised
  completely. Items marked **unknown** are not understood and not used.

The status columns reflect a single device (one dongle + headset, firmware listed under
[Firmware version](#firmware-version)). Other firmware versions or other models may behave differently.

## Device identification

| Property | Value | Status |
|---|---|---|
| USB vendor ID | `0x0ECB` | verified |
| USB product ID (2.4 GHz dongle) | `0x2069` | verified |
| Audio functions | two USB Audio Class functions, *Game* (playback) and *Chat* (playback + microphone), handled by `snd-usb-audio` | verified |
| Control interface | separate HID interface, vendor-defined usage page `0xFF13`, exposed as `/dev/hidrawN` by `usbhid` | verified |

Only the dongle (`0ECB:2069`) is supported. Connecting the headset directly by USB‑C exposes a different
product ID that this project does not use.

### Device discovery (as implemented)

1. Iterate `/sys/class/hidraw/hidraw*/device/`.
2. Parse `HID_ID=0003:00000ECB:00002069` from `uevent`.
3. Read `report_descriptor` and keep only the node that contains the item `06 13 FF` (Usage Page `0xFF13`).
   The dongle exposes several hidraw nodes; only this one carries the control reports.

### Permissions

Access to the hidraw node is granted to the logged-in user by the udev rule in `dist/70-jbl-quantum810.rules`
(`TAG+="uaccess"`). The file name must sort before `73-seat-late.rules`, otherwise the ACL is not applied.

## Framing

All control traffic uses plain HID reports on the control interface. There is no additional header or checksum.

| Direction | Mechanism (Linux) | Layout |
|---|---|---|
| Read a value | `HIDIOCGFEATURE` | buffer `[id, 0 …]`, length = 1 + value size; reply `[id, value …]` |
| Write a value | `HIDIOCSFEATURE` | `[id, value …]` |
| Notification | `read()` on the hidraw node (interrupt IN) | `[id, value]` (one value byte) |

Multi-byte values are packed, little-endian.

## Feature reports

| Function | Read ID | Write ID | Value | Status |
|---|---|---|---|---|
| Noise control | `0x45` | `0x46` | `u8`: 0 = off, 1 = ANC, 2 = talk-through (3 exists in the value range but is not supported by this model) | verified (read + write) |
| Bluetooth state | `0x47` | – | `u8`: 1 = a Bluetooth device (e.g. a phone) is connected to the headset, 0 = none | verified |
| Battery | `0x49` | – | `u8`, percent | verified |
| Lighting on/off | `0x4A` | `0x4B` | `u8`: 0 = off, 1 = on | verified (read + write) |
| Lighting animation header | – | `0x4C` | 3 bytes, see [Lighting](#lighting) | verified |
| Lighting key frame | – | `0x4D` | 7 bytes, see [Lighting](#lighting) | verified |
| Firmware version | `0x51` | – | 12 bytes, see below | verified |
| Bluetooth device name | `0x5B` | – | 63 bytes, see [Bluetooth device name](#bluetooth-device-name) | verified (connected state) |
| Sidetone | `0x5C` | `0x5D` | `u8`: 0 = off, 1 = low, 2 = medium, 3 = high | verified (read + write) |
| Serial number | `0x61` | – | 16 bytes ASCII, NUL-padded | verified |
| Game/chat balance | `0x62` | – | `u8`, 0 … 16, centre 8 (set by the wheel on the headset, read-only) | verified; which end is "game" is **unknown** |
| Microphone state | `0x67` | – | `u8`: **0 = muted**, 1 = active (read-only, follows the mute button) | verified |
| Wireless link dongle ↔ headset | `0x68` | – | `u8`: 1 = connected | verified |
| Auto power-off | `0x75` | `0x75` | `u8` in 5‑minute steps: 0 = off, 6 = 30 min, 12 = 60 min, 24 = 120 min | verified for these four values; other values untested and rejected by the software |

### Firmware version

`0x51` returns four triplets `(build, minor, major)`, one per internal component. The author's device reports
`2.3.0 / 2.3.0 / 2.0.1 / 2.3.0`.

### Bluetooth device name

`0x5B` returns the name of the Bluetooth device connected to the headset:

| Byte | Meaning |
|---|---|
| 0 | name length `n` |
| 1 | unknown, `0` so far |
| 2 … 2+n−1 | name, UTF-8 (ASCII observed), not NUL-terminated |

Example (own device, phone connected): `09 00 50 69 78 65 6C 20 31 30 61` → "Pixel 10a".

The bytes after the name are not reliable: the dongle answers every feature read with the requested length and
fills the rest with whatever its buffer held from the previous report. Read with the length from the report
descriptor (63) and only trust `n` bytes. Whether the name is cleared after a disconnect is **not verified**; the
implementation only reads it while `0x47` = 1 and drops it on the disconnect notification.

### Reports this project never sends

The control interface also carries reports for firmware update, factory reset and reboot. Sending them can
leave the device unusable, so the software refuses to send IDs `0x53`, `0x59`, `0x60` and `0xF0`–`0xF6`,
including through `quantumctl raw`. Firmware updates are out of scope for this project.

### Other IDs

The report descriptor contains further feature report IDs (for example `0x50`, `0x5A`, `0x63`–`0x66`, `0x69`,
`0x71`). With a phone connected via Bluetooth, `0x50`, `0x5A`, `0x63`–`0x66` and `0x69` read as all zero and `0x71`
(63 bytes) as `01 02 00 …`. They are **not used** by this project; their meaning on this model is unknown or unverified.

## Notifications (input reports)

| ID | Meaning | Value | Status |
|---|---|---|---|
| `0x02` | noise control changed (button on headset) | as `0x45` | verified |
| `0x03` | Bluetooth device connected (1) / disconnected (0) | as `0x47`; carries no name, read `0x5B` afterwards | verified |
| `0x06` | microphone mute changed | as `0x67` (0 = muted) | verified |
| `0x07` | lighting on/off changed | as `0x4A` | implemented, not verified |
| `0x08` | battery level changed | percent | verified |
| `0x09` | wireless link changed (headset switched on/off) | 1 = connected | implemented, not fully verified |
| `0x10` | balance wheel moved | 0 … 16 | verified |
| `0x5C` | sidetone changed | as `0x5C` | implemented, not verified |

Unknown input reports are passed on as raw `Unknown { id, data }` events.

## Lighting

The headset has two LED groups: `0` = logo, `1` = ring.

`0x4C` – animation header, 3 bytes: `group, speed, key_frame_count`
`0x4D` – key frame, 7 bytes: `group, key_frame_index, R, G, B, effect, start_segment`

| Effect code | Name used by this project |
|---|---|
| 0 | `breathing` |
| 1 | `solid` |
| 2 | `wave` |
| 3 | `glitch` |
| 4 | `spin_cw` |
| 5 | `spin_ccw` |
| 6 | `rise` |

- `speed` is 1 … 100. The steps 25/50/75/100 are offered in the UI; intermediate values are accepted by the device.
- At most 10 key frames per group are sent.
- The meaning of `start_segment` is **not fully understood**; the project sends `0` unless a preset specifies otherwise.

### Sequence used by the implementation

1. If lighting is off (`0x4A` = 0): write `0x4B = 1`, wait 5 ms.
2. For each group: write `0x4C`, then one `0x4D` per key frame, waiting 5 ms after each report.
3. Write `0x4B = 1` (the light stays on after a colour was set).

Example (own test vector): logo, speed 50, one solid red key frame

```
4B 01
4C 00 32 01
4D 00 00 FF 00 00 01 00
4B 01
```

**Status:** colours and effects on both groups verified on the device. Not every combination of effect, speed and
multiple key frames has been tested.

## Audio processing

The device has **no HID command for equalizer, surround virtualisation or microphone processing**; on Windows these
run on the host. This project implements its own processing with PipeWire `filter-chain` (RBJ biquads, an
optional SOFA/HRTF spatializer and RNNoise). No vendor DSP parameters are used.

## Open questions

- Direction of the game/chat balance wheel (which end of 0 … 16 favours game audio).
- Meaning of `start_segment` in lighting key frames.
- Behaviour of other firmware versions and of other models in the series (untested; see README).
