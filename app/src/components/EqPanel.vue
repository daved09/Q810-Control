<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { call, debounce } from "../store";
import { EQ_FREQS, type AudioSettings, type State } from "../types";

const props = defineProps<{ state: State }>();
const clone = <T,>(v: T): T => JSON.parse(JSON.stringify(v));

// Local copy, so the sliders aren't reset by the daemon while dragging.
const local = ref<AudioSettings>(clone(props.state.audio));
let dragging = false;
watch(
  () => props.state.audio,
  (a) => {
    if (!dragging) local.value = clone(a);
  },
  { deep: true },
);

const send = debounce(() => {
  call({ cmd: "set_audio", settings: local.value }).finally(() => (dragging = false));
}, 150);

function setGain(i: number, v: number) {
  dragging = true;
  local.value.eq_gains[i] = v;
  local.value.eq_preset = null;
  send();
}

function applyPreset(name: string) {
  call({ cmd: "apply_eq_preset", name });
}

// Frequency response curve (computed in the Rust backend, same formulas as the filter)
const curve = ref<[number, number][]>([]);
const W = 700, H = 180, DB = 15;
const updateCurve = debounce(async () => {
  if (!("__TAURI_INTERNALS__" in window)) return; // demo in the browser
  curve.value = await invoke<[number, number][]>("eq_curve", { settings: local.value, points: 160 });
}, 30);
watch(local, updateCurve, { deep: true, immediate: true });

const x = (f: number) => (Math.log10(f / 20) / 3) * W;
const y = (db: number) => H / 2 - (db / DB) * (H / 2);
const path = computed(() => curve.value.map(([f, db], i) => `${i ? "L" : "M"}${x(f).toFixed(1)},${y(db).toFixed(1)}`).join(""));
const area = computed(() => (curve.value.length ? `${path.value}L${W},${H / 2}L0,${H / 2}Z` : ""));
const gridF = [50, 100, 200, 500, 1000, 2000, 5000, 10000];
const fmtF = (f: number) => (f >= 1000 ? `${f / 1000}k` : `${f}`);
const preamp = computed(() => props.state.audio_status.preamp_db);
</script>

<template>
  <h2>Equalizer</h2>
  <p class="hint">
    10-band EQ (31 Hz to 16 kHz). It applies to the virtual outputs
    <b>Q810 Control: Game (EQ)</b> and <b>Q810 Control: 7.1 Surround</b>; changes take effect immediately.
    Custom presets: <code>~/.config/quantum810/eq_presets.json</code>.
  </p>

  <div class="card" :class="{ disabled: !state.audio.enabled }">
    <div class="row">
      <span class="label">Preset</span>
      <select :value="local.eq_preset ?? ''" @change="applyPreset(($event.target as HTMLSelectElement).value)">
        <option value="" disabled>Custom</option>
        <option v-for="p in state.eq_presets" :key="p.name" :value="p.name">{{ p.name }}</option>
      </select>
      <div class="spacer"></div>
      <button class="btn" @click="applyPreset('Flat')">Reset</button>
    </div>

    <svg :viewBox="`0 0 ${W} ${H}`" class="curve" preserveAspectRatio="none">
      <line v-for="f in gridF" :key="f" :x1="x(f)" :x2="x(f)" y1="0" :y2="H" class="grid" />
      <line v-for="d in [-12, -6, 6, 12]" :key="d" x1="0" :x2="W" :y1="y(d)" :y2="y(d)" class="grid" />
      <line x1="0" :x2="W" :y1="H / 2" :y2="H / 2" class="zero" />
      <path :d="area" class="area" />
      <path :d="path" class="line" />
      <text v-for="f in gridF" :key="'t' + f" :x="x(f) + 3" :y="H - 4" class="lbl">{{ fmtF(f) }}</text>
    </svg>

    <div class="bands">
      <div v-for="(f, i) in EQ_FREQS" :key="f" class="band">
        <span class="val">{{ local.eq_gains[i] > 0 ? "+" : "" }}{{ local.eq_gains[i] }}</span>
        <input
          type="range" min="-12" max="12" step="0.5" orient="vertical"
          :value="local.eq_gains[i]"
          @input="setGain(i, Number(($event.target as HTMLInputElement).value))"
          @dblclick="setGain(i, 0)"
        />
        <span class="f">{{ fmtF(f) }}</span>
      </div>
    </div>
    <div class="row foot">
      <div class="spacer"></div>
      <span class="muted">Preamp to prevent clipping: {{ preamp.toFixed(1) }} dB</span>
    </div>
  </div>
  <p v-if="!state.audio.enabled" class="hint">Sound processing is turned off (tab "Surround &amp; Microphone").</p>
</template>

<style scoped>
.curve { width: 100%; height: 180px; margin: 16px 0 8px; background: var(--panel-2); border-radius: 10px; border: 1px solid var(--line); }
.grid { stroke: var(--line); stroke-width: 1; }
.zero { stroke: var(--muted); stroke-width: 1; stroke-dasharray: 4 4; }
.line { fill: none; stroke: var(--accent); stroke-width: 2.5; vector-effect: non-scaling-stroke; }
.area { fill: color-mix(in srgb, var(--accent) 18%, transparent); }
.lbl { fill: var(--muted); font-size: 11px; }
.bands { display: grid; grid-template-columns: repeat(10, 1fr); gap: 6px; margin-top: 10px; }
.band { display: flex; flex-direction: column; align-items: center; gap: 6px; }
.band input { writing-mode: vertical-lr; direction: rtl; height: 170px; width: 28px; }
.val { font-variant-numeric: tabular-nums; font-size: 12px; min-height: 16px; }
.f { color: var(--muted); font-size: 12px; }
.foot { margin-top: 18px; }
.muted { color: var(--muted); }
</style>
