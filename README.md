# EasyLauncher

A small launcher you hand to friends. They install it, see your projects, press
**Play**. When you change the modpack, they get the update on their next Play, and
their keybinds, map data, options and config tweaks stay where they were.

- **Platforms:** macOS 11 or newer and Windows 10/11 (Tauri 2: a small download, no Electron).
  English and German; the app follows the system language.
- **Minecraft:** vanilla (also `latest-release` / `latest-snapshot` rolling), Fabric,
  Quilt, Forge, NeoForge. Java is downloaded per version from Mojang. Microsoft and
  offline accounts. Per-project RAM, Java, JVM arguments, window size.
- **No backend.** A project is a static folder (`pack.json` + `files/`), a hub is a
  `hub.json` listing projects. Host it anywhere.
- **Other games** are planned through a generic "files into a folder" adapter
  (see [docs/DESIGN.md](docs/DESIGN.md)).

## Layout

| Path | What |
| --- | --- |
| `packages/core` | Rust library: manifests, sync engine, downloads, Minecraft adapter, accounts. |
| `cli` | `ezl`, the pack author tool: `build`, `hub`, `play`, `check`. |
| `app` | The Tauri desktop app (Svelte 5 UI). |
| `docs` | [DESIGN.md](docs/DESIGN.md), [MANIFEST.md](docs/MANIFEST.md), [example-pack.toml](docs/example-pack.toml). |

## Publishing a pack

```bash
cargo run -p ezl -- build ~/path/to/instance/minecraft -c pack.toml -o site/mypack
cargo run -p ezl -- hub site --name "My Servers"
```

Upload `site/` to any static host and send the `hub.json` URL. To test locally,
`ezl play site/mypack/pack.json --offline Name` installs and starts it.

## Building the app

```bash
cd app && npm install && npx tauri dev
```

```bash
cd app && npx tauri build
```

Build-time settings (environment variables):

- `EASYLAUNCHER_MS_CLIENT_ID`: Azure app client id for Microsoft sign-in. The app
  must be registered as a public client and approved for the Minecraft API
  (https://aka.ms/mce-reviewappid). Without it, only offline accounts work.
- `EASYLAUNCHER_DEFAULT_HUB`: overrides the built-in hub (`DEFAULT_HUB` in
  `packages/core/src/library.rs`); set it to an empty string for none.

`EASYLAUNCHER_HOME` (runtime) moves the data folder, which defaults to
`~/Library/Application Support/EasyLauncher` or `%APPDATA%\EasyLauncher`.

## Updates

EasyLauncher checks [GitHub Releases](https://github.com/S4kr0s/EasyLauncher/releases) for a new version
when it starts, and when you press **Check for updates** in Settings. Turn the start-up check off with
**Check for updates automatically**. Updates are signed; the app refuses one whose signature doesn't match.
On Windows the installer closes EasyLauncher while it runs.

## Privacy

EasyLauncher has no account of its own, no server, no analytics and no ads. It connects only to:

- `s4kr0s.github.io`: the default hub
- `piston-meta.mojang.com`: Minecraft versions
- `launchermeta.mojang.com`: Minecraft versions
- `piston-data.mojang.com`: Minecraft and Java files
- `libraries.minecraft.net`: Minecraft libraries
- `resources.download.minecraft.net`: Minecraft assets
- `meta.fabricmc.net`: Fabric loader
- `meta.quiltmc.org`: Quilt loader
- `maven.fabricmc.net`: Fabric and Quilt libraries
- `maven.quiltmc.org`: Quilt libraries
- `maven.minecraftforge.net`: Forge loader
- `files.minecraftforge.net`: Forge versions
- `maven.creeperhost.net`: Forge libraries, when Forge's installer picks this mirror
- `sessionserver.mojang.com`: looked up (DNS only) by Forge's installer
- `authserver.mojang.com`: looked up (DNS only) by Forge's installer
- `maven.neoforged.net`: NeoForge loader
- `api.modrinth.com`: mod files from Modrinth
- `www.curseforge.com`: download pages, opened in your browser
- `login.microsoftonline.com`: Microsoft sign-in
- `www.microsoft.com`: the sign-in code page, opened in your browser
- `user.auth.xboxlive.com`: Xbox sign-in for Minecraft
- `xsts.auth.xboxlive.com`: Xbox sign-in for Minecraft
- `api.minecraftservices.com`: your Minecraft profile
- `github.com`: update checks
- `release-assets.githubusercontent.com`: update downloads
- the hub and pack links you add, the file links in those packs, and the image links in them.

Microsoft sign-in tokens stay in the data folder on your computer.

On Windows, the installer downloads Microsoft's WebView2 runtime from `go.microsoft.com` (which
hands the download to `msedge.sf.dl.delivery.mp.microsoft.com`; Microsoft's bootstrapper also asks
`msedge.api.cdp.microsoft.com` which runtime to fetch) if your computer doesn't have it yet
(Windows 10 and 11 usually do).

## License

MIT, see [LICENSE](LICENSE). Third-party licenses are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)
and in the app's About window.

EasyLauncher is unofficial and not affiliated with Mojang or Microsoft. Minecraft is a trademark of Mojang Studios.
