import { createApp } from "vue";
import { createPinia } from "pinia";
import "./styles/tokens.css";
import "./styles/app.css";
import "./styles/shelf.css";
import "./styles/overview.css";
import "./styles/responsive.css";
import App from "./App.vue";

const app = createApp(App);
app.use(createPinia());
app.mount("#app");
