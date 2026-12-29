#!/bin/bash
# Installs the package on a machine that is thrown away afterwards, puts made-up items in, presses keys and takes pictures. Not for a computer somebody uses.
set -euo pipefail
[ "${CI:-}" = true ] || { echo "later: only for machines that are thrown away" >&2; exit 1; }
cd "$(dirname "$0")"
out="$PWD/../picture"; mkdir -p "$out"

case "$RUNNER_OS" in
  macOS)
    root="$HOME/Library/Application Support/later"; bundle=../target/universal-apple-darwin/release/bundle/macos
    tar -czf "$bundle/Later.tar.gz" -C "$bundle" Later.app
    start() { "$bundle/Later.app/Contents/MacOS/later"; }
    look() { screencapture -x "$out/$1.png"; }
    press() { osascript -e "tell application \"System Events\" to key code $([ "$1" = Return ] && echo 36 || echo 124)"; } ;;
  Linux)
    root="$HOME/.local/share/later"; sudo apt-get install -y -qq ../target/release/bundle/deb/*.deb
    export DISPLAY=:9; Xvfb :9 -screen 0 1280x900x24 & sleep 2; openbox & sleep 1
    start() { dbus-run-session -- later; }
    look() { import -window root "$out/$1.png"; }
    press() { xdotool key "$1"; } ;;
  Windows)
    root="$(cygpath "$APPDATA")/Later"; installed="$(cygpath "$LOCALAPPDATA")/Later"
    "$(ls ../target/release/bundle/nsis/*.exe)" //S
    [ -f "$installed/python/python.exe" ] || { ls "$installed"; echo "later: no Python in the package" >&2; exit 1; }
    start() { "$installed/later.exe"; }
    look() { powershell -Command 'Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $s=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $b=New-Object System.Drawing.Bitmap $s.Width,$s.Height; [System.Drawing.Graphics]::FromImage($b).CopyFromScreen(0,0,0,0,$b.Size); $b.Save("'"$(cygpath -w "$out/$1.png")"'")'; }
    press() { powershell -Command 'Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait("'"$([ "$1" = Return ] && echo '{ENTER}' || echo '{RIGHT}')"'")'; } ;;
esac

mkdir -p "$root"; cp sample.json "$root/items.json"; echo '{"engine": "none"}' > "$root/config.json"
start & sleep 12; look 1-opened
press Return; sleep 4; look 2-prompt
press Return; sleep 4; look 3-copied
press Right; sleep 2; look 4-turned
# Copying the prompt puts the item off until tomorrow, and that has to reach the file by way of the command.
grep -q '"from"' "$root/items.json" || { ls -la "$root"; cat "$root/log.jsonl" 2>/dev/null; echo "later: the keys changed nothing" >&2; exit 1; }
# And what somebody sees who has never opened it.
pkill -x later 2>/dev/null || taskkill //F //IM later.exe; sleep 2
rm "$root/config.json"; start & sleep 10; look 5-first
echo "later: works on $RUNNER_OS"
