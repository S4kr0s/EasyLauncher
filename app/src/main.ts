import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import { api } from "./lib/api";
import { setLocale } from "./lib/i18n";
import { info } from "./lib/about";

setLocale(navigator.language);
const app = mount(App, { target: document.getElementById("app")! });
void api.appInfo().then((i) => {
  info.version = i.version;
  setLocale(i.locale, i.formatLocale, i.numberSymbols);
}).catch(() => { /* Keep the browser locale if the shell is unavailable. */ });

export default app;
