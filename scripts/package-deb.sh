#!/usr/bin/env bash
set -euo pipefail

# Build a Debian .deb containing fery-desktop, fery CLI, .desktop entry, and SVG icon.
OUT_DIR="${1:-release}"
REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="$(awk -F'"' '/^version =/{print $2; exit}' "$REPO_ROOT/Cargo.toml")"
ARCH="amd64"

DESKTOP_BIN="$REPO_ROOT/target/release/fery-desktop"
CLI_BIN="$REPO_ROOT/target/release/fery"

if [ ! -f "$DESKTOP_BIN" ] || [ ! -f "$CLI_BIN" ]; then
  echo "Expected built binaries at $DESKTOP_BIN and $CLI_BIN" >&2
  exit 1
fi

mkdir -p "$OUT_DIR"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

PKG="$WORK/fery_${VERSION}_${ARCH}"
mkdir -p \
  "$PKG/DEBIAN" \
  "$PKG/usr/bin" \
  "$PKG/usr/share/applications" \
  "$PKG/usr/share/icons/hicolor/scalable/apps" \
  "$PKG/usr/share/licenses/fery"

install -m755 "$DESKTOP_BIN" "$PKG/usr/bin/fery-desktop"
install -m755 "$CLI_BIN" "$PKG/usr/bin/fery"
install -m644 "$REPO_ROOT/packaging/linux/io.targetzero1.fery.desktop" "$PKG/usr/share/applications/io.targetzero1.fery.desktop"
install -m644 "$REPO_ROOT/assets/fery.svg" "$PKG/usr/share/icons/hicolor/scalable/apps/fery.svg"
install -m644 "$REPO_ROOT/LICENSE" "$PKG/usr/share/licenses/fery/LICENSE"

cat > "$PKG/DEBIAN/control" <<EOF
Package: fery
Version: ${VERSION}
Section: net
Priority: optional
Architecture: ${ARCH}
Maintainer: TargetZero1 <https://github.com/TargetZero1/fery>
Depends: libxkbcommon0, libwayland-client0, libfontconfig1, libxcb1, libvulkan1
Description: Pure-Rust SFTP, S3, R2, MinIO and WebDAV dual-pane transfer studio and CLI
 Fery is a fast, memory-safe, zero-adware alternative to FileZilla and Cyberduck
 built on GPUI, Apache OpenDAL, and russh.
EOF

OUT_DEB="$OUT_DIR/Fery_${VERSION}_${ARCH}.deb"
dpkg-deb --build --root-owner-group "$PKG" "$OUT_DEB"
echo "Built $OUT_DEB"
