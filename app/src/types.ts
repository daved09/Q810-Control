// Mirror of the Rust types in quantum-core (ipc.rs, protocol.rs, audio.rs).

export type Anc = "off" | "anc" | "talkthrough" | "ambient_aware";
export type Sidetone = "off" | "low" | "medium" | "high";
export type LedGroup = "logo" | "ring";
export type Effect = "breathing" | "solid" | "wave" | "glitch" | "spin_cw" | "spin_ccw" | "rise";

export interface Status {
  wireless_connected: boolean | null;
  battery_percent: number | null;
  anc: Anc | null;
  sidetone: Sidetone | null;
  auto_off_minutes: number | null;
  light_on: boolean | null;
  mic_state_raw: number | null;
  game_chat_balance_raw: number | null;
  bluetooth_connected: boolean | null;
  bluetooth_device: string | null;
  firmware: string[] | null;
  errors?: string[];
}

export interface AudioSettings {
  enabled: boolean;
  eq_gains: number[];
  eq_preset: string | null;
  surround: boolean;
  hrtf_file: string | null;
  mic_noise_suppression: boolean;
  mic_vad_threshold: number;
  make_default: boolean;
}

export interface AudioStatus {
  game_running: boolean;
  surround_running: boolean;
  mic_running: boolean;
  rnnoise_available: boolean;
  hrtf_files: string[];
  nodes: { game_sink: string | null; chat_sink: string | null; chat_source: string | null };
  preamp_db: number;
  errors?: string[];
}

export interface EqPreset {
  name: string;
  gains: number[];
  /** Saved by the user (can be deleted). */
  custom: boolean;
}

export interface State {
  device_connected: boolean;
  device_path: string | null;
  device_error: string | null;
  status: Status;
  audio: AudioSettings;
  audio_status: AudioStatus;
  eq_presets: EqPreset[];
  light_presets: string[];
}

export interface KeyFrame {
  r: number;
  g: number;
  b: number;
  effect: Effect;
  start_segment: number;
}

export interface LightingGroup {
  group: LedGroup;
  speed: number;
  key_frames: KeyFrame[];
}

export type Command =
  | { cmd: "get_state" }
  | { cmd: "refresh" }
  | { cmd: "set_anc"; mode: Anc }
  | { cmd: "set_sidetone"; level: Sidetone }
  | { cmd: "set_auto_off"; minutes: number }
  | { cmd: "set_light"; on: boolean }
  | { cmd: "set_lighting"; groups: LightingGroup[] }
  | { cmd: "apply_light_preset"; name: string }
  | { cmd: "set_audio"; settings: AudioSettings }
  | { cmd: "apply_eq_preset"; name: string }
  | { cmd: "save_eq_preset"; name: string }
  | { cmd: "delete_eq_preset"; name: string };

export const PRESET_NAME_MAX = 40;

export const EQ_FREQS = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
