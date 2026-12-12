<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { call, debounce } from "../store";
import type { AudioSettings, State } from "../types";

const props = defineProps<{ state: State }>();
const a = computed(() => props.state.audio);
const as = computed(() => props.state.audio_status);

function update(patch: Partial<AudioSettings>) {
  call({ cmd: "set_audio", settings: { ...a.value, ...patch } });
}

const threshold = ref(a.value.mic_vad_threshold);
watch(() => a.value.mic_vad_threshold, (v) => (threshold.value = v));
const sendThreshold = debounce((v: number) => update({ mic_vad_threshold: v }), 400);

const hrtfChoice = computed(() => a.value.hrtf_file ?? as.value.hrtf_files[0] ?? "");
const baseName = (p: string) => p.split("/").pop() ?? p;
const running = (b: boolean) => (b ? "running" : "off");
</script>

<template>
  <h2>Surround &amp; Microphone</h2>
  <p class="hint">
    The headset doesn't process sound itself. EQ, surround and noise suppression are handled by
    PipeWire filters started by <code>quantumd</code>.
  </p>

  <div class="card">
    <h3>Sound processing</h3>
    <div class="row">
      <label class="switch"><input type="checkbox" :checked="a.enabled" @change="update({ enabled: !a.enabled })" /><span></span></label>
      <span>Provide the EQ output <b>Q810 Control: Game (EQ)</b></span>
      <div class="spacer"></div>
      <span class="pill" :class="{ ok: as.game_running }"><span class="dot"></span>{{ running(as.game_running) }}</span>
    </div>
    <div class="row">
      <label class="switch"><input type="checkbox" :checked="a.make_default" @change="update({ make_default: !a.make_default })" /><span></span></label>
      <span>Automatically make the virtual devices the default</span>
    </div>
  </div>

  <div class="card" :class="{ disabled: !a.enabled }">
    <h3>Virtual 7.1 surround</h3>
    <div class="row">
      <label class="switch"><input type="checkbox" :checked="a.surround" @change="update({ surround: !a.surround })" /><span></span></label>
      <span>Output <b>Q810 Control: 7.1 Surround</b>: 8 channels, mixed binaurally to stereo</span>
      <div class="spacer"></div>
      <span class="pill" :class="{ ok: as.surround_running }"><span class="dot"></span>{{ running(as.surround_running) }}</span>
    </div>
    <div class="row">
      <span class="label">HRTF dataset (SOFA)</span>
      <select v-if="as.hrtf_files.length" :value="hrtfChoice" @change="update({ hrtf_file: ($event.target as HTMLSelectElement).value })">
        <option v-for="f in as.hrtf_files" :key="f" :value="f">{{ baseName(f) }}</option>
      </select>
      <span v-else class="muted">No SOFA file found. Put one in <code>~/.local/share/quantum810/hrtf/</code>.</span>
    </div>
    <p class="hint small">
      Own implementation using the PipeWire spatializer and an HRTF of your choice. Games should be set to 7.1 for this.
      Free datasets: MIT KEMAR (ships with libmysofa), SADIE II, ARI.
    </p>
  </div>

  <div class="card">
    <h3>Microphone</h3>
    <div class="row">
      <label class="switch">
        <input type="checkbox" :checked="a.mic_noise_suppression" :disabled="!as.rnnoise_available" @change="update({ mic_noise_suppression: !a.mic_noise_suppression })" /><span></span>
      </label>
      <span>Noise suppression (RNNoise) → source <b>Q810 Control: Microphone</b></span>
      <div class="spacer"></div>
      <span class="pill" :class="{ ok: as.mic_running }"><span class="dot"></span>{{ running(as.mic_running) }}</span>
    </div>
    <div class="row" v-if="as.rnnoise_available">
      <span class="label">Voice threshold</span>
      <input type="range" min="0" max="95" step="1" v-model.number="threshold" @input="sendThreshold(threshold)" style="width: 260px" />
      <span>{{ threshold }} %</span>
    </div>
    <div v-else class="notice">
      The RNNoise plugin is missing. Install it with <code>sudo pacman -S noise-suppression-for-voice</code>
    </div>
  </div>

  <div class="card">
    <h3>Devices in PipeWire</h3>
    <div class="grid">
      <span>Headset game output</span><code>{{ as.nodes.game_sink ?? "not found" }}</code>
      <span>Headset chat output</span><code>{{ as.nodes.chat_sink ?? "not active in the current profile" }}</code>
      <span>Headset chat microphone</span><code>{{ as.nodes.chat_source ?? "not found" }}</code>
    </div>
    <div v-for="e in as.errors ?? []" :key="e" class="notice error" style="margin: 12px 0 0">{{ e }}</div>
  </div>
</template>

<style scoped>
.grid { display: grid; grid-template-columns: 180px 1fr; gap: 8px 12px; align-items: center; }
.grid span { color: var(--muted); }
.muted { color: var(--muted); }
.small { margin: 14px 0 0; font-size: 13px; }
</style>
