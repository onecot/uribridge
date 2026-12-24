# Configuration Reference

URIBridge reads its configuration on every click — edits take effect immediately without rebuilding or restarting anything:

- **macOS / Unix:** `~/.config/uribridge/config.json`
- **Windows:** `%APPDATA%\uribridge\config.json` (falls back to reading `%USERPROFILE%\.config\uribridge\config.json` if the `%APPDATA%` file does not exist)

## Top-Level Keys

| Key | Type | Default | Description |
|---|---|---|---|
| `defaultBrowser` | `string` | `"Safari"` (macOS) / `"Edge"` (Windows) | Fallback browser alias, bundle ID, or `.exe` path when no rule matches (or when a matched HTTP(S) rule omits `openWith`). |
| `idleExitSeconds` | `number` | `1.5` | Seconds to wait after handling a URL on macOS before exiting to 0 MB RAM. |
| `stripParams` | `string[]` | `null` | Query parameter names to remove globally from HTTP(S) URLs. Trailing `*` matches a prefix (e.g. `"utm_*"`). |
| `rules` | `Rule[]` | `[]` | Ordered list of routing rules. The first matching enabled rule wins. |

## Rule Schema

```json
{
  "name": "Zotero PDF bridge",
  "enabled": true,
  "match": {
    "host": "www.zotero.org",
    "pathPrefix": "/open",
    "fragmentScheme": "zotero"
  },
  "rewrite": {
    "extractFragment": true
  },
  "openWith": "Zotero",
  "openInBackground": false
}
```

### Rule Fields

- `name` *(optional)*: Human-readable label displayed in `uribridge test`.
- `enabled` *(optional, default `true`)*: Set to `false` to temporarily disable a rule.
- `match` *(optional)*: All specified criteria must match (logical AND):
  - `host` / `hosts`: Exact hostname or `*` glob pattern (case-insensitive). `*.example.com` matches subdomains (including nested subdomains) and excludes the apex `example.com`.
  - `pathPrefix`: Matches the exact path or a slash-delimited child (`/docs` matches `/docs` and `/docs/a`, not `/docsite`).
  - `pathRegex`: Regular expression tested against the URL path.
  - `urlRegex`: Regular expression tested against the full raw URL.
  - `scheme`: Exact URL scheme (case-insensitive), e.g. `"https"`.
  - `fragmentScheme`: Requires the raw fragment after `#` to start with `<scheme>://` (case-insensitive). Required whenever `rewrite.extractFragment` is `true`.
  - `sourceApp` / `sourceApps`: Matches the sending app's bundle ID, Windows process name, or friendly alias (e.g. `"Slack"`, `"com.tinyspeck.slackmacgap"`).
- `rewrite` *(optional)*: Applied in order before opening:
  1. `extractFragment` (`bool`): Splits the raw URL on the first `#` and uses the fragment verbatim (preserving `%20`, `%23`, `%28`, `%29`). Only executes when `match.fragmentScheme` is set and matched.
  2. `replace` (`{ "regex": "...", "with": "..." }`): Regex replacement on the current URL string (supports `$1`, `$2` capture references).
  3. `stripParams` (`string[]`): Removes matching query parameter names (supports `*` suffix wildcard and percent-decoded parameter names) while preserving other query parameters and fragments.
- `openWith` *(optional)*: Friendly app alias, macOS bundle ID, or Windows `.exe` path/name.
  - If omitted on a custom URI scheme (e.g. `zoommtg://`, `vscode://`, `obsidian://`), the OS opens the default app registered for that scheme.
  - If omitted on an `http`/`https` URL, URIBridge falls back to `defaultBrowser` to avoid a launch loop.
- `openInBackground` *(optional, default `false`)*: Opens the target app without bringing it to the foreground.

## Built-in App Aliases

Case-insensitive aliases accepted in `defaultBrowser`, `openWith`, and `sourceApp`:

- **Browsers:** `Safari`, `Chrome` / `Google Chrome`, `Dia`, `Arc`, `Firefox`, `Brave`, `Edge` / `Microsoft Edge`, `Orion`, `Zen`, `Vivaldi`, `Opera`, plus Windows-only `Chromium` and `LibreWolf`
- **Apps:** `Zotero`, `Obsidian`, `Slack`, `Mail`, `Linear`, `Notion`, `VS Code` / `Visual Studio Code`, `Zoom`

On macOS, any other string is treated as a bundle identifier (e.g. `com.apple.Safari`, `org.zotero.zotero`).
On Windows, URIBridge resolves aliases and macOS bundle IDs via the Windows Registry (`App Paths`) and standard install locations, and also accepts direct `.exe` paths (e.g. `C:\Program Files\Mozilla Firefox\firefox.exe`).

## CLI Reference

```sh
uribridge test <url> [--source <app>] [--config <path>] [--json]
uribridge browser [<name-or-bundle-id>] [--config <path>]
uribridge validate [--config <path>]
uribridge init [--force] [--config <path>]
uribridge version | help
```

Windows-only commands:

```powershell
uribridge register [--no-open-settings]
uribridge unregister
uribridge status [--config <path>]
```

- `browser` and `init` write atomically via a temporary file + `rename`.
- `validate` checks JSON syntax, regular expressions, `extractFragment` safety guards, and non-negative timeouts.

## Legacy v1 Config Compatibility

Flat v1 deep-link rules remain supported without migration:

```json
{
  "host": "www.zotero.org",
  "pathPrefix": "/open",
  "allowedScheme": "zotero",
  "targetBundleId": "org.zotero.zotero"
}
```
