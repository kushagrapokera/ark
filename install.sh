#!/usr/bin/env bash
# Install a development build of ark as `ark-test`: build the release binary,
# register `ark-test` on PATH and create a matching desktop entry and icon.
# The release installer owns `ark`, so a source install never replaces the
# installed app.
#
#   ./install.sh          # system install at /usr/local/bin (uses sudo)
#   ./install.sh --user   # user install at ~/.local/bin (no sudo)
#
# Test an existing build without Cargo:
#
#   ARK_SKIP_BUILD=1 ./install.sh --user
#
# ARK_BINARY and ARK_ICON can override the source-tree paths for local tests.
# ARK_CMD overrides the installed command name (default: ark-test).
# Run from the repo root.
set -euo pipefail
cd "$(dirname "$0")"

CMD="${ARK_CMD:-ark-test}"
case "$CMD" in
  '' | *[!A-Za-z0-9_-]*)
    echo "invalid ARK_CMD: $CMD (letters, digits, '-' and '_' only)" >&2
    exit 2
    ;;
esac

MODE="${1:-system}"
case "$MODE" in
  system|--system) BIN_DIR="/usr/local/bin"; SUDO=(sudo) ;;
  --user|user)     BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"; SUDO=() ;;
  *)
    echo "usage: $0 [--user]" >&2
    exit 2
    ;;
esac

ICON="${ARK_ICON:-$(pwd)/assets/icons/ark.png}"
if [[ ! -f "$ICON" ]]; then
  echo "desktop icon not found: $ICON (set ARK_ICON to override)" >&2
  exit 1
fi

if [[ "${ARK_SKIP_BUILD:-0}" != "1" ]]; then
  if ! command -v cargo >/dev/null 2>&1; then
    echo "cargo not found — install rustup first: https://rustup.rs" >&2
    exit 1
  fi
  cargo build --release --locked
fi

BIN="${ARK_BINARY:-$(pwd)/target/release/ark}"
if [[ ! -x "$BIN" ]]; then
  echo "release binary not found: $BIN (build first or set ARK_BINARY)" >&2
  exit 1
fi

mkdir -p "$BIN_DIR"
echo "Installing $BIN -> $BIN_DIR/$CMD"
if [[ ${#SUDO[@]} -eq 0 ]]; then
  install -m 755 "$BIN" "$BIN_DIR/$CMD"
else
  sudo install -m 755 "$BIN" "$BIN_DIR/$CMD"
fi
if ! INSTALLED_VERSION="$("$BIN_DIR/$CMD" --version)"; then
  echo "installed $CMD failed to run --version" >&2
  exit 1
fi

if [[ "$CMD" == "ark" && -e /usr/bin/ark && "$BIN_DIR" == "$HOME/.local/bin" ]]; then
  echo "Note: KDE Ark exists at /usr/bin/ark; $BIN_DIR/ark shadows it when"
  echo "      $BIN_DIR is earlier on PATH (it normally is)."
fi

DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
DESKTOP_DIR="$DATA_DIR/applications"
ICON_DIR="$DATA_DIR/icons/hicolor/256x256/apps"
mkdir -p "$DESKTOP_DIR" "$ICON_DIR"
install -m 644 "$ICON" "$ICON_DIR/$CMD.png"
cat > "$DESKTOP_DIR/$CMD.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=$CMD
GenericName=Code Editor
Comment=Ultra-lightweight agent-first code editor (development build)
Exec="$BIN_DIR/$CMD" %f
Icon=$ICON_DIR/$CMD.png
Terminal=false
Categories=Development;IDE;TextEditor;
StartupNotify=true
StartupWMClass=ark
EOF

echo "Installed desktop entry: $DESKTOP_DIR/$CMD.desktop"
echo "Installed desktop icon: $ICON_DIR/$CMD.png"
echo "Installed version: $INSTALLED_VERSION"
echo "Done. Run '$CMD .' in any directory (use 'hash -r' in an existing shell)."
