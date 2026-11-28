#!/usr/bin/env sh
set -eu

PACKAGE_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
INSTALL_DIR="$HOME/.local/opt/omnia"
BIN_DIR="$HOME/.local/bin"

if [ ! -x "$PACKAGE_DIR/omnia" ]; then
    echo "omnia executable not found in $PACKAGE_DIR" >&2
    echo "Extract the matching OMNIA release archive and run install.sh again." >&2
    exit 1
fi

if [ "$PACKAGE_DIR" = "$INSTALL_DIR" ]; then
    echo "OMNIA is already installed at $INSTALL_DIR"
    exit 0
fi

mkdir -p "$INSTALL_DIR" "$BIN_DIR"
KEEP_CONFIG=0
if [ -f "$INSTALL_DIR/config.toml" ]; then
    KEEP_CONFIG=1
fi

for file in "$PACKAGE_DIR"/*; do
    [ -f "$file" ] || continue
    name=$(basename "$file")
    if [ "$KEEP_CONFIG" -eq 1 ] && [ "$name" = "config.toml" ]; then
        continue
    fi
    cp -f "$file" "$INSTALL_DIR/$name"
done

chmod +x "$INSTALL_DIR/omnia"
cat > "$BIN_DIR/omnia" <<'LAUNCHER'
#!/usr/bin/env sh
OMNIA_HOME=$(CDPATH= cd -- "$(dirname -- "$0")/../opt/omnia" && pwd)
cd "$OMNIA_HOME"
exec "$OMNIA_HOME/omnia" "$@"
LAUNCHER
chmod +x "$BIN_DIR/omnia"

echo "OMNIA installed to $INSTALL_DIR"
echo "Run: $BIN_DIR/omnia"
case ":${PATH:-}:" in
    *":$BIN_DIR:"*) ;;
    *) echo "Add this to your shell profile if ~/.local/bin is not already on PATH:"; echo "  export PATH=\"\$HOME/.local/bin:\$PATH\"" ;;
esac
