# Architecture & Security

## How It Works

```
Link click (http/https)
  │
  ▼
macOS LaunchServices ──▶ cold-starts URIBridge.app (~20ms, LSUIElement)
  │                       sends Apple Event kAEGetURL (+ sender PID)
  ▼
URIBridge evaluates ~/.config/uribridge/config.json
  ├── Matched rule ──▶ optional rewrite ──▶ NSWorkspace.open([url], withApplicationAt: target)
  └── No match     ──▶ optional stripParams ──▶ defaultBrowser (fallback: Safari)
  │
  ▼
Idle timer (default 1.5s) ──▶ NSApp.terminate(nil) ──▶ 0 MB RAM
```

### Key Design Choices

1. **Zero dropped cold-start clicks:** `AppDelegate` registers the `kInternetEventClass` / `kAEGetURL` Apple Event handler inside `applicationWillFinishLaunching`, before AppKit completes launch. A 0.5-second deduplication window prevents double delivery if both `kAEGetURL` and `application(_:open:)` fire for the same click.
2. **Invisible execution:** `Info.plist` sets `LSUIElement = true` and `main.swift` sets `app.setActivationPolicy(.prohibited)`, so URIBridge never shows a Dock icon, menu bar item, or flashing window.
3. **Zero idle footprint:** No Login Item or background daemon is needed. macOS invokes URIBridge on demand via LaunchServices, and the process terminates itself after `idleExitSeconds`.
4. **Percent-encoding preservation:** When `extractFragment` is enabled, URIBridge splits the raw URL string on the first `#` rather than round-tripping the fragment through `URLComponents`, keeping `%20`, `%23`, `%28`, and `%29` intact for apps like Obsidian and Zotero.

## Security & Privacy

- **Local-only:** No network requests, no telemetry, no proxying of page contents, and no Accessibility or Screen Recording permissions required.
- **Allowlisted fragment extraction:** `rewrite.extractFragment` is strictly refused unless the rule also specifies `match.fragmentScheme`, preventing untrusted links from smuggling arbitrary schemes such as `file://` or `javascript:`.
- **Self-loop protection:** If `defaultBrowser` or `openWith` resolves to URIBridge's own bundle ID (`dev.onecot.uribridge`), URIBridge falls back to `com.apple.Safari`. Matched `http`/`https` rules without `openWith` also fall back to `defaultBrowser` instead of calling bare `NSWorkspace.shared.open`.
- **Trusted local policy:** Treat `~/.config/uribridge/config.json` as trusted local configuration since `openWith` can launch any installed application.
