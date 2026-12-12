import { createApp } from "vue";
import App from "./App.vue";
import { init } from "./store";
import "./style.css";

init();
createApp(App).mount("#app");
