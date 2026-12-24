#!/bin/bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="/Applications/URIBridge.app"
BIN="$HOME/.local/bin/uribridge"

cd "$ROOT"
make build
mkdir -p /Applications
/usr/bin/ditto "build/URIBridge.app" "$APP"
codesign --force --deep --sign - "$APP"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$APP"

mkdir -p "$HOME/.local/bin"
if [ -e "$BIN" ] && [ ! -L "$BIN" ]; then
  echo "Refusing to replace non-symlink at $BIN" >&2
  exit 1
fi
ln -sfn "$APP/Contents/MacOS/URIBridge" "$BIN"

mkdir -p "$HOME/.config/uribridge"
if [ ! -e "$HOME/.config/uribridge/config.json" ]; then
  "$BIN" init
fi

printf 'Installed %s\n' "$APP"
if [[ ":$PATH:" != *":$HOME/.local/bin:"* ]]; then
  printf 'Add ~/.local/bin to PATH to use the uribridge command.\n'
fi
printf 'Choose URIBridge in System Settings → Desktop & Dock → Default web browser.\n'
