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
  A zero-idle-RAM, native Swift URL router for macOS. Set URIBridge as your default browser to route links to different browsers or native apps using a simple JSON config.
</p>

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

### Homebrew (recommended)

```sh
brew install --cask --no-quarantine onecot/tap/uribridge
```

### From source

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

Both Homebrew and `make install` add the `uribridge` CLI to your `PATH` (running `uribridge` with no arguments in a terminal prints help and current status):

```sh
uribridge test 'https://app.company.com/?utm_source=email'   # dry-run routing
uribridge browser                                            # print current fallback browser
uribridge browser Helium                                     # set by built-in alias (Safari, Chrome, Dia, Arc, Helium...)
uribridge browser com.apple.Safari                           # or by macOS bundle ID
uribridge validate                                           # validate config.json
uribridge init                                               # create starter config
```

To find the bundle ID of any app not in the [built-in alias list](docs/configuration.md#built-in-app-aliases):

```sh
mdls -name kMDItemCFBundleIdentifier /Applications/SomeBrowser.app
```

## Documentation

- [Configuration Reference](docs/configuration.md) — full rule schema, matchers, rewrites, app aliases, and CLI options
- [Examples](examples/) — ready-to-use configs (work/personal, tracking cleaner, Zotero/Obsidian deep-link bridge)
- [Architecture & Security](docs/architecture.md) — cold-start handling, idle exit, and security guarantees

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

## License

[MIT](LICENSE)
