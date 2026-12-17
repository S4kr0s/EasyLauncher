# Changelog

All notable changes to EasyLauncher. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [Semantic Versioning](https://semver.org/).

## [1.1.0] - 2026-12-17

### Changed
- Updated the app icon to the EasyApps duotone style across macOS, Windows, and the About window.
- Streamed verified installs, batched game output, hardened launcher state, and eliminated production `.unwrap()`/`.expect()` traps across the Rust and Svelte codebase.

## [1.0.0]

### Added

- In-app updates: EasyLauncher checks GitHub Releases for a new version on start (can be turned off in
  Settings → Updates) and from **Check for updates**. Updates are signed and verified before they install.
  Installing waits until no game or install is running.
- About window with version, credits, license, privacy list and third-party licenses.
- German UI. The app follows the system language (German for German systems, English otherwise); numbers
  follow the system's format.
- `THIRD_PARTY_NOTICES.md`, generated from the Rust and npm dependencies and shown in About.
- CHANGELOG, SECURITY, CONTRIBUTING, issue templates and Dependabot.

### Changed

- The macOS bundle identifier is now `de.sakros.EasyLauncher` (was `dev.sakros.easylauncher`). Your data
  folder does not depend on it, so projects, accounts and settings stay. macOS treats 1.0.0 as a new app,
  so delete the old 0.1.0 copy from Applications after installing.
- Requires macOS 11 or newer.
- One version for everything: the Cargo workspace sets it; the app, `ezl` and the UI read it from there.

## [0.1.0] - 2026-11-20

First release: core sync engine, the `ezl` pack tool and the desktop app for macOS and Windows.

[1.0.0]: https://github.com/S4kr0s/EasyLauncher/compare/v0.1.0...v1.0.0
[0.1.0]: https://github.com/S4kr0s/EasyLauncher/releases/tag/v0.1.0
