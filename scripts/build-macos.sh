#!/usr/bin/env bash
# Build Fery.app and Fery.dmg on macOS (Apple Silicon or Intel).
set -euo pipefail
cd "$(dirname "$0")/.."

if [ "$(uname -s)" != "Darwin" ]; then
  echo "Run this script on macOS." >&2
  exit 1
fi

case "$(uname -m)" in
  arm64) TARGET="aarch64-apple-darwin" ;;
  x86_64) TARGET="x86_64-apple-darwin" ;;
  *)
    echo "Unsupported macOS architecture: $(uname -m)" >&2
    exit 1
    ;;
esac

if [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" = "1" ]; then
  echo "Run this in a native (non-Rosetta) Terminal so the binary matches your CPU." >&2
  exit 1
fi

if ! xcode-select -p >/dev/null 2>&1; then
  echo "Install Xcode Command Line Tools first: xcode-select --install" >&2
  exit 1
fi

VERSION="$(awk -F'"' '/^version =/{print $2; exit}' Cargo.toml)"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"

rustup target add "$TARGET"
cargo build --locked --release --target "$TARGET" -p fery-desktop -p fery-cli

OUT_DIR="${OUT_DIR:-release}"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$OUT_DIR"

APP_DIR="$STAGE/Fery.app"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"
cp "target/$TARGET/release/fery-desktop" "$APP_DIR/Contents/MacOS/fery-desktop"
cp "target/$TARGET/release/fery" "$APP_DIR/Contents/MacOS/fery"
chmod +x "$APP_DIR/Contents/MacOS/fery-desktop" "$APP_DIR/Contents/MacOS/fery"
cp assets/fery.svg "$APP_DIR/Contents/Resources/fery.svg"

cat > "$APP_DIR/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>Fery</string>
  <key>CFBundleDisplayName</key>
  <string>Fery</string>
  <key>CFBundleIdentifier</key>
  <string>io.targetzero1.fery</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleExecutable</key>
  <string>fery-desktop</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
EOF

DMG_NAME="Fery_${VERSION}_${TARGET}.dmg"
rm -f "$OUT_DIR/$DMG_NAME"
hdiutil create -volname "Fery" -srcfolder "$APP_DIR" -ov -format UDZO "$OUT_DIR/$DMG_NAME"
echo "Built $OUT_DIR/$DMG_NAME"
