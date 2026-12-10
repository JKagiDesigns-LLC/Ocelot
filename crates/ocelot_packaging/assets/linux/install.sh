#!/bin/sh
# Install Ocelot from the portable tarball layout.
set -e

PREFIX="${PREFIX:-/usr/local}"
SRC_DIR="$(cd "$(dirname "$0")" && pwd)"

echo "Installing Ocelot to $PREFIX..."
install -Dm755 "$SRC_DIR/usr/bin/ocelot" "$PREFIX/bin/ocelot"
install -Dm644 "$SRC_DIR/usr/share/applications/ocelot.desktop" "$PREFIX/share/applications/ocelot.desktop"
install -Dm644 "$SRC_DIR/usr/share/pixmaps/ocelot.svg" "$PREFIX/share/pixmaps/ocelot.svg"

echo "Ocelot installed. Run 'ocelot' or find it in your applications menu."
