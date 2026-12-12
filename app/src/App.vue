<script setup lang="ts">
import { computed, ref } from "vue";
import { store, call } from "./store";
import HeadsetPanel from "./components/HeadsetPanel.vue";
import LightPanel from "./components/LightPanel.vue";
import EqPanel from "./components/EqPanel.vue";
import SoundPanel from "./components/SoundPanel.vue";

const tabs = [
  { id: "headset", label: "Headset", icon: "🎧" },
  { id: "eq", label: "Equalizer", icon: "🎚" },
  { id: "sound", label: "Surround & Microphone", icon: "🔊" },
  { id: "light", label: "Lighting", icon: "💡" },
] as const;
type Tab = (typeof tabs)[number]["id"];
const tab = ref<Tab>("headset");

const s = computed(() => store.state);
const battery = computed(() => s.value?.status.battery_percent ?? null);
const headsetOn = computed(() => s.value?.status.wireless_connected === true);
const batteryColor = computed(() =>
  battery.value == null ? "var(--muted)" : battery.value <= 15 ? "var(--danger)" : battery.value <= 35 ? "#ffb020" : "var(--ok)",
);
</script>

<template>
  <div class="layout">
    <aside>
      <div class="brand">
        <img src="/icon.png" alt="" />
        <div>
          <strong>Q810 Control</strong>
          <small>unofficial · Linux</small>
        </div>
      </div>
      <nav>
        <button v-for="t in tabs" :key="t.id" :class="{ on: tab === t.id }" @click="tab = t.id">
          <span class="ico">{{ t.icon }}</span>{{ t.label }}
        </button>
      </nav>
      <div class="device">
        <div class="battery" v-if="s?.device_connected && headsetOn && battery != null">
          <div class="bar"><div :style="{ width: Math.min(battery, 100) + '%', background: batteryColor }"></div></div>
          <span>{{ battery }} %</span>
        </div>
        <span class="pill" :class="!store.linked ? 'bad' : s?.device_connected ? (headsetOn ? 'ok' : '') : 'bad'">
          <span class="dot"></span>
          {{ !store.linked ? "No daemon" : !s?.device_connected ? "No dongle" : headsetOn ? "Headset connected" : "Headset off" }}
        </span>
        <small v-if="s?.status.firmware" class="fw">FW {{ s.status.firmware[0] }}</small>
        <button class="btn refresh" :disabled="!store.linked" @click="call({ cmd: 'refresh' })" title="Reload">↻</button>
      </div>
    </aside>

    <main>
      <div v-if="!store.linked" class="notice error">
        {{ store.linkError ?? "No connection to quantumd." }}
        The daemon is started automatically; otherwise: <code>systemctl --user start quantumd</code>
      </div>
      <div v-else-if="s && !s.device_connected && tab !== 'eq' && tab !== 'sound'" class="notice error">
        {{ s.device_error ?? "Dongle not found." }}
        <template v-if="s.device_error?.includes('Permission denied')">
          <br />Once: <code>sudo make udev</code> in the source directory (installs <code>70-jbl-quantum810.rules</code>)
          and plug the dongle in again.
        </template>
      </div>

      <template v-if="s">
        <HeadsetPanel v-if="tab === 'headset'" :state="s" />
        <EqPanel v-else-if="tab === 'eq'" :state="s" />
        <SoundPanel v-else-if="tab === 'sound'" :state="s" />
        <LightPanel v-else-if="tab === 'light'" :state="s" />
      </template>
    </main>

    <transition name="fade">
      <div v-if="store.toast" class="toast" :class="{ error: store.toast.error }">{{ store.toast.text }}</div>
    </transition>
  </div>
</template>

<style scoped>
.layout { display: grid; grid-template-columns: 240px 1fr; height: 100vh; }
aside { background: var(--panel); border-right: 1px solid var(--line); display: flex; flex-direction: column; padding: 18px 14px; }
.brand { display: flex; gap: 10px; align-items: center; padding: 0 6px 22px; }
.brand img { width: 38px; height: 38px; }
.brand strong { display: block; font-size: 15px; }
.brand small { color: var(--muted); }
nav { display: flex; flex-direction: column; gap: 4px; }
nav button { text-align: left; font: inherit; color: var(--muted); background: transparent; border: 0; padding: 10px 12px; border-radius: 9px; cursor: pointer; display: flex; gap: 10px; align-items: center; }
nav button:hover { background: var(--panel-2); color: var(--text); }
nav button.on { background: var(--panel-2); color: var(--text); box-shadow: inset 3px 0 0 var(--accent); }
.ico { width: 20px; text-align: center; }
.device { margin-top: auto; display: flex; flex-direction: column; gap: 10px; align-items: flex-start; padding: 0 6px; }
.battery { display: flex; align-items: center; gap: 8px; width: 100%; }
.bar { flex: 1; height: 8px; background: var(--panel-2); border-radius: 4px; overflow: hidden; border: 1px solid var(--line); }
.bar div { height: 100%; transition: width .3s; }
.fw { color: var(--muted); }
.refresh { padding: 4px 10px; }
main { overflow-y: auto; padding: 26px 30px; }
.toast { position: fixed; right: 20px; bottom: 20px; background: var(--panel-2); border: 1px solid var(--line); padding: 10px 16px; border-radius: 10px; max-width: 480px; box-shadow: 0 8px 30px #0008; }
.toast.error { border-color: var(--danger); }
.fade-enter-active, .fade-leave-active { transition: opacity .2s; }
.fade-enter-from, .fade-leave-to { opacity: 0; }
</style>
