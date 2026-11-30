import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import { api } from "./lib/api";
import { setLocale } from "./lib/i18n";
import { info } from "./lib/about";

// Language and version come from the shell before the first render.
const app = api
  .appInfo()
  .then((i) => {
    info.version = i.version;
    setLocale(i.locale, i.formatLocale, i.numberSymbols);
  })
  .catch(() => setLocale(navigator.language))
  .then(() => mount(App, { target: document.getElementById("app")! }));

export default app;
