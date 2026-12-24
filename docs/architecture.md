# Architecture & Security

## How It Works

### macOS

```
Link click (http/https)
  │
  ▼
macOS LaunchServices ──▶ cold-starts URIBridge.app (LSUIElement)
  │                       sends Apple Event kAEGetURL (+ sender PID)
  ▼
URIBridge evaluates ~/.config/uribridge/config.json
  ├── Matched rule ──▶ optional rewrite ──▶ NSWorkspace.open([url], withApplicationAt: target)
  └── No match     ──▶ optional stripParams ──▶ defaultBrowser (fallback: Safari)
  │
  ▼
Idle timer (default 1.5s) ──▶ NSApp.terminate(nil) ──▶ 0 MB RAM
```

### Windows

```
Link click (http/https)
  │
  ▼
Windows Shell (HKCU URIBridgeURL ProgID) ──▶ spawns uribridge-handler.exe (windows_subsystem)
  │                                           detects foreground process for sourceApp
  ▼
URIBridge evaluates %APPDATA%\uribridge\config.json
  ├── Matched rule ──▶ optional rewrite ──▶ target .exe or ShellExecuteW (custom scheme)
  └── No match     ──▶ optional stripParams ──▶ defaultBrowser (fallback: Edge)
  │
  ▼
Process exits immediately ──▶ 0 MB RAM
```

### Key Design Choices

1. **Zero dropped cold-start clicks (macOS):** `URIBridgeAppDelegate` registers the `kInternetEventClass` / `kAEGetURL` Apple Event handler inside `applicationWillFinishLaunching`, before AppKit completes launch. A 0.5-second deduplication window prevents double delivery if both `kAEGetURL` and `application:openURLs:` fire for the same click.
2. **Invisible execution:** On macOS, `Info.plist` sets `LSUIElement = true` and `macos.rs` sets `NSApplicationActivationPolicyProhibited`. On Windows, `uribridge-handler.exe` uses `#![windows_subsystem = "windows"]` so no console window ever flashes.
3. **Zero idle footprint:** No Login Item, Windows Service, or background daemon is needed. Both OSes invoke URIBridge on demand and it exits immediately (Windows) or after `idleExitSeconds` (macOS).
4. **Percent-encoding preservation:** When `extractFragment` is enabled, URIBridge splits the raw URL string on the first `#` rather than round-tripping the fragment through a URL parser, keeping `%20`, `%23`, `%28`, and `%29` intact for apps like Obsidian and Zotero.

## Security & Privacy

- **Local-only:** No network requests, no telemetry, no proxying of page contents, and no Accessibility or Screen Recording permissions required.
- **Allowlisted fragment extraction:** `rewrite.extractFragment` is strictly refused unless the rule also specifies `match.fragmentScheme`, preventing untrusted links from smuggling arbitrary schemes such as `file://` or `javascript:`.
- **Self-loop protection:** If `defaultBrowser` or `openWith` resolves to URIBridge itself (`dev.onecot.uribridge`, `uribridge.exe`, or `uribridge-handler.exe`), URIBridge falls back to the platform fallback browser (`Safari` on macOS, `Edge` on Windows). Matched `http`/`https` rules without `openWith` also fall back to `defaultBrowser`.
- **Trusted local policy:** Treat `config.json` as trusted local configuration since `openWith` can launch any installed application.
