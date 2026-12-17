// UI language follows the system: German for any "de" locale, English otherwise.
import { region } from "./system.svelte";

type Entry = string | { one: string; other: string };
type Row = readonly [string, string] | readonly [string, string, string, string];

const M = {
  "app.loading": ["Loading…", "Lädt…"],
  "app.welcome": ["Welcome!", "Willkommen!"],
  "app.welcomeHint": ["Paste the link your friend sent you. It adds their projects here.", "Füge den Link ein, den dir dein Freund geschickt hat. Damit erscheinen seine Projekte hier."],
  "app.add": ["Add", "Hinzufügen"],
  "app.adding": ["Adding…", "Wird hinzugefügt…"],
  "app.noProjects": ["No projects in your hubs yet.", "In deinen Hubs sind noch keine Projekte."],
  "app.hubUnreachable": ["Can't reach a hub. Check your internet.", "Ein Hub ist nicht erreichbar. Prüfe deine Internetverbindung."],
  "app.addAccount": ["Add account", "Konto hinzufügen"],
  "app.settings": ["Settings", "Einstellungen"],
  "app.about": ["About EasyLauncher", "Über EasyLauncher"],
  "status.working": ["Working…", "Läuft…"],
  "status.notInstalled": ["Not installed", "Nicht installiert"],
  "status.updateAvailable": ["Update available", "Update verfügbar"],
  "status.ready": ["Ready", "Bereit"],
  "project.minecraft": ["Minecraft {version}", "Minecraft {version}"],
  "project.latestRelease": ["latest release", "neueste Version"],
  "project.latestSnapshot": ["latest snapshot", "neuester Snapshot"],
  "project.pack": ["Pack {version}", "Pack {version}"],
  "project.sizeOf": ["{done} of {total}", "{done} von {total}"],
  "project.playing": ["Playing", "Spielt"],
  "project.working": ["Working…", "Läuft…"],
  "project.unreachable": ["Can't reach this project right now.", "Dieses Projekt ist gerade nicht erreichbar."],
  "project.unreachableInstalled": ["Can't reach this project right now. You can still play the installed version.", "Dieses Projekt ist gerade nicht erreichbar. Die installierte Version kannst du trotzdem spielen."],
  "project.firstDownload": ["Download about {size} the first time.", "Beim ersten Mal werden etwa {size} geladen."],
  "project.checking": ["Checking…", "Wird geprüft…"],
  "project.updateReady": ["Update ready: {n} file changes. Your settings, keybinds and maps stay.", "Update ready: {n} files change. Your settings, keybinds and maps stay.", "Update bereit: {n} Datei ändert sich. Deine Einstellungen, Tastenbelegung und Welten bleiben.", "Update bereit: {n} Dateien ändern sich. Deine Einstellungen, Tastenbelegung und Welten bleiben."],
  "project.upToDate": ["Up to date", "Aktuell"],
  "project.keeping": ["Keeping your own changes to {n} config file.", "Keeping your own changes to {n} config files.", "Deine eigenen Änderungen an {n} Konfigurationsdatei bleiben erhalten.", "Deine eigenen Änderungen an {n} Konfigurationsdateien bleiben erhalten."],
  "project.updateOnly": ["Update only", "Nur aktualisieren"],
  "project.addAccountToPlay": ["Add account to play", "Konto hinzufügen zum Spielen"],
  "project.installPlay": ["Install & Play", "Installieren & Spielen"],
  "project.updatePlay": ["Update & Play", "Aktualisieren & Spielen"],
  "project.play": ["Play", "Spielen"],
  "tab.overview": ["Overview", "Übersicht"],
  "tab.mods": ["Mods", "Mods"],
  "tab.modsCount": ["Mods ({n})", "Mods ({n})"],
  "tab.options": ["Options", "Optionen"],
  "tab.log": ["Log", "Protokoll"],
  "project.servers": ["Servers", "Server"],
  "project.serversAdded": ["Added to your server list.", "Zu deiner Serverliste hinzugefügt."],
  "project.autoJoins": ["Play joins the first one directly.", "Spielen verbindet direkt mit dem ersten."],
  "project.whatsNew": ["What's new", "Neuigkeiten"],
  "project.nothingElse": ["Nothing else to show here yet.", "Hier gibt es noch nichts weiter zu sehen."],
  "project.optional": ["Optional", "Optional"],
  "project.applyNextPlay": ["Changes apply on the next Play.", "Änderungen gelten beim nächsten Spielen."],
  "project.included": ["Included", "Enthalten"],
  "project.memory": ["Memory: {gb} GB", "Arbeitsspeicher: {gb} GB"],
  "project.packSuggests": ["The pack suggests {gb} GB.", "Das Pack empfiehlt {gb} GB."],
  "project.moreNotFaster": ["More isn't always faster.", "Mehr ist nicht immer schneller."],
  "project.reset": ["Reset", "Zurücksetzen"],
  "project.java": ["Java", "Java"],
  "project.javaAuto": ["Automatic (recommended)", "Automatisch (empfohlen)"],
  "project.choose": ["Choose…", "Auswählen…"],
  "project.automatic": ["Automatic", "Automatisch"],
  "project.chooseJava": ["Choose a java executable", "Java-Programm auswählen"],
  "project.extraJava": ["Extra Java arguments", "Zusätzliche Java-Argumente"],
  "project.windowSize": ["Window size", "Fenstergröße"],
  "project.autoJoin": ["Join the server when the game starts", "Beim Spielstart mit dem Server verbinden"],
  "project.openFolder": ["Open game folder", "Spielordner öffnen"],
  "project.uninstallWarn": ["Deletes this project's folder, including singleplayer worlds.", "Löscht den Ordner dieses Projekts, auch Einzelspielerwelten."],
  "project.delete": ["Delete", "Löschen"],
  "project.cancel": ["Cancel", "Abbrechen"],
  "project.uninstall": ["Uninstall…", "Deinstallieren…"],
  "project.saved": ["Saved", "Gespeichert"],
  "project.logEmpty": ["Nothing yet. Output appears here while installing and playing.", "Noch leer. Hier erscheint die Ausgabe beim Installieren und Spielen."],
  "task.starting": ["Starting…", "Startet…"],
  "task.needsDownloads": ["{n} file needs a browser download", "{n} files need a browser download", "{n} Datei muss im Browser geladen werden", "{n} Dateien müssen im Browser geladen werden"],
  "task.gameClosed": ["Game closed (exit code {code})", "Spiel beendet (Exit-Code {code})"],
  "stage.Checking for updates": ["Checking for updates", "Suche nach Updates"],
  "stage.Up to date": ["Up to date", "Aktuell"],
  "stage.Running": ["Running", "Läuft"],
  "stage.Updating files": ["Updating files", "Dateien werden aktualisiert"],
  "stage.Checking files": ["Checking files", "Dateien werden geprüft"],
  "stage.Preparing Minecraft": ["Preparing Minecraft", "Minecraft wird vorbereitet"],
  "stage.Downloading loader libraries": ["Downloading loader libraries", "Loader-Bibliotheken werden geladen"],
  "stage.Downloading Minecraft": ["Downloading Minecraft", "Minecraft wird geladen"],
  "stage.Downloading assets": ["Downloading assets", "Spieldaten werden geladen"],
  "stage.downloadingFiles": ["Downloading {n} file", "Downloading {n} files", "{n} Datei wird geladen", "{n} Dateien werden geladen"],
  "stage.installingJava": ["Installing Java {major}", "Java {major} wird installiert"],
  "stage.downloadingLoader": ["Downloading {kind} {version}", "{kind} {version} wird geladen"],
  "stage.installingLoader": ["Installing {kind} {version} (this takes a minute the first time)", "{kind} {version} wird installiert (beim ersten Mal dauert das eine Minute)"],
  "settings.title": ["Settings", "Einstellungen"],
  "settings.hubs": ["Hubs", "Hubs"],
  "settings.hubsHint": ["A hub is a link to a list of projects, usually from a friend.", "Ein Hub ist ein Link zu einer Liste von Projekten, meist von einem Freund."],
  "settings.removeHub": ["Remove hub", "Hub entfernen"],
  "settings.addHub": ["Add hub", "Hub hinzufügen"],
  "settings.defaults": ["Defaults", "Standard"],
  "settings.memory": ["Memory for new projects: {gb} GB", "Arbeitsspeicher für neue Projekte: {gb} GB"],
  "settings.notLoaded": ["Couldn't read the settings: {error}", "Die Einstellungen konnten nicht gelesen werden: {error}"],
  "settings.notSaved": ["Couldn't save the settings, so they stay as they were: {error}", "Die Einstellungen konnten nicht gespeichert werden und bleiben, wie sie waren: {error}"],
  "settings.showAdvanced": ["Show advanced", "Erweitert anzeigen"],
  "settings.hideAdvanced": ["Hide advanced", "Erweitert ausblenden"],
  "settings.jvmArgs": ["Java arguments for every project", "Java-Argumente für alle Projekte"],
  "settings.msClient": ["Microsoft app client id", "Client-ID der Microsoft-App"],
  "settings.builtIn": ["Built-in", "Eingebaut"],
  "settings.msClientHint": ["Only needed if this build has no Microsoft sign-in.", "Nur nötig, wenn dieser Build keine Microsoft-Anmeldung hat."],
  "settings.done": ["Done", "Fertig"],
  "updates.title": ["Updates", "Updates"],
  "updates.auto": ["Check for updates automatically", "Automatisch nach Updates suchen"],
  "updates.check": ["Check for updates", "Nach Updates suchen"],
  "updates.checking": ["Checking…", "Wird gesucht…"],
  "updates.none": ["EasyLauncher {version} is the latest version.", "EasyLauncher {version} ist die neueste Version."],
  "updates.available": ["EasyLauncher {version} is available.", "EasyLauncher {version} ist verfügbar."],
  "updates.install": ["Install and restart", "Installieren und neu starten"],
  "updates.installQuits": ["Install (EasyLauncher quits)", "Installieren (EasyLauncher wird beendet)"],
  "updates.downloading": ["Downloading the update… {pct}", "Update wird geladen… {pct}"],
  "updates.downloadingNoSize": ["Downloading the update…", "Update wird geladen…"],
  "updates.installing": ["Installing…", "Wird installiert…"],
  "updates.restarting": ["Restarting…", "Startet neu…"],
  "updates.installed": ["Version {version} is installed. Quit and reopen EasyLauncher to use it.", "Version {version} ist installiert. Beende EasyLauncher und öffne es neu, um sie zu nutzen."],
  "updates.restart": ["Restart now", "Jetzt neu starten"],
  "updates.failed": ["The update didn't work: {error}", "Das Update hat nicht geklappt: {error}"],
  "updates.offline": ["Can't reach the update server. Check your internet and try again.", "Der Update-Server ist nicht erreichbar. Prüf deine Internetverbindung und versuch es noch mal."],
  "updates.retry": ["Try again", "Erneut versuchen"],
  "updates.unavailable": ["Updates are not available in this build.", "Updates sind in diesem Build nicht verfügbar."],
  "updates.current": ["You have version {version}.", "Du hast Version {version}."],
  "updates.later": ["Later", "Später"],
  "updates.inUse": ["Close the game and wait for installs to finish, then update.", "Schließ das Spiel und warte, bis Installationen fertig sind, dann aktualisiere."],
  "updates.busyUpdating": ["EasyLauncher is installing an update. Try again after it restarts.", "EasyLauncher installiert gerade ein Update. Versuch es nach dem Neustart noch einmal."],
  "updates.view": ["View", "Ansehen"],
  "updates.banner": ["EasyLauncher {version} is ready to install.", "EasyLauncher {version} ist bereit zur Installation."],
  "about.title": ["About", "Über"],
  "about.version": ["Version {version}", "Version {version}"],
  "about.madeBy": ["Made by Sakros", "Gemacht von Sakros"],
  "about.license": ["Released under the MIT license.", "Veröffentlicht unter der MIT-Lizenz."],
  "about.source": ["Source code on GitHub", "Quellcode auf GitHub"],
  "about.support": ["Support", "Unterstützen"],
  "about.unofficial": ["EasyLauncher is unofficial and not affiliated with Mojang or Microsoft. Minecraft is a trademark of Mojang Studios.", "EasyLauncher ist inoffiziell und gehört nicht zu Mojang oder Microsoft. Minecraft ist eine Marke von Mojang Studios."],
  "about.privacy": ["Privacy", "Datenschutz"],
  "about.privacyText": ["EasyLauncher has no account of its own, no analytics and no ads. It only connects to these places:", "EasyLauncher hat kein eigenes Konto, keine Analyse und keine Werbung. Es verbindet sich nur mit diesen Stellen:"],
  "about.privacyHubs": ["The hub and pack links you add, the file links in those packs, and the image links in them.", "Die Hub- und Pack-Links, die du hinzufügst, die Datei-Links in diesen Packs und die Bildlinks darin."],
  "about.notices": ["Third-party licenses", "Lizenzen von Drittanbietern"],
  "about.showNotices": ["Show third-party licenses", "Lizenzen von Drittanbietern anzeigen"],
  "about.hideNotices": ["Hide third-party licenses", "Lizenzen von Drittanbietern ausblenden"],
  "about.noticesMissing": ["The license list isn't part of this build.", "Die Lizenzliste ist nicht Teil dieses Builds."],
  "about.close": ["Close", "Schließen"],
  "accounts.title": ["Accounts", "Konten"],
  "accounts.microsoft": ["Microsoft", "Microsoft"],
  "accounts.offline": ["Offline (singleplayer and offline servers only)", "Offline (nur Einzelspieler und Offline-Server)"],
  "accounts.active": ["Active", "Aktiv"],
  "accounts.use": ["Use", "Verwenden"],
  "accounts.remove": ["Remove", "Entfernen"],
  "accounts.removeName": ["Remove {name}", "{name} entfernen"],
  "accounts.enterCode": ["On the page that just opened, enter this code and sign in with the Microsoft account you play Minecraft with:", "Gib auf der gerade geöffneten Seite diesen Code ein und melde dich mit dem Microsoft-Konto an, mit dem du Minecraft spielst:"],
  "accounts.copyCode": ["Copy code", "Code kopieren"],
  "accounts.openAgain": ["Open page again", "Seite erneut öffnen"],
  "accounts.waiting": ["Waiting for you to finish…", "Warte, bis du fertig bist…"],
  "accounts.signIn": ["Sign in with Microsoft", "Mit Microsoft anmelden"],
  "accounts.noMicrosoft": ["Microsoft sign-in isn't set up in this build yet. Offline players work for testing.", "Die Microsoft-Anmeldung ist in diesem Build noch nicht eingerichtet. Offline-Spieler gehen zum Testen."],
  "accounts.offlineName": ["Offline player name", "Name des Offline-Spielers"],
  "accounts.addOffline": ["Add offline", "Offline hinzufügen"],
  "accounts.expired": ["The code expired. Try again.", "Der Code ist abgelaufen. Versuch es noch einmal."],
  "accounts.done": ["Done", "Fertig"],
  "downloads.label": ["Downloads needed", "Downloads nötig"],
  "downloads.title": ["{n} file to download", "{n} files to download", "{n} Datei zum Herunterladen", "{n} Dateien zum Herunterladen"],
  "downloads.lead": ["The makers of these only allow downloads from their own website. Press Open: your browser downloads the file by itself after a few seconds. You can close each tab once its download is done. EasyLauncher finds the files in your Downloads folder on its own.", "Die Macher dieser Dateien erlauben Downloads nur über ihre eigene Website. Drück auf Öffnen: Dein Browser lädt die Datei nach ein paar Sekunden von selbst. Jeden Tab kannst du schließen, sobald sein Download fertig ist. EasyLauncher findet die Dateien in deinem Download-Ordner von selbst."],
  "downloads.found": ["{found} of {total} found", "{found} von {total} gefunden"],
  "downloads.foundOne": ["Found", "Gefunden"],
  "downloads.open": ["Open", "Öffnen"],
  "downloads.openAgain": ["Open again", "Erneut öffnen"],
  "downloads.chooseTitle": ["Choose the downloaded files", "Heruntergeladene Dateien auswählen"],
  "downloads.wrongFiles": ["Those aren't the files this pack needs.", "Das sind nicht die Dateien, die dieses Pack braucht."],
  "downloads.cancel": ["Cancel", "Abbrechen"],
  "downloads.choose": ["Choose files…", "Dateien auswählen…"],
  "downloads.openBatch": ["Open {count} in browser", "{count} im Browser öffnen"],
  "downloads.openBatchOf": ["Open {count} of {total} in browser", "{count} von {total} im Browser öffnen"],
  "downloads.waiting": ["Waiting for downloads…", "Warte auf Downloads…"],
} as const satisfies Record<string, Row>;

export type Key = keyof typeof M;
const en = {} as Record<Key, Entry>;
const de = {} as Record<Key, Entry>;
for (const [k, r] of Object.entries(M) as [Key, Row][]) {
  en[k] = r.length === 2 ? r[0] : { one: r[0], other: r[1] };
  de[k] = r.length === 2 ? r[1] : { one: r[2], other: r[3] };
}
export const dictionaries = { en, de } as Record<"en" | "de", Record<Key, Entry>>;

const formats = new Map<number | undefined, Intl.NumberFormat>();
const plurals = { en: new Intl.PluralRules("en"), de: new Intl.PluralRules("de") };
const canonical = (tag?: string | null) => {
  try { return tag ? Intl.getCanonicalLocales(tag.replace(/_/g, "-"))[0] : undefined; } catch { return undefined; }
};

export type NumberSymbols = { decimal: string; group: string };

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

export function t(key: Key, params: Record<string, string | number> = {}): string {
  const { lang } = region;
  let entry = dictionaries[lang][key] ?? en[key];
  if (typeof entry !== "string") entry = plurals[lang].select(Number(params.n ?? params.count ?? 0)) === "one" ? entry.one : entry.other;
  return entry.replace(/\{(\w+)\}/g, (m, name) => (name in params ? (typeof params[name] === "number" ? num(params[name]) : String(params[name])) : m));
}

export function num(n: number, digits?: number): string {
  const { locale, own } = region;
  let f = formats.get(digits);
  if (!f) formats.set(digits, (f = new Intl.NumberFormat(locale, digits === undefined ? {} : { minimumFractionDigits: digits, maximumFractionDigits: digits })));
  if (!own) return f.format(n);
  return f.formatToParts(n).map((p) => (p.type === "decimal" ? own.decimal : p.type === "group" ? own.group : p.value)).join("");
}

export const gb = (mb: number) => num(mb / 1024, 1);
export const size = (bytes: number) => (bytes >= 1e9 ? `${num(bytes / 1e9, 1)} GB` : `${num(Math.max(1, Math.round(bytes / 1e6)))} MB`);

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

export const message = (text: string) => { const k = known[text.replace(/^Error: /, "")]; return k ? t(k) : text; };

export function stage(text: string): string {
  const key = `stage.${text}` as Key;
  if (key in en) return t(key);
  for (const [re, f] of patterns) {
    const m = text.match(re);
    if (m) return f(m);
  }
  return text;
}
