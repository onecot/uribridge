# URIBridge

A tiny, native macOS URL router. Make URIBridge your default browser, then send links to different browsers or apps with a small JSON rules file. It has no menu bar UI, background service, package dependencies, or idle process: it exits shortly after handling a link.

| | URIBridge | Finicky | Velja |
|---|---|---|---|
| Idle footprint | 0 MB after its short-lived process exits | Persistent background app | Persistent background app |
| Runtime | Native Swift / AppKit | JavaScript runtime | Native app |
| Dependencies | None | Node.js ecosystem | None |
| Cold URL handling | Registers the Apple Event handler before launch completes to avoid losing the first URL | App startup dependent | App startup dependent |

The optimized native executable in this build is 229,424 bytes (size varies with the Xcode/Swift toolchain). It uses macOS LaunchServices to receive `http` and `https` URLs, then launches the selected app. It does not proxy page contents or run a background daemon.

## Install

```sh
git clone https://github.com/onecot/uribridge.git
cd uribridge
make install
```

Then select **URIBridge** in **System Settings → Desktop & Dock → Default web browser**. The installer builds `/Applications/URIBridge.app`, ad-hoc signs it, registers it with LaunchServices, and creates `~/.local/bin/uribridge`. It creates a starter config only if `~/.config/uribridge/config.json` does not already exist. Add `~/.local/bin` to `PATH` if the command is not found.

Build and test without installing:

```sh
make test
make build
```

## Configuration

Config lives at `~/.config/uribridge/config.json`. Existing v1 flat rules remain supported:

```json
{
  "defaultBrowser": "Safari",
  "idleExitSeconds": 1.5,
  "rules": [
    {
      "host": "www.zotero.org",
      "pathPrefix": "/open",
      "allowedScheme": "zotero",
      "targetBundleId": "org.zotero.zotero"
    }
  ]
}
```

The equivalent current rule form is:

```json
{
  "defaultBrowser": "Safari",
  "idleExitSeconds": 1.5,
  "stripParams": ["utm_*", "gclid"],
  "rules": [
    {
      "name": "Zotero",
      "enabled": true,
      "match": {
        "host": "www.zotero.org",
        "pathPrefix": "/open",
        "fragmentScheme": "zotero"
      },
      "rewrite": { "extractFragment": true },
      "openWith": "Zotero",
      "openInBackground": false
    }
  ]
}
```

Top-level keys:

- `defaultBrowser`: fallback app name or bundle ID. Defaults to `Safari`.
- `idleExitSeconds`: delay before the router exits after a URL; defaults to `1.5`.
- `stripParams`: query parameter names to remove from unmatched HTTP(S) links and matched rules. A trailing `*` matches a prefix (for example `utm_*`).
- `rules`: evaluated in order; the first matching enabled rule wins.

Rule keys:

- `name`: optional label used by `test` output.
- `enabled`: set `false` to skip a rule; defaults to `true`.
- `match`: optional criteria; all specified criteria must match. `host` and `hosts` accept exact names or `*` glob patterns. `*.example.com` matches subdomains, including nested subdomains, but not the apex `example.com`. `pathPrefix` matches the exact path or a slash-delimited child (`/docs` matches `/docs/a`, not `/docsite`). `pathRegex` and `urlRegex` are regular expressions. `scheme` matches the URL scheme. `sourceApp` and `sourceApps` match the sending app's bundle ID or a friendly app alias. `fragmentScheme` requires the raw fragment to begin with that scheme followed by `://`.
- `rewrite`: optional ordered changes. `extractFragment: true` extracts the raw fragment only when the rule's `fragmentScheme` matches (prevents arbitrary fragment schemes from being opened). `replace` has `regex` and `with` keys. `stripParams` removes listed query parameter names; wildcard suffixes work here too.
- `openWith`: app alias or bundle ID. Omit it to let macOS choose the handler for the resulting URL. If the selected browser cannot be found, URIBridge falls back to Safari.
- `openInBackground`: open the target without activating it.

Recognized aliases include Safari, Dia, Chrome / Google Chrome, Arc, Firefox, Brave, Edge / Microsoft Edge, Orion, Zen, Vivaldi, Opera, Zotero, Obsidian, Slack, Mail, Linear, Notion, VS Code / Visual Studio Code, and Zoom. Unknown strings are treated as bundle IDs. A target that resolves to URIBridge itself is redirected to Safari to prevent a launch loop.

## Examples

- **Work and personal browsers:** route company domains to Chrome and personal domains to Safari (`examples/work-personal.json`).
- **App-specific routing:** match `sourceApp: "Slack"` or add it to `sourceApps` to route only links originating in Slack.
- **Tracking cleanup:** remove `utm_*`, `gclid`, or `fbclid` while preserving the other query items and fragment (`examples/tracking-cleaner.json`).
- **Deep links:** safely extract Zotero and Obsidian custom URIs while preserving percent escapes such as `%20`, `%23`, `%28`, and `%29` (`examples/deep-link-bridge.json`).
- **Zoom:** match `zoom.us` and use `rewrite.replace` to change a web meeting URL to `zoommtg://`.

## CLI

```sh
uribridge test 'https://www.zotero.org/open#zotero://open-pdf/library/items/5TUXH53C?page=5'
uribridge test 'https://example.com' --source Slack --json
uribridge browser                         # show current fallback browser
uribridge browser 'Google Chrome'         # update fallback browser
uribridge validate
uribridge init                            # create starter config; never overwrite
uribridge init --force                    # replace config intentionally
```

Use `--config <path>` with `test`, `browser`, `validate`, or `init` to select another config. `browser` and `init` write through a temporary file and atomic rename. `validate` reports invalid regular expressions, unsafe fragment extraction, and negative exit timeouts.

## Security and privacy

URIBridge evaluates URLs locally and starts the app selected by your rules. It does not send telemetry, make network requests, inspect page contents, or require permissions beyond normal LaunchServices URL handling. Treat routing config as trusted local policy: `openWith` can direct a URL to any installed app. Fragment extraction is guarded by `fragmentScheme`; it never extracts a fragment under a rule lacking that allow-list value. Config regexes are validated before use through the CLI.

## License

MIT. See [LICENSE](LICENSE).
