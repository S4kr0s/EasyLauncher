// UI language follows the system: German for any "de" locale, English otherwise.
// Numbers and sizes are formatted for the full system locale (so fr and ja get
// their own separators). Messages from the core (errors) stay English.

import { region } from "./system.svelte";

type Plural = { one: string; other: string };
type Entry = string | Plural;

const en = {
  "app.loading": "Loading…",
  "app.welcome": "Welcome!",
  "app.welcomeHint": "Paste the link your friend sent you. It adds their projects here.",
  "app.add": "Add",
  "app.adding": "Adding…",
  "app.noProjects": "No projects in your hubs yet.",
  "app.hubUnreachable": "Can't reach a hub. Check your internet.",
  "app.addAccount": "Add account",
  "app.settings": "Settings",
  "app.about": "About EasyLauncher",
  "status.working": "Working…",
  "status.notInstalled": "Not installed",
  "status.updateAvailable": "Update available",
  "status.ready": "Ready",

  "project.minecraft": "Minecraft {version}",
  "project.latestRelease": "latest release",
  "project.latestSnapshot": "latest snapshot",
  "project.pack": "Pack {version}",
  "project.sizeOf": "{done} of {total}",
  "project.playing": "Playing",
  "project.working": "Working…",
  "project.unreachable": "Can't reach this project right now.",
  "project.unreachableInstalled": "Can't reach this project right now. You can still play the installed version.",
  "project.firstDownload": "Download about {size} the first time.",
  "project.checking": "Checking…",
  "project.updateReady": {
    one: "Update ready: {n} file changes. Your settings, keybinds and maps stay.",
    other: "Update ready: {n} files change. Your settings, keybinds and maps stay.",
  },
  "project.upToDate": "Up to date",
  "project.keeping": {
    one: "Keeping your own changes to {n} config file.",
    other: "Keeping your own changes to {n} config files.",
  },
  "project.updateOnly": "Update only",
  "project.addAccountToPlay": "Add account to play",
  "project.installPlay": "Install & Play",
  "project.updatePlay": "Update & Play",
  "project.play": "Play",
  "tab.overview": "Overview",
  "tab.mods": "Mods",
  "tab.modsCount": "Mods ({n})",
  "tab.options": "Options",
  "tab.log": "Log",
  "project.servers": "Servers",
  "project.serversAdded": "Added to your server list.",
  "project.autoJoins": "Play joins the first one directly.",
  "project.whatsNew": "What's new",
  "project.nothingElse": "Nothing else to show here yet.",
  "project.optional": "Optional",
  "project.applyNextPlay": "Changes apply on the next Play.",
  "project.included": "Included",
  "project.memory": "Memory: {gb} GB",
  "project.packSuggests": "The pack suggests {gb} GB.",
  "project.moreNotFaster": "More isn't always faster.",
  "project.reset": "Reset",
  "project.java": "Java",
  "project.javaAuto": "Automatic (recommended)",
  "project.choose": "Choose…",
  "project.automatic": "Automatic",
  "project.chooseJava": "Choose a java executable",
  "project.extraJava": "Extra Java arguments",
  "project.windowSize": "Window size",
  "project.autoJoin": "Join the server when the game starts",
  "project.openFolder": "Open game folder",
  "project.uninstallWarn": "Deletes this project's folder, including singleplayer worlds.",
  "project.delete": "Delete",
  "project.cancel": "Cancel",
  "project.uninstall": "Uninstall…",
  "project.saved": "Saved",
  "project.logEmpty": "Nothing yet. Output appears here while installing and playing.",

  "task.starting": "Starting…",
  "task.needsDownloads": { one: "{n} file needs a browser download", other: "{n} files need a browser download" },
  "task.gameClosed": "Game closed (exit code {code})",

  "stage.Checking for updates": "Checking for updates",
  "stage.Up to date": "Up to date",
  "stage.Running": "Running",
  "stage.Updating files": "Updating files",
  "stage.Checking files": "Checking files",
  "stage.Preparing Minecraft": "Preparing Minecraft",
  "stage.Downloading loader libraries": "Downloading loader libraries",
  "stage.Downloading Minecraft": "Downloading Minecraft",
  "stage.Downloading assets": "Downloading assets",
  "stage.downloadingFiles": { one: "Downloading {n} file", other: "Downloading {n} files" },
  "stage.installingJava": "Installing Java {major}",
  "stage.downloadingLoader": "Downloading {kind} {version}",
  "stage.installingLoader": "Installing {kind} {version} (this takes a minute the first time)",

  "settings.title": "Settings",
  "settings.hubs": "Hubs",
  "settings.hubsHint": "A hub is a link to a list of projects, usually from a friend.",
  "settings.removeHub": "Remove hub",
  "settings.addHub": "Add hub",
  "settings.defaults": "Defaults",
  "settings.memory": "Memory for new projects: {gb} GB",
  "settings.notLoaded": "Couldn't read the settings: {error}",
  "settings.notSaved": "Couldn't save the settings, so they stay as they were: {error}",
  "settings.showAdvanced": "Show advanced",
  "settings.hideAdvanced": "Hide advanced",
  "settings.jvmArgs": "Java arguments for every project",
  "settings.msClient": "Microsoft app client id",
  "settings.builtIn": "Built-in",
  "settings.msClientHint": "Only needed if this build has no Microsoft sign-in.",
  "settings.done": "Done",

  "updates.title": "Updates",
  "updates.auto": "Check for updates automatically",
  "updates.check": "Check for updates",
  "updates.checking": "Checking…",
  "updates.none": "EasyLauncher {version} is the latest version.",
  "updates.available": "EasyLauncher {version} is available.",
  "updates.install": "Install and restart",
  "updates.installQuits": "Install (EasyLauncher quits)",
  "updates.downloading": "Downloading the update… {pct}",
  "updates.downloadingNoSize": "Downloading the update…",
  "updates.installing": "Installing…",
  "updates.restarting": "Restarting…",
  "updates.installed": "Version {version} is installed. Quit and reopen EasyLauncher to use it.",
  "updates.restart": "Restart now",
  "updates.failed": "The update didn't work: {error}",
  "updates.offline": "Can't reach the update server. Check your internet and try again.",
  "updates.retry": "Try again",
  "updates.unavailable": "Updates are not available in this build.",
  "updates.current": "You have version {version}.",
  "updates.later": "Later",
  "updates.inUse": "Close the game and wait for installs to finish, then update.",
  "updates.busyUpdating": "EasyLauncher is installing an update. Try again after it restarts.",
  "updates.view": "View",
  "updates.banner": "EasyLauncher {version} is ready to install.",

  "about.title": "About",
  "about.version": "Version {version}",
  "about.madeBy": "Made by Sakros",
  "about.license": "Released under the MIT license.",
  "about.source": "Source code on GitHub",
  "about.support": "Support",
  "about.unofficial": "EasyLauncher is unofficial and not affiliated with Mojang or Microsoft. Minecraft is a trademark of Mojang Studios.",
  "about.privacy": "Privacy",
  "about.privacyText": "EasyLauncher has no account of its own, no analytics and no ads. It only connects to these places:",
  "about.privacyHubs": "The hub and pack links you add, the file links in those packs, and the image links in them.",
  "about.notices": "Third-party licenses",
  "about.showNotices": "Show third-party licenses",
  "about.hideNotices": "Hide third-party licenses",
  "about.noticesMissing": "The license list isn't part of this build.",
  "about.close": "Close",

  "accounts.title": "Accounts",
  "accounts.microsoft": "Microsoft",
  "accounts.offline": "Offline (singleplayer and offline servers only)",
  "accounts.active": "Active",
  "accounts.use": "Use",
  "accounts.remove": "Remove",
  "accounts.removeName": "Remove {name}",
  "accounts.enterCode": "On the page that just opened, enter this code and sign in with the Microsoft account you play Minecraft with:",
  "accounts.copyCode": "Copy code",
  "accounts.openAgain": "Open page again",
  "accounts.waiting": "Waiting for you to finish…",
  "accounts.signIn": "Sign in with Microsoft",
  "accounts.noMicrosoft": "Microsoft sign-in isn't set up in this build yet. Offline players work for testing.",
  "accounts.offlineName": "Offline player name",
  "accounts.addOffline": "Add offline",
  "accounts.expired": "The code expired. Try again.",
  "accounts.done": "Done",

  "downloads.label": "Downloads needed",
  "downloads.title": { one: "{n} file to download", other: "{n} files to download" },
  "downloads.lead":
    "The makers of these only allow downloads from their own website. Press Open: your browser downloads the file by itself after a few seconds. You can close each tab once its download is done. EasyLauncher finds the files in your Downloads folder on its own.",
  "downloads.found": "{found} of {total} found",
  "downloads.foundOne": "Found",
  "downloads.open": "Open",
  "downloads.openAgain": "Open again",
  "downloads.chooseTitle": "Choose the downloaded files",
  "downloads.wrongFiles": "Those aren't the files this pack needs.",
  "downloads.cancel": "Cancel",
  "downloads.choose": "Choose files…",
  "downloads.openBatch": "Open {count} in browser",
  "downloads.openBatchOf": "Open {count} of {total} in browser",
  "downloads.waiting": "Waiting for downloads…",
} satisfies Record<string, Entry>;

export type Key = keyof typeof en;

const de: Record<Key, Entry> = {
  "app.loading": "Lädt…",
  "app.welcome": "Willkommen!",
  "app.welcomeHint": "Füge den Link ein, den dir dein Freund geschickt hat. Damit erscheinen seine Projekte hier.",
  "app.add": "Hinzufügen",
  "app.adding": "Wird hinzugefügt…",
  "app.noProjects": "In deinen Hubs sind noch keine Projekte.",
  "app.hubUnreachable": "Ein Hub ist nicht erreichbar. Prüfe deine Internetverbindung.",
  "app.addAccount": "Konto hinzufügen",
  "app.settings": "Einstellungen",
  "app.about": "Über EasyLauncher",
  "status.working": "Läuft…",
  "status.notInstalled": "Nicht installiert",
  "status.updateAvailable": "Update verfügbar",
  "status.ready": "Bereit",

  "project.minecraft": "Minecraft {version}",
  "project.latestRelease": "neueste Version",
  "project.latestSnapshot": "neuester Snapshot",
  "project.pack": "Pack {version}",
  "project.sizeOf": "{done} von {total}",
  "project.playing": "Spielt",
  "project.working": "Läuft…",
  "project.unreachable": "Dieses Projekt ist gerade nicht erreichbar.",
  "project.unreachableInstalled": "Dieses Projekt ist gerade nicht erreichbar. Die installierte Version kannst du trotzdem spielen.",
  "project.firstDownload": "Beim ersten Mal werden etwa {size} geladen.",
  "project.checking": "Wird geprüft…",
  "project.updateReady": {
    one: "Update bereit: {n} Datei ändert sich. Deine Einstellungen, Tastenbelegung und Welten bleiben.",
    other: "Update bereit: {n} Dateien ändern sich. Deine Einstellungen, Tastenbelegung und Welten bleiben.",
  },
  "project.upToDate": "Aktuell",
  "project.keeping": {
    one: "Deine eigenen Änderungen an {n} Konfigurationsdatei bleiben erhalten.",
    other: "Deine eigenen Änderungen an {n} Konfigurationsdateien bleiben erhalten.",
  },
  "project.updateOnly": "Nur aktualisieren",
  "project.addAccountToPlay": "Konto hinzufügen zum Spielen",
  "project.installPlay": "Installieren & Spielen",
  "project.updatePlay": "Aktualisieren & Spielen",
  "project.play": "Spielen",
  "tab.overview": "Übersicht",
  "tab.mods": "Mods",
  "tab.modsCount": "Mods ({n})",
  "tab.options": "Optionen",
  "tab.log": "Protokoll",
  "project.servers": "Server",
  "project.serversAdded": "Zu deiner Serverliste hinzugefügt.",
  "project.autoJoins": "Spielen verbindet direkt mit dem ersten.",
  "project.whatsNew": "Neuigkeiten",
  "project.nothingElse": "Hier gibt es noch nichts weiter zu sehen.",
  "project.optional": "Optional",
  "project.applyNextPlay": "Änderungen gelten beim nächsten Spielen.",
  "project.included": "Enthalten",
  "project.memory": "Arbeitsspeicher: {gb} GB",
  "project.packSuggests": "Das Pack empfiehlt {gb} GB.",
  "project.moreNotFaster": "Mehr ist nicht immer schneller.",
  "project.reset": "Zurücksetzen",
  "project.java": "Java",
  "project.javaAuto": "Automatisch (empfohlen)",
  "project.choose": "Auswählen…",
  "project.automatic": "Automatisch",
  "project.chooseJava": "Java-Programm auswählen",
  "project.extraJava": "Zusätzliche Java-Argumente",
  "project.windowSize": "Fenstergröße",
  "project.autoJoin": "Beim Spielstart mit dem Server verbinden",
  "project.openFolder": "Spielordner öffnen",
  "project.uninstallWarn": "Löscht den Ordner dieses Projekts, auch Einzelspielerwelten.",
  "project.delete": "Löschen",
  "project.cancel": "Abbrechen",
  "project.uninstall": "Deinstallieren…",
  "project.saved": "Gespeichert",
  "project.logEmpty": "Noch leer. Hier erscheint die Ausgabe beim Installieren und Spielen.",

  "task.starting": "Startet…",
  "task.needsDownloads": { one: "{n} Datei muss im Browser geladen werden", other: "{n} Dateien müssen im Browser geladen werden" },
  "task.gameClosed": "Spiel beendet (Exit-Code {code})",

  "stage.Checking for updates": "Suche nach Updates",
  "stage.Up to date": "Aktuell",
  "stage.Running": "Läuft",
  "stage.Updating files": "Dateien werden aktualisiert",
  "stage.Checking files": "Dateien werden geprüft",
  "stage.Preparing Minecraft": "Minecraft wird vorbereitet",
  "stage.Downloading loader libraries": "Loader-Bibliotheken werden geladen",
  "stage.Downloading Minecraft": "Minecraft wird geladen",
  "stage.Downloading assets": "Spieldaten werden geladen",
  "stage.downloadingFiles": { one: "{n} Datei wird geladen", other: "{n} Dateien werden geladen" },
  "stage.installingJava": "Java {major} wird installiert",
  "stage.downloadingLoader": "{kind} {version} wird geladen",
  "stage.installingLoader": "{kind} {version} wird installiert (beim ersten Mal dauert das eine Minute)",

  "settings.title": "Einstellungen",
  "settings.hubs": "Hubs",
  "settings.hubsHint": "Ein Hub ist ein Link zu einer Liste von Projekten, meist von einem Freund.",
  "settings.removeHub": "Hub entfernen",
  "settings.addHub": "Hub hinzufügen",
  "settings.defaults": "Standard",
  "settings.memory": "Arbeitsspeicher für neue Projekte: {gb} GB",
  "settings.notLoaded": "Die Einstellungen konnten nicht gelesen werden: {error}",
  "settings.notSaved": "Die Einstellungen konnten nicht gespeichert werden und bleiben, wie sie waren: {error}",
  "settings.showAdvanced": "Erweitert anzeigen",
  "settings.hideAdvanced": "Erweitert ausblenden",
  "settings.jvmArgs": "Java-Argumente für alle Projekte",
  "settings.msClient": "Client-ID der Microsoft-App",
  "settings.builtIn": "Eingebaut",
  "settings.msClientHint": "Nur nötig, wenn dieser Build keine Microsoft-Anmeldung hat.",
  "settings.done": "Fertig",

  "updates.title": "Updates",
  "updates.auto": "Automatisch nach Updates suchen",
  "updates.check": "Nach Updates suchen",
  "updates.checking": "Wird gesucht…",
  "updates.none": "EasyLauncher {version} ist die neueste Version.",
  "updates.available": "EasyLauncher {version} ist verfügbar.",
  "updates.install": "Installieren und neu starten",
  "updates.installQuits": "Installieren (EasyLauncher wird beendet)",
  "updates.downloading": "Update wird geladen… {pct}",
  "updates.downloadingNoSize": "Update wird geladen…",
  "updates.installing": "Wird installiert…",
  "updates.restarting": "Startet neu…",
  "updates.installed": "Version {version} ist installiert. Beende EasyLauncher und öffne es neu, um sie zu nutzen.",
  "updates.restart": "Jetzt neu starten",
  "updates.failed": "Das Update hat nicht geklappt: {error}",
  "updates.offline": "Der Update-Server ist nicht erreichbar. Prüf deine Internetverbindung und versuch es noch mal.",
  "updates.retry": "Erneut versuchen",
  "updates.unavailable": "Updates sind in diesem Build nicht verfügbar.",
  "updates.current": "Du hast Version {version}.",
  "updates.later": "Später",
  "updates.inUse": "Schließ das Spiel und warte, bis Installationen fertig sind, dann aktualisiere.",
  "updates.busyUpdating": "EasyLauncher installiert gerade ein Update. Versuch es nach dem Neustart noch einmal.",
  "updates.view": "Ansehen",
  "updates.banner": "EasyLauncher {version} ist bereit zur Installation.",

  "about.title": "Über",
  "about.version": "Version {version}",
  "about.madeBy": "Gemacht von Sakros",
  "about.license": "Veröffentlicht unter der MIT-Lizenz.",
  "about.source": "Quellcode auf GitHub",
  "about.support": "Unterstützen",
  "about.unofficial": "EasyLauncher ist inoffiziell und gehört nicht zu Mojang oder Microsoft. Minecraft ist eine Marke von Mojang Studios.",
  "about.privacy": "Datenschutz",
  "about.privacyText": "EasyLauncher hat kein eigenes Konto, keine Analyse und keine Werbung. Es verbindet sich nur mit diesen Stellen:",
  "about.privacyHubs": "Die Hub- und Pack-Links, die du hinzufügst, die Datei-Links in diesen Packs und die Bildlinks darin.",
  "about.notices": "Lizenzen von Drittanbietern",
  "about.showNotices": "Lizenzen von Drittanbietern anzeigen",
  "about.hideNotices": "Lizenzen von Drittanbietern ausblenden",
  "about.noticesMissing": "Die Lizenzliste ist nicht Teil dieses Builds.",
  "about.close": "Schließen",

  "accounts.title": "Konten",
  "accounts.microsoft": "Microsoft",
  "accounts.offline": "Offline (nur Einzelspieler und Offline-Server)",
  "accounts.active": "Aktiv",
  "accounts.use": "Verwenden",
  "accounts.remove": "Entfernen",
  "accounts.removeName": "{name} entfernen",
  "accounts.enterCode": "Gib auf der gerade geöffneten Seite diesen Code ein und melde dich mit dem Microsoft-Konto an, mit dem du Minecraft spielst:",
  "accounts.copyCode": "Code kopieren",
  "accounts.openAgain": "Seite erneut öffnen",
  "accounts.waiting": "Warte, bis du fertig bist…",
  "accounts.signIn": "Mit Microsoft anmelden",
  "accounts.noMicrosoft": "Die Microsoft-Anmeldung ist in diesem Build noch nicht eingerichtet. Offline-Spieler gehen zum Testen.",
  "accounts.offlineName": "Name des Offline-Spielers",
  "accounts.addOffline": "Offline hinzufügen",
  "accounts.expired": "Der Code ist abgelaufen. Versuch es noch einmal.",
  "accounts.done": "Fertig",

  "downloads.label": "Downloads nötig",
  "downloads.title": { one: "{n} Datei zum Herunterladen", other: "{n} Dateien zum Herunterladen" },
  "downloads.lead":
    "Die Macher dieser Dateien erlauben Downloads nur über ihre eigene Website. Drück auf Öffnen: Dein Browser lädt die Datei nach ein paar Sekunden von selbst. Jeden Tab kannst du schließen, sobald sein Download fertig ist. EasyLauncher findet die Dateien in deinem Download-Ordner von selbst.",
  "downloads.found": "{found} von {total} gefunden",
  "downloads.foundOne": "Gefunden",
  "downloads.open": "Öffnen",
  "downloads.openAgain": "Erneut öffnen",
  "downloads.chooseTitle": "Heruntergeladene Dateien auswählen",
  "downloads.wrongFiles": "Das sind nicht die Dateien, die dieses Pack braucht.",
  "downloads.cancel": "Abbrechen",
  "downloads.choose": "Dateien auswählen…",
  "downloads.openBatch": "{count} im Browser öffnen",
  "downloads.openBatchOf": "{count} von {total} im Browser öffnen",
  "downloads.waiting": "Warte auf Downloads…",
};

export const dictionaries = { en, de } as Record<"en" | "de", Record<Key, Entry>>;

const formats = new Map<number | undefined, Intl.NumberFormat>();

const canonical = (tag: string | null | undefined) => {
  try {
    return tag ? Intl.getCanonicalLocales(tag.replace(/_/g, "-"))[0] : undefined;
  } catch {
    return undefined;
  }
};

/** The user's own decimal and grouping symbols (system settings), when they override the format locale's. */
export type NumberSymbols = { decimal: string; group: string };


/** Sets the system locale (a BCP 47 tag such as "de-DE" or "fr-FR"): `tag` picks the language,
 * `format` (the regional format, when it differs) formats numbers. */
export function setLocale(tag: string, format?: string | null, symbols?: NumberSymbols | null) {
  const language = canonical(tag) ?? "en";
  formats.clear();
  region.locale = canonical(format) ?? language;
  region.own = symbols ?? null;
  region.lang = language.toLowerCase().startsWith("de") ? "de" : "en";
  document.documentElement.lang = region.lang;
}
export const currentLang = () => region.lang;
export const currentLocale = () => region.locale;

type Params = Record<string, string | number>;

export function t(key: Key, params: Params = {}): string {
  const { lang } = region;
  let entry = dictionaries[lang][key] ?? en[key];
  if (typeof entry !== "string") {
    const n = Number(params.n ?? params.count ?? 0);
    entry = new Intl.PluralRules(lang).select(n) === "one" ? entry.one : entry.other;
  }
  return entry.replace(/\{(\w+)\}/g, (m, name) =>
    name in params ? (typeof params[name] === "number" ? num(params[name] as number) : String(params[name])) : m,
  );
}

export function num(n: number, digits?: number): string {
  const { locale, own } = region;
  let f = formats.get(digits);
  if (!f) {
    f = new Intl.NumberFormat(locale, digits === undefined ? {} : { minimumFractionDigits: digits, maximumFractionDigits: digits });
    formats.set(digits, f);
  }
  if (!own) return f.format(n);
  const o = own;
  return f.formatToParts(n).map((p) => (p.type === "decimal" ? o.decimal : p.type === "group" ? o.group : p.value)).join("");
}

/** Megabytes from a megabyte setting, shown as gigabytes with one decimal. */
export const gb = (megabytes: number) => num(megabytes / 1024, 1);

/** A download size: GB with one decimal from 1 GB up, whole MB below. */
export function size(bytes: number): string {
  return bytes >= 1e9 ? `${num(bytes / 1e9, 1)} GB` : `${num(Math.max(1, Math.round(bytes / 1e6)))} MB`;
}

const patterns: [RegExp, (m: RegExpMatchArray) => string][] = [
  [/^Downloading (\d+) files$/, (m) => t("stage.downloadingFiles", { n: +m[1] })],
  [/^Installing Java (\d+)$/, (m) => t("stage.installingJava", { major: m[1] })],
  [/^Installing (\w+) (\S+) \(this takes a minute the first time\)$/, (m) => t("stage.installingLoader", { kind: m[1], version: m[2] })],
  [/^Downloading (\w+) (\S+)$/, (m) => t("stage.downloadingLoader", { kind: m[1], version: m[2] })],
];

const known: Record<string, Key> = {
  "Close the game and wait for installs to finish, then update.": "updates.inUse",
  "EasyLauncher is installing an update. Try again after it restarts.": "updates.busyUpdating",
  "Updates are not available in this build.": "updates.unavailable",
};

/** Translates the few app messages the UI knows; others (core errors) stay as they are. */
export function message(text: string): string {
  const key = known[text.replace(/^Error: /, "")];
  return key ? t(key) : text;
}

/** Translates a stage text sent by the core; unknown texts pass through. */
export function stage(text: string): string {
  const key = `stage.${text}` as Key;
  if (key in en) return t(key);
  for (const [re, f] of patterns) {
    const m = text.match(re);
    if (m) return f(m);
  }
  return text;
}
