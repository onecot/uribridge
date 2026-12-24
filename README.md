# URIBridge

[![CI](https://github.com/onecot/uribridge/actions/workflows/ci.yml/badge.svg)](https://github.com/onecot/uribridge/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/onecot/uribridge)](https://github.com/onecot/uribridge/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

A zero-idle-RAM, native Swift URL router for macOS. Set URIBridge as your default browser to route links to different browsers or native apps using a simple JSON config.

## Why URIBridge?

- **0 MB idle RAM** — launches on click, routes the URL, and exits automatically after ~1.5s.
- **No dropped first click** — registers `kAEGetURL` before launch completes, so cold-start clicks work reliably without a background daemon.
- **Tiny & dependency-free** — ~230 KB native Swift/AppKit binary with zero runtime dependencies and no menu bar clutter.
- **Declarative JSON** — route by domain, wildcard, path, regex, or source app; strip tracking params (`utm_*`); rewrite URLs or safely bridge custom deep-link schemes.

| | URIBridge | Finicky | Velja |
|---|---|---|---|
| Idle footprint | **0 MB** (exits when idle) | Persistent background app | Persistent background app |
| Runtime | Native Swift / AppKit | JS runtime | Native Swift |
| Config | JSON (`~/.config/uribridge/config.json`) | JavaScript | GUI |

## Install

### From source (recommended)

```sh
git clone https://github.com/onecot/uribridge.git
cd uribridge
make install
```

### From GitHub Releases

Download `URIBridge.app` from [Releases](https://github.com/onecot/uribridge/releases), move it to `/Applications`, and run:

```sh
xattr -dr com.apple.quarantine /Applications/URIBridge.app
```

Then open **System Settings → Desktop & Dock → Default web browser** and choose **URIBridge**.

## Quick Start

Create `~/.config/uribridge/config.json` (or run `uribridge init`):

```json
{
  "defaultBrowser": "Safari",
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

`make install` symlinks `~/.local/bin/uribridge` to the app binary:

```sh
uribridge test 'https://app.company.com/?utm_source=email'   # dry-run routing
uribridge browser Dia                                        # change fallback browser
uribridge validate                                           # validate config.json
uribridge init                                               # create starter config
```

## Documentation

- [Configuration Reference](docs/configuration.md) — full rule schema, matchers, rewrites, app aliases, and CLI options
- [Examples](examples/) — ready-to-use configs (work/personal, tracking cleaner, Zotero/Obsidian deep-link bridge)
- [Architecture & Security](docs/architecture.md) — cold-start handling, idle exit, and security guarantees

## License

[MIT](LICENSE)
