#!/usr/bin/env bash
set -euo pipefail

# Build an AppImage + .zsync update file from release binaries (no WebKitGTK needed).
OUT_DIR="${1:-release}"
REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OWNER="TargetZero1"
REPO="fery"
APP_NAME="Fery"
VERSION="$(awk -F'"' '/^version =/{print $2; exit}' "$REPO_ROOT/Cargo.toml")"

DESKTOP_BIN="$REPO_ROOT/target/release/fery-desktop"
CLI_BIN="$REPO_ROOT/target/release/fery"

if [ ! -f "$DESKTOP_BIN" ] || [ ! -f "$CLI_BIN" ]; then
  echo "Expected built binaries at $DESKTOP_BIN and $CLI_BIN" >&2
  exit 1
fi

if ! command -v zsyncmake >/dev/null 2>&1; then
  echo "zsyncmake is required (install package: zsync)" >&2
  exit 1
fi

mkdir -p "$OUT_DIR"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

APPDIR="$WORK/AppDir"
mkdir -p \
  "$APPDIR/usr/bin" \
  "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/scalable/apps"

install -m755 "$DESKTOP_BIN" "$APPDIR/usr/bin/fery-desktop"
install -m755 "$CLI_BIN" "$APPDIR/usr/bin/fery"
install -m644 "$REPO_ROOT/assets/fery.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/fery.svg"
install -m644 "$REPO_ROOT/assets/fery.svg" "$APPDIR/fery.svg"

cat > "$APPDIR/io.targetzero1.fery.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Fery
Comment=Pure-Rust SFTP, S3, R2, MinIO and WebDAV dual-pane file transfer studio
Exec=fery-desktop
Icon=fery
Terminal=false
Categories=Network;FileTransfer;Utility;
X-AppImage-Homepage=https://github.com/${OWNER}/${REPO}
X-AppImage-Name=${APP_NAME}
X-AppImage-Version=${VERSION}
X-AppImage-Arch=x86_64
X-AppImage-UpdateURL=https://github.com/${OWNER}/${REPO}
EOF
cp "$APPDIR/io.targetzero1.fery.desktop" "$APPDIR/usr/share/applications/io.targetzero1.fery.desktop"

cat > "$APPDIR/AppRun" <<'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "$0")")"
export PATH="$HERE/usr/bin:$PATH"
exec "$HERE/usr/bin/fery-desktop" "$@"
EOF
chmod +x "$APPDIR/AppRun"
chmod -R a+rX "$APPDIR"

CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/fery-tools"
mkdir -p "$CACHE_DIR"
APPIMAGETOOL="$CACHE_DIR/appimagetool-x86_64.AppImage"
if [ ! -x "$APPIMAGETOOL" ]; then
  curl -fsSL --retry 3 \
    "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage" \
    -o "$APPIMAGETOOL"
  chmod +x "$APPIMAGETOOL"
fi

UPD_INFO="gh-releases-zsync|${OWNER}|${REPO}|latest|${APP_NAME}_*_amd64.AppImage.zsync"
OUT_APPIMAGE="$OUT_DIR/${APP_NAME}_${VERSION}_amd64.AppImage"
rm -f "$OUT_APPIMAGE" "${OUT_APPIMAGE}.zsync"

(
  cd "$OUT_DIR"
  ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$APPIMAGETOOL" \
    -u "$UPD_INFO" \
    "$APPDIR" \
    "$(basename "$OUT_APPIMAGE")"
)

if [ ! -f "$OUT_APPIMAGE" ] || [ ! -f "${OUT_APPIMAGE}.zsync" ]; then
  echo "Expected both $OUT_APPIMAGE and ${OUT_APPIMAGE}.zsync" >&2
  exit 1
fi

if ! readelf -p .upd_info "$OUT_APPIMAGE" 2>/dev/null | grep -Fq "$UPD_INFO" && ! grep -aFq "$UPD_INFO" "$OUT_APPIMAGE"; then
  echo "Embedded update info missing from $OUT_APPIMAGE" >&2
  exit 1
fi

echo "Built $OUT_APPIMAGE and ${OUT_APPIMAGE}.zsync"
