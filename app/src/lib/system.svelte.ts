import type { NumberSymbols } from "./i18n";

// Shell preferences arrive after the initial render.
export const info = $state({ version: "" });
export const region = $state({ locale: "en", lang: "en" as "en" | "de", own: null as NumberSymbols | null });
