<script setup lang="ts">
import { computed } from "vue";
import { call } from "../store";
import type { Anc, Sidetone, State } from "../types";

const props = defineProps<{ state: State }>();
const st = computed(() => props.state.status);
const usable = computed(() => props.state.device_connected);

const ancModes: { v: Anc; l: string }[] = [
  { v: "off", l: "Off" },
  { v: "anc", l: "ANC" },
  { v: "talkthrough", l: "Talk-Through" },
];
const sidetones: { v: Sidetone; l: string }[] = [
  { v: "off", l: "Off" },
  { v: "low", l: "Low" },
  { v: "medium", l: "Medium" },
  { v: "high", l: "High" },
];
const autoOff = [
  { v: 0, l: "Never" },
  { v: 30, l: "30 min" },
  { v: 60, l: "1 h" },
  { v: 120, l: "2 h" },
];
const fwLabels = ["Dongle", "Headset-MCU", "BT (AB1568)", "USB (AB1565)"];
</script>

<template>
  <h2>Headset</h2>
  <p class="hint">Settings stored directly in the headset.</p>

  <div class="card" :class="{ disabled: !usable }">
    <h3>Noise cancelling</h3>
    <div class="row">
      <span class="label">Mode</span>
      <div class="seg">
        <button v-for="m in ancModes" :key="m.v" :class="{ on: st.anc === m.v }" @click="call({ cmd: 'set_anc', mode: m.v })">{{ m.l }}</button>
      </div>
    </div>
    <div class="row">
      <span class="label">Sidetone</span>
      <div class="seg">
        <button v-for="m in sidetones" :key="m.v" :class="{ on: st.sidetone === m.v }" @click="call({ cmd: 'set_sidetone', level: m.v })">{{ m.l }}</button>
      </div>
    </div>
  </div>

  <div class="card" :class="{ disabled: !usable }">
    <h3>Power</h3>
    <div class="row">
      <span class="label">Auto power-off without signal</span>
      <div class="seg">
        <button v-for="m in autoOff" :key="m.v" :class="{ on: st.auto_off_minutes === m.v }" @click="call({ cmd: 'set_auto_off', minutes: m.v })">{{ m.l }}</button>
      </div>
    </div>
    <div class="row">
      <span class="label">Battery</span>
      <span>{{ st.battery_percent != null && st.battery_percent <= 100 ? st.battery_percent + " %" : "?" }}</span>
    </div>
  </div>

  <div class="card">
    <h3>Device info</h3>
    <div class="grid">
      <span>Wireless link</span><span>{{ st.wireless_connected == null ? "?" : st.wireless_connected ? "connected" : "disconnected" }}</span>
      <span>Microphone</span>
      <span :class="{ muted: st.mic_state_raw === 0 }">{{ st.mic_state_raw == null ? "?" : st.mic_state_raw === 0 ? "muted" : "active" }}</span>
      <span>Game/chat dial</span>
      <span class="dial" v-if="st.game_chat_balance_raw != null">
        <span class="end">Chat</span>
        <span class="track"><span class="knob" :style="{ left: (st.game_chat_balance_raw / 16) * 100 + '%' }"></span></span>
        <span class="end">Game</span>
        {{ st.game_chat_balance_raw }} / 16
      </span>
      <span v-else>?</span>
      <span>Bluetooth</span>
      <span>{{ st.bluetooth_connected == null ? "?" : st.bluetooth_connected ? "connected" + (st.bluetooth_device ? ` (${st.bluetooth_device})` : "") : "not connected" }}</span>
      <template v-for="(v, i) in st.firmware ?? []" :key="i">
        <span>Firmware {{ fwLabels[i] }}</span><span>{{ v }}</span>
      </template>
      <span>hidraw</span><span><code>{{ state.device_path ?? "–" }}</code></span>
    </div>
    <p v-if="st.errors?.length" class="hint err">{{ st.errors.join(" · ") }}</p>
  </div>
</template>

<style scoped>
.grid { display: grid; grid-template-columns: 220px 1fr; gap: 8px 12px; }
.grid span:nth-child(odd) { color: var(--muted); }
.err { margin-top: 12px; color: var(--danger); }
.muted { color: var(--danger); font-weight: 600; }
.dial { display: inline-flex; align-items: center; gap: 10px; }
.end { color: var(--muted); font-size: .85em; }
.track { position: relative; width: 140px; height: 6px; border-radius: 3px; background: var(--panel-2); border: 1px solid var(--line); }
.track::after { content: ""; position: absolute; left: 50%; top: -3px; width: 1px; height: 10px; background: var(--muted); }
.knob { position: absolute; top: 50%; width: 12px; height: 12px; margin: -6px 0 0 -6px; border-radius: 50%; background: var(--accent); transition: left .15s; }
</style>
