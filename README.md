<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/icon-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="assets/icon-light.png">
    <img src="assets/icon-light.png" alt="URIBridge icon" width="96" height="96">
  </picture>
</p>

<h1 align="center">URIBridge</h1>

<p align="center">
  <a href="https://github.com/onecot/uribridge/actions/workflows/ci.yml"><img src="https://github.com/onecot/uribridge/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/onecot/uribridge/releases"><img src="https://img.shields.io/github/v/release/onecot/uribridge" alt="Release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="License: MIT"></a>
</p>

<p align="center">
  A zero-idle-RAM, native Rust URL router for macOS and Windows. Set URIBridge as your default browser to route links to different browsers or native apps using a simple JSON config.
</p>

## Why URIBridge?

- **0 MB idle RAM** — launches on click, routes the URL, and exits automatically (no background daemon).
- **Cross-platform native Rust** — single codebase targeting both macOS (`URIBridge.app` via AppKit/Apple Events) and Windows (`uribridge.exe` + silent `uribridge-handler.exe` via per-user HKCU URL registration).
- **No dropped first click** — registers `kAEGetURL` before launch completes on macOS, and uses a zero-console subsystem handler on Windows.
- **Declarative JSON** — route by domain, wildcard, path, regex, or source app; strip tracking params (`utm_*`); rewrite URLs or safely bridge custom deep-link schemes.

| | URIBridge | Finicky | Velja |
|---|---|---|---|
| Platforms | **macOS & Windows** | macOS | macOS |
| Idle footprint | **0 MB** (exits when idle) | Persistent background app | Persistent background app |
| Runtime | Native Rust | JS runtime | Native Swift |
| Config | JSON (`~/.config/uribridge/config.json` / `%APPDATA%\uribridge\config.json`) | JavaScript | GUI |

## Install

Requires [Rust](https://rustup.rs/) (stable toolchain).

### macOS

```sh
git clone https://github.com/onecot/uribridge.git
cd uribridge
make install
```

Then open **System Settings → Desktop & Dock → Default web browser** and choose **URIBridge**.

### Windows

```powershell
git clone https://github.com/onecot/uribridge.git
cd uribridge
.\scripts\install.ps1
```

`install.ps1` builds `uribridge.exe` and `uribridge-handler.exe`, installs them to `%LOCALAPPDATA%\URIBridge`, adds that folder to your User `PATH`, initializes `%APPDATA%\uribridge\config.json`, registers URIBridge under `HKCU` (`uribridge register`), and opens **Windows Settings → Default apps** so you can select **URIBridge** for `http` and `https`.

## Quick Start

Create a config with `uribridge init`:
- **macOS:** `~/.config/uribridge/config.json`
- **Windows:** `%APPDATA%\uribridge\config.json` (also reads `%USERPROFILE%\.config\uribridge\config.json` as a fallback)

```json
{
  "defaultBrowser": "Edge",
  "stripParams": ["utm_*", "fbclid", "gclid"],
  "rules": [
    {
      "name": "Work links in Chrome",
      "match": { "hosts": ["*.company.com", "linear.app"] },
      "openWith": "Chrome"
    },
    {
      "name": "Links from Slack",
      "match": { "sourceApp": "Slack" },
      "openWith": "Chrome"
    }
  ]
}
```

## CLI

```sh
uribridge test 'https://app.company.com/?utm_source=email'   # dry-run routing
uribridge test 'https://app.company.com/' --json             # JSON output
uribridge browser Firefox                                    # change fallback browser
uribridge validate                                           # validate config.json
uribridge init                                               # create starter config
```

Windows-specific commands:

```powershell
uribridge register [--no-open-settings]   # register HKCU HTTP/HTTPS handler
uribridge unregister                      # remove HKCU registration
uribridge status                          # show registration & default browser state
```

## Documentation

- [Configuration Reference](docs/configuration.md) — full rule schema, matchers, rewrites, app aliases, and CLI options
- [Examples](examples/) — ready-to-use configs (work/personal, tracking cleaner, Zotero/Obsidian deep-link bridge)
- [Architecture & Security](docs/architecture.md) — cold-start handling, Windows/macOS dispatch, and security guarantees

## License

[MIT](LICENSE)
