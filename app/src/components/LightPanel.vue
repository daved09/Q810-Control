<script setup lang="ts">
import { computed, ref } from "vue";
import { call } from "../store";
import type { Effect, LedGroup, LightingGroup, State } from "../types";

const props = defineProps<{ state: State }>();
const usable = computed(() => props.state.device_connected);
const lightOn = computed(() => props.state.status.light_on === true);

const effects: { v: Effect; l: string }[] = [
  { v: "solid", l: "Static" },
  { v: "breathing", l: "Breathing" },
  { v: "wave", l: "Wave" },
  { v: "glitch", l: "Glitch" },
  { v: "spin_cw", l: "Spin ↻" },
  { v: "spin_ccw", l: "Spin ↺" },
  { v: "rise", l: "Rise" },
];
const speeds = [25, 50, 75, 100];

const color = ref("#ff6a1a");
const effect = ref<Effect>("solid");
const speed = ref(100);
const target = ref<"all" | LedGroup>("all");
const swatches = ["#ff6a1a", "#ff2a2a", "#ffd400", "#3ddc84", "#00d8b8", "#2a7bff", "#8a3dff", "#ff3dc8", "#ffffff"];

function hexToRgb(h: string) {
  const v = parseInt(h.slice(1), 16);
  return { r: (v >> 16) & 255, g: (v >> 8) & 255, b: v & 255 };
}

function apply() {
  const groups: LedGroup[] = target.value === "all" ? ["logo", "ring"] : [target.value];
  const lg: LightingGroup[] = groups.map((g) => ({
    group: g,
    speed: speed.value,
    key_frames: [{ ...hexToRgb(color.value), effect: effect.value, start_segment: 0 }],
  }));
  call({ cmd: "set_lighting", groups: lg });
}
</script>

<template>
  <h2>Lighting</h2>
  <p class="hint">RGB ring and logo on the ear cups. The setting is stored in the headset.</p>

  <div class="card" :class="{ disabled: !usable }">
    <div class="row">
      <label class="switch"><input type="checkbox" :checked="lightOn" @change="call({ cmd: 'set_light', on: !lightOn })" /><span></span></label>
      <span>Lighting {{ lightOn ? "on" : "off" }}</span>
    </div>
  </div>

  <div class="card" :class="{ disabled: !usable }">
    <h3>Presets</h3>
    <div class="presets">
      <button v-for="p in state.light_presets" :key="p" class="btn" @click="call({ cmd: 'apply_light_preset', name: p })">{{ p }}</button>
    </div>
    <p class="hint small">Custom presets: <code>~/.config/quantum810/lighting_presets.json</code> (same format as <code>data/lighting_presets.json</code>).</p>
  </div>

  <div class="card" :class="{ disabled: !usable }">
    <h3>Custom color</h3>
    <div class="row">
      <span class="label">Color</span>
      <input type="color" v-model="color" class="picker" />
      <button v-for="c in swatches" :key="c" class="sw" :style="{ background: c }" :class="{ on: c === color }" @click="color = c"></button>
    </div>
    <div class="row">
      <span class="label">Area</span>
      <div class="seg">
        <button :class="{ on: target === 'all' }" @click="target = 'all'">Both</button>
        <button :class="{ on: target === 'ring' }" @click="target = 'ring'">Ring</button>
        <button :class="{ on: target === 'logo' }" @click="target = 'logo'">Logo</button>
      </div>
    </div>
    <div class="row">
      <span class="label">Effect</span>
      <div class="seg">
        <button v-for="e in effects" :key="e.v" :class="{ on: effect === e.v }" @click="effect = e.v">{{ e.l }}</button>
      </div>
    </div>
    <div class="row" v-if="effect !== 'solid'">
      <span class="label">Speed</span>
      <div class="seg">
        <button v-for="s in speeds" :key="s" :class="{ on: speed === s }" @click="speed = s">{{ s }}</button>
      </div>
    </div>
    <div class="row">
      <span class="label"></span>
      <button class="btn primary" @click="apply">Apply</button>
    </div>
  </div>
</template>

<style scoped>
.presets { display: flex; flex-wrap: wrap; gap: 8px; }
.picker { width: 44px; height: 32px; border: 1px solid var(--line); border-radius: 8px; background: none; padding: 0; cursor: pointer; }
.sw { width: 24px; height: 24px; border-radius: 50%; border: 2px solid transparent; cursor: pointer; }
.sw.on { border-color: var(--text); }
</style>
