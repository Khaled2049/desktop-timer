#!/bin/sh
# Builds Desktop Timer from this checkout and installs it on Ubuntu or Debian.
# Run it again to update. Set DESKTOP_TIMER_NO_SHORTCUTS=1 to skip the GNOME
# keyboard shortcuts.
set -eu

fail() {
  echo "Error: $1" >&2
  exit 1
}

cd "$(dirname "$0")"
[ "$(uname -s)" = "Linux" ] || fail "This script is for Linux. On macOS, use install.sh."
command -v apt-get >/dev/null || fail "This script needs apt (Ubuntu or Debian)."
[ -f src-tauri/tauri.conf.json ] || fail "Run this from a Desktop Timer checkout."

# Tauri's build requirements: https://v2.tauri.app/start/prerequisites/#linux
PACKAGES="build-essential curl wget file libssl-dev libxdo-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev"
MISSING=""
for package in $PACKAGES; do
  dpkg -s "$package" >/dev/null 2>&1 || MISSING="$MISSING $package"
done
if [ -n "$MISSING" ]; then
  echo "Installing build packages:$MISSING"
  sudo apt-get update
  # shellcheck disable=SC2086
  sudo apt-get install -y $MISSING
fi

command -v cargo >/dev/null || fail "Rust is not installed. Get it from https://rustup.rs and run this again."
command -v npm >/dev/null || fail "Node.js 22.12 or later is not installed. Get it from https://nodejs.org and run this again."

echo "Building Desktop Timer..."
npm ci
npm run tauri build -- --bundles deb

DEB="$(ls -t src-tauri/target/release/bundle/deb/*.deb | head -n 1)"
[ -f "$DEB" ] || fail "The build did not produce a .deb package."

# Stop a running copy so the new one starts fresh.
pkill -x desktop-timer 2>/dev/null || true
echo "Installing $(basename "$DEB")..."
sudo apt-get install -y --reinstall "./$DEB"

# Wayland gives apps no global shortcuts, so GNOME runs them instead.
SCHEMA="org.gnome.settings-daemon.plugins.media-keys"
if [ "${DESKTOP_TIMER_NO_SHORTCUTS:-0}" != "1" ] && command -v gsettings >/dev/null &&
  gsettings list-keys "$SCHEMA" 2>/dev/null | grep -qx custom-keybindings; then
  BASE="/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings"
  LIST="$(gsettings get "$SCHEMA" custom-keybindings | sed "s/^@as //; s/^\[//; s/\]$//")"
  add_shortcut() {
    path="$BASE/desktop-timer-$1/"
    case "$LIST" in
      *"'$path'"*) ;;
      *) LIST="${LIST:+$LIST, }'$path'" ;;
    esac
    gsettings set "$SCHEMA.custom-keybinding:$path" name "Desktop Timer: $3"
    gsettings set "$SCHEMA.custom-keybinding:$path" command "/usr/bin/desktop-timer desktop-timer://$2"
    gsettings set "$SCHEMA.custom-keybinding:$path" binding "$4"
  }
  # id, link, name, keys
  add_shortcut toggle toggle "Start or pause" "<Control><Alt>space"
  add_shortcut preset-5 preset/5 "Start 5 minutes" "<Control><Alt>1"
  add_shortcut preset-15 preset/15 "Start 15 minutes" "<Control><Alt>2"
  add_shortcut preset-25 preset/25 "Start 25 minutes" "<Control><Alt>3"
  add_shortcut reset reset "Reset" "<Control><Alt>0"
  add_shortcut pomodoro toggle_pomodoro "Pomodoro mode" "<Control><Alt>p"
  add_shortcut settings settings "Settings" "<Control><Alt>s"
  gsettings set "$SCHEMA" custom-keybindings "[$LIST]"
  echo "Added Control + Alt shortcuts in Settings -> Keyboard -> Custom Shortcuts."
fi

if ! id -nG | tr ' ' '\n' | grep -qx dialout; then
  echo "Note: to use the ESP32 companion, run: sudo usermod -aG dialout \"\$USER\" (then log out and back in)."
fi

echo "Installed. Start Desktop Timer from your app grid, or run: desktop-timer &"
