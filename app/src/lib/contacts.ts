// Every host the app itself talks to. README's privacy section lists the same
// hosts; contacts.test.ts checks both against the source and against the hosts
// that loader profiles name at run time (test/fixtures/loader-profile-hosts.json).

export type Contact = { host: string; why: { en: string; de: string } };

export const CONTACTS: Contact[] = [
  { host: "s4kr0s.github.io", why: { en: "the default hub", de: "der Standard-Hub" } },
  { host: "piston-meta.mojang.com", why: { en: "Minecraft versions", de: "Minecraft-Versionen" } },
  { host: "launchermeta.mojang.com", why: { en: "Minecraft versions", de: "Minecraft-Versionen" } },
  { host: "piston-data.mojang.com", why: { en: "Minecraft and Java files", de: "Minecraft- und Java-Dateien" } },
  { host: "libraries.minecraft.net", why: { en: "Minecraft libraries", de: "Minecraft-Bibliotheken" } },
  { host: "resources.download.minecraft.net", why: { en: "Minecraft assets", de: "Minecraft-Spieldaten" } },
  { host: "meta.fabricmc.net", why: { en: "Fabric loader", de: "Fabric-Loader" } },
  { host: "meta.quiltmc.org", why: { en: "Quilt loader", de: "Quilt-Loader" } },
  { host: "maven.fabricmc.net", why: { en: "Fabric and Quilt libraries", de: "Fabric- und Quilt-Bibliotheken" } },
  { host: "maven.quiltmc.org", why: { en: "Quilt libraries", de: "Quilt-Bibliotheken" } },
  { host: "maven.minecraftforge.net", why: { en: "Forge loader", de: "Forge-Loader" } },
  { host: "files.minecraftforge.net", why: { en: "Forge versions", de: "Forge-Versionen" } },
  { host: "maven.creeperhost.net", why: { en: "Forge libraries, when Forge's installer picks this mirror", de: "Forge-Bibliotheken, wenn der Forge-Installer diesen Spiegel wählt" } },
  { host: "sessionserver.mojang.com", why: { en: "looked up (DNS only) by Forge's installer", de: "vom Forge-Installer nachgeschlagen (nur DNS)" } },
  { host: "authserver.mojang.com", why: { en: "looked up (DNS only) by Forge's installer", de: "vom Forge-Installer nachgeschlagen (nur DNS)" } },
  { host: "maven.neoforged.net", why: { en: "NeoForge loader", de: "NeoForge-Loader" } },
  { host: "api.modrinth.com", why: { en: "mod files from Modrinth", de: "Mod-Dateien von Modrinth" } },
  { host: "www.curseforge.com", why: { en: "download pages, opened in your browser", de: "Download-Seiten, im Browser geöffnet" } },
  { host: "login.microsoftonline.com", why: { en: "Microsoft sign-in", de: "Microsoft-Anmeldung" } },
  { host: "www.microsoft.com", why: { en: "the sign-in code page, opened in your browser", de: "die Seite für den Anmeldecode, im Browser geöffnet" } },
  { host: "user.auth.xboxlive.com", why: { en: "Xbox sign-in for Minecraft", de: "Xbox-Anmeldung für Minecraft" } },
  { host: "xsts.auth.xboxlive.com", why: { en: "Xbox sign-in for Minecraft", de: "Xbox-Anmeldung für Minecraft" } },
  { host: "api.minecraftservices.com", why: { en: "your Minecraft profile", de: "dein Minecraft-Profil" } },
  { host: "go.microsoft.com", why: { en: "Windows installer: the WebView2 runtime, only when it is missing", de: "Windows-Installer: die WebView2-Laufzeit, nur wenn sie fehlt" } },
  { host: "msedge.sf.dl.delivery.mp.microsoft.com", why: { en: "Windows installer: the WebView2 download", de: "Windows-Installer: der WebView2-Download" } },
  { host: "msedge.api.cdp.microsoft.com", why: { en: "Windows installer: which WebView2 runtime to download", de: "Windows-Installer: welche WebView2-Laufzeit geladen wird" } },
  { host: "github.com", why: { en: "update checks", de: "Update-Prüfung" } },
  { host: "release-assets.githubusercontent.com", why: { en: "update downloads", de: "Update-Downloads" } },
];
