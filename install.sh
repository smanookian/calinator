#!/bin/sh
# Install Calinator for the current user (no sudo).
#
#   curl -fsSL https://raw.githubusercontent.com/smanookian/calinator/main/install.sh | sh
#
# Run from a source checkout to build and install that instead.
# INSTALL_DIR changes where the binary goes (default ~/.local/bin).
set -eu

REPO="smanookian/calinator"
ASSET="calinator-x86_64-linux.tar.gz"
BIN_DIR="${INSTALL_DIR:-$HOME/.local/bin}"
SHARE="${XDG_DATA_HOME:-$HOME/.local/share}"
APP_DIR="$SHARE/applications"
ICON_DIR="$SHARE/icons/hicolor/scalable/apps"

say() { printf '%s\n' "$*"; }
fail() { say "calinator install: $*" >&2; exit 1; }

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

# Build from source only when run as a file from a checkout (./install.sh),
# not when piped into sh (then $0 is "sh" and the current folder is unrelated).
HERE=""
case "$0" in
  *install.sh) HERE=$(cd "$(dirname "$0")" 2>/dev/null && pwd || true) ;;
esac
if [ -n "$HERE" ] && [ -f "$HERE/Cargo.toml" ] && grep -q '^name = "calinator"' "$HERE/Cargo.toml"; then
  say "Building from source in $HERE"
  command -v cargo >/dev/null || fail "cargo is needed to build from source"
  (cd "$HERE" && cargo build --release --locked -p calinator)
  cp "$HERE/target/release/calinator" "$TMP/calinator"
  DESKTOP="$HERE/packaging/calinator.desktop"
  ICON="$HERE/docs/logo/calinator.svg"
else
  # Release builds: Linux x86_64 and macOS (one file for Apple silicon and Intel).
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) ;;
    Darwin-*) ASSET="calinator-universal-macos.tar.gz" ;;
    *) fail "release builds are Linux x86_64 and macOS only; build from a source checkout instead:
  git clone https://github.com/$REPO && cd calinator && ./install.sh" ;;
  esac
  URL="https://github.com/$REPO/releases/latest/download/$ASSET"
  say "Downloading $URL"
  curl -fsSL "$URL" -o "$TMP/c.tar.gz" || fail "download failed: check that you are online"
  curl -fsSL "$URL.sha256" -o "$TMP/c.sha256" || fail "could not download the checksum"
  want=$(cut -d' ' -f1 "$TMP/c.sha256")
  if command -v sha256sum >/dev/null; then got=$(sha256sum "$TMP/c.tar.gz" | cut -d' ' -f1)
  else got=$(shasum -a 256 "$TMP/c.tar.gz" | cut -d' ' -f1); fi
  [ -n "$want" ] && [ "$want" = "$got" ] || fail "the download is damaged (checksum does not match); try again"
  tar -xzf "$TMP/c.tar.gz" -C "$TMP"
  DESKTOP="$TMP/calinator.desktop"
  ICON="$TMP/calinator.svg"
fi

mkdir -p "$BIN_DIR" "$APP_DIR"
install -m 755 "$TMP/calinator" "$BIN_DIR/calinator"
if [ -f "$ICON" ]; then mkdir -p "$ICON_DIR" && install -m 644 "$ICON" "$ICON_DIR/calinator.svg"; fi
if [ -f "$DESKTOP" ]; then
  # Point the launcher at this binary, so it works without ~/.local/bin in PATH.
  sed "s|^Exec=calinator|Exec=$BIN_DIR/calinator|" "$DESKTOP" > "$APP_DIR/calinator.desktop"
  # Open .ics files and webcal: links with Calinator.
  if command -v xdg-mime >/dev/null; then
    mkdir -p "${XDG_CONFIG_HOME:-$HOME/.config}"
    xdg-mime default calinator.desktop text/calendar x-scheme-handler/webcal x-scheme-handler/webcals || true
  fi
  command -v update-desktop-database >/dev/null && update-desktop-database "$APP_DIR" 2>/dev/null || true
fi
# The reminder service runs the program too: start the new one.
command -v systemctl >/dev/null && systemctl --user try-restart calinator.service 2>/dev/null || true

say "Installed $BIN_DIR/calinator"
case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) say "Add $BIN_DIR to your PATH." ;;
esac
say "Run: calinator   (check your setup with: calinator doctor)"
say "Reminders with the app closed: calinator daemon --install"
say "Updates: press U in the app, or run: calinator update"
