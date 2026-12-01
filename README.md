![EasyLauncher](docs/images/banner.jpg)

# EasyLauncher

A small Minecraft modpack launcher you hand to friends.

Running a modded server for friends usually means sending zip files around, chasing people to update one mod, and accidentally wiping their keybinds or map data. With EasyLauncher, they install the app once, see your projects, and press **Play**. When you change the pack, they get the update on their next launch, while their keybinds, saves, maps and config tweaks stay where they were.

![EasyLauncher overview showing a hub of three projects with Create Survival selected](docs/images/1-overview.jpg)

## Features

- **One-click install and updates.** Friends press **Install & Play**; pack updates download automatically before launch.
- **Keeps player settings safe.** Config tweaks, `options.txt` keybinds, singleplayer worlds and map data survive every update; a pack-managed file you edited is backed up before it is replaced.
- **Optional mods with toggles.** Pack authors can mark mods like shaders or minimaps as optional so each player picks what they want.
- **Minecraft loaders and Java included.** Supports vanilla (including rolling `latest-release` and `latest-snapshot`), Fabric, Quilt, Forge and NeoForge, and downloads the right Java runtime from Mojang automatically.
- **Per-project options.** Tune memory, Java executable, extra JVM arguments, window size and server auto-join per pack.
- **Multiple projects in one hub.** Switch between different servers or seasons, each with its own server list, changelog and isolated game folder.
- **No backend required.** A project is a static folder (`pack.json` + `files/`) and a hub is a `hub.json` file you can host anywhere.
- **English and German.** Follows your system language automatically.

![Mods tab with toggles for optional mods like Iris Shaders and Xaeros World Map](docs/images/2-mods.jpg)
*Optional mods: each player picks what they want.*

![Options tab showing memory slider, Java selection and extra JVM arguments](docs/images/3-options.jpg)
*Per-project options for memory, Java and JVM arguments.*

![Skyblock Season 3 project on Fabric with its own server list and changelog](docs/images/4-skyblock.jpg)
*Every project has its own server list, changelog and game folder.*

## Download & install

Grab the latest release from [GitHub Releases](https://github.com/S4kr0s/EasyLauncher/releases/latest).

**macOS:** download `EasyLauncher_<version>_universal.dmg`, open it and drag **EasyLauncher** into Applications. The build is signed and notarized, so it opens without Gatekeeper warnings.

**Windows:** download `EasyLauncher_<version>_x64-setup.exe` and run it. It installs for your user account without admin rights, and downloads Microsoft's WebView2 runtime if Windows doesn't have it yet. The Windows build is not code-signed yet, so SmartScreen may show "Windows protected your PC": click **More info**, then **Run anyway**.
<!-- TODO: update once Windows builds are signed -->

**First launch:**

- Add your Microsoft account, or an offline name for singleplayer and offline servers. Microsoft sign-in opens a code page in your browser.
- Paste a friend's hub link if they gave you one, pick a project and press **Install & Play**.
- No special permissions are needed. On macOS, if a pack contains browser-only mods (such as CurseForge downloads), macOS asks once whether EasyLauncher may read your **Downloads** folder, so it can pick those files up automatically.

### Requirements

- **macOS 11 (Big Sur) or newer** (one universal build for Apple Silicon and Intel), or **Windows 10 / 11** (x64). Built with Tauri 2: a small download, no Electron.
- A **Microsoft account** that owns Minecraft, or an offline name for singleplayer and offline servers.
- **No Java install needed:** EasyLauncher fetches Mojang's Java runtime for each Minecraft version.
- English and German

### Updates

EasyLauncher checks [GitHub Releases](https://github.com/S4kr0s/EasyLauncher/releases) for a new version when it starts, and whenever you press **Check for updates** in Settings. You can turn off the start-up check with **Check for updates automatically**. Updates are signed; the app refuses any update whose signature doesn't match. On Windows, the installer closes EasyLauncher while it runs.

### Uninstall

- **macOS:** quit EasyLauncher and move it to the Trash. Your instances, accounts and settings stay in `~/Library/Application Support/EasyLauncher`; delete that folder to remove them too.
- **Windows:** uninstall **EasyLauncher** in **Settings → Apps**. Your instances, accounts and settings stay in `%APPDATA%\EasyLauncher`; delete that folder to remove them too.

## Privacy

EasyLauncher has no account of its own, no backend server, no telemetry, no analytics and no ads. Microsoft sign-in tokens stay in the data folder on your computer.

<details>
<summary>Full list of hosts EasyLauncher connects to</summary>

- **Default hub & updates:** `s4kr0s.github.io` (default hub), `github.com` (update checks), `release-assets.githubusercontent.com` (update downloads).
- **Minecraft & Java:** `piston-meta.mojang.com`, `launchermeta.mojang.com` (versions), `piston-data.mojang.com` (Minecraft and Java files), `libraries.minecraft.net`, `resources.download.minecraft.net`.
- **Mod loaders:** `meta.fabricmc.net`, `meta.quiltmc.org`, `maven.fabricmc.net`, `maven.quiltmc.org`, `maven.minecraftforge.net`, `files.minecraftforge.net`, `maven.creeperhost.net` (Forge mirror), `sessionserver.mojang.com` and `authserver.mojang.com` (DNS lookup only by Forge's installer), `maven.neoforged.net`.
- **Mods:** `api.modrinth.com` (Modrinth files), `www.curseforge.com` (download pages opened in your browser).
- **Microsoft sign-in:** `login.microsoftonline.com`, `www.microsoft.com` (sign-in code page in your browser), `user.auth.xboxlive.com`, `xsts.auth.xboxlive.com`, `api.minecraftservices.com`.
- **Windows installer (WebView2, only if missing):** `go.microsoft.com`, `msedge.sf.dl.delivery.mp.microsoft.com`, `msedge.api.cdp.microsoft.com`.
- **Your hubs:** the hub and pack links you add, plus the file and image links in those packs.

</details>

## FAQ

**Why does a pack ask me to download some mods in my browser?**
Some mod authors (mostly on CurseForge) don't allow third-party launchers to download their files directly. EasyLauncher opens those download pages in your browser and watches your Downloads folder for files matching the exact size and SHA-1 hash — or you can pick them manually with **Choose files…**. Once found, they stay cached.

**Will a pack update wipe my keybinds, worlds or map data?**
No. Singleplayer worlds, screenshots, map data and your edits to `config` files are never overwritten, and `options.txt` is merged key by key. If a `managed` file you edited has to be replaced, EasyLauncher backs up your copy to `<instance>/.easylauncher/backup/<timestamp>/` first.

**Where are my instances stored?**
In `~/Library/Application Support/EasyLauncher` on macOS or `%APPDATA%\EasyLauncher` on Windows (or click **Open game folder** in a project's **Options** tab). You can move the whole folder with the `EASYLAUNCHER_HOME` environment variable.

**Can I still play if the hub or pack host is offline?**
Yes. Once a project is installed, EasyLauncher lets you launch the installed version even when it can't reach the hub.

## Hosting your own hub

A pack is a static folder (`pack.json` + optional `files/`) and a hub is a `hub.json` file. Use the bundled `ezl` CLI to build both from a local Minecraft instance, then upload `site/` to any static host:

```bash
cargo run -p ezl -- build ~/path/to/instance/minecraft -c pack.toml -o site/mypack
cargo run -p ezl -- hub site --name "My Servers"
```

To test a pack locally without a web server, run `ezl play site/mypack/pack.json --offline Name`. See [docs/MANIFEST.md](docs/MANIFEST.md), [docs/example-pack.toml](docs/example-pack.toml) and [docs/DESIGN.md](docs/DESIGN.md) for the pack format, sync policies and planned support for other games.

## Build from source

You need Rust (stable) and Node 22.

| Path | What |
| --- | --- |
| `packages/core` | Rust library: manifests, sync engine, downloads, Minecraft adapter, accounts. |
| `cli` | `ezl`, the pack author tool (`build`, `hub`, `play`, `check`). |
| `app` | The Tauri 2 desktop app (Svelte 5 UI). |
| `docs` | [DESIGN.md](docs/DESIGN.md), [MANIFEST.md](docs/MANIFEST.md), [example-pack.toml](docs/example-pack.toml). |

```bash
cd app && npm install && npx tauri dev   # run the app
npx tauri build                          # production build (from app/)
npm test && npx svelte-check             # UI tests (from app/)
cargo test -p easylauncher-core -p ezl   # Rust tests (from the repo root)
```

Optional environment variables:

- `EASYLAUNCHER_MS_CLIENT_ID` (build time): the Azure app client id for Microsoft sign-in (a public client approved for the Minecraft API at https://aka.ms/mce-reviewappid). Without it, the build can only use offline accounts, unless you enter a client id in **Settings → Show advanced → Microsoft app client id**.
- `EASYLAUNCHER_DEFAULT_HUB` (build time): overrides the built-in hub (`DEFAULT_HUB` in `packages/core/src/library.rs`); set it to an empty string for none.
- `EASYLAUNCHER_HOME` (runtime): moves the data folder.

Release and updater signing are described in [docs/SIGNING.md](docs/SIGNING.md).

## Contributing

Bug reports, ideas and pull requests are welcome. Open an [issue](https://github.com/S4kr0s/EasyLauncher/issues) or read [CONTRIBUTING.md](CONTRIBUTING.md) first. For security issues see [SECURITY.md](SECURITY.md). New network hosts go into `app/src/lib/contacts.ts` and the Privacy section above; UI text goes through `app/src/lib/i18n.ts` in English and German. Tests check both.

## Credits & license

Made by **Sakros** ([sakros.de](https://sakros.de)).

<!-- Support: add GitHub Sponsors and Ko-fi links here once they exist. -->

Released under the **MIT** license, see [LICENSE](LICENSE). Third-party licenses are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and in the app's About window.

EasyLauncher is unofficial and not affiliated with Mojang or Microsoft. Minecraft is a trademark of Mojang Studios.

---

Part of the **Easy apps** by Sakros: [EasyMove](https://github.com/S4kr0s/EasyMove) · [EasyVolume](https://github.com/S4kr0s/EasyVolume) · [EasyDisplaySwitcher](https://github.com/S4kr0s/EasyDisplaySwitcher) · [EasyVirtualAudio](https://github.com/S4kr0s/EasyVirtualAudio) · [EasyMacDSP](https://github.com/S4kr0s/EasyMacDSP) · [EasyUnquarantine](https://github.com/S4kr0s/EasyUnquarantine) · [EasyLauncher](https://github.com/S4kr0s/EasyLauncher) · [EasyKit](https://github.com/S4kr0s/EasyKit)
