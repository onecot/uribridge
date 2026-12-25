# Configuration Reference

URIBridge reads its configuration from `~/.config/uribridge/config.json` on every click — edits take effect immediately without rebuilding or restarting anything.

## Top-Level Keys

| Key | Type | Default | Description |
|---|---|---|---|
| `defaultBrowser` | `string` | `"Safari"` | Fallback browser alias or bundle ID when no rule matches (or when a matched HTTP(S) rule omits `openWith`). |
| `idleExitSeconds` | `number` | `1.5` | Seconds to wait after handling a URL before exiting to 0 MB RAM. |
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
  - `sourceApp` / `sourceApps`: Matches the sending app's bundle ID or friendly alias (e.g. `"Slack"`, `"com.tinyspeck.slackmacgap"`).
- `rewrite` *(optional)*: Applied in order before opening:
  1. `extractFragment` (`bool`): Splits the raw URL on the first `#` and uses the fragment verbatim (preserving `%20`, `%23`, `%28`, `%29`). Only executes when `match.fragmentScheme` is set and matched.
  2. `replace` (`{ "regex": "...", "with": "..." }`): Regex replacement on the current URL string.
  3. `stripParams` (`string[]`): Removes matching query parameter names (supports `*` suffix wildcard) while preserving other query parameters and fragments.
- `openWith` *(optional)*: Friendly app alias or macOS bundle ID.
  - If omitted on a custom URI scheme (e.g. `zoommtg://`), macOS opens the default app registered for that scheme.
  - If omitted on an `http`/`https` URL, URIBridge falls back to `defaultBrowser` to avoid a launch loop.
- `openInBackground` *(optional, default `false`)*: Opens the target app without bringing it to the foreground.

## Built-in App Aliases

Case-insensitive aliases accepted in `defaultBrowser`, `openWith`, and `sourceApp`:

- **Browsers:** `Safari`, `Chrome` / `Google Chrome`, `Dia`, `Arc`, `Firefox`, `Brave`, `Edge` / `Microsoft Edge`, `Orion`, `Zen`, `Vivaldi`, `Opera`, `Helium`
- **Apps:** `Zotero`, `Obsidian`, `Slack`, `Mail`, `Linear`, `Notion`, `VS Code` / `Visual Studio Code`, `Zoom`

Any other string is treated as a macOS bundle identifier (e.g. `com.apple.Safari`, `org.zotero.zotero`). If a name is neither a built-in alias nor a valid installed bundle ID, HTTP(S) links fall back to Safari.

To look up the bundle ID of any installed app:

```sh
mdls -name kMDItemCFBundleIdentifier /Applications/YourBrowser.app
```

## CLI Reference

```sh
uribridge test <url> [--source <app>] [--config <path>] [--json]
uribridge browser [<name-or-bundle-id>] [--config <path>]
uribridge validate [--config <path>]
uribridge init [--force] [--config <path>]
uribridge version | help
```

Examples:

```sh
uribridge browser                      # show current defaultBrowser
uribridge browser Helium               # switch using a built-in alias
uribridge browser com.apple.Safari     # switch using a bundle ID
uribridge test 'https://github.com'    # verify where a URL will open
```

- Running `uribridge` with no arguments in an interactive terminal prints help along with your current `defaultBrowser` and config file path (non-interactive launches from macOS LaunchServices continue directly into URL handling).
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
