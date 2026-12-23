#!/usr/bin/env bash
set -euo pipefail

# ControlDB macOS .app & .dmg packaging script
# Usage:
#   bash scripts/package_macos.sh
#   CODESIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" bash scripts/package_macos.sh
#   TARGET=aarch64-apple-darwin bash scripts/package_macos.sh
#   SKIP_BUILD=1 bash scripts/package_macos.sh

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

APP_NAME="${APP_NAME:-ControlDB}"
BIN_NAME="ControlDB"
BUNDLE_ID="${BUNDLE_ID:-com.controldb.app}"
CODESIGN_IDENTITY="${CODESIGN_IDENTITY:--}"
SKIP_BUILD="${SKIP_BUILD:-0}"
TARGET="${TARGET:-}"

VERSION="$(
  awk -F'"' '/^version[[:space:]]*=/ { print $2; exit }' "${REPO_ROOT}/crates/dbm-app/Cargo.toml"
)"
VERSION="${VERSION:-0.1.0}"

if [[ -n "${TARGET}" ]]; then
  ARCH_LABEL="${TARGET%%-*}"
  BIN_PATH="${REPO_ROOT}/target/${TARGET}/release/${BIN_NAME}"
else
  ARCH_LABEL="$(uname -m)"
  BIN_PATH="${REPO_ROOT}/target/release/${BIN_NAME}"
fi

DIST_DIR="${REPO_ROOT}/dist"
APP_BUNDLE="${DIST_DIR}/${APP_NAME}.app"
DMG_STAGING="${DIST_DIR}/.dmg-staging"
DMG_PATH="${DIST_DIR}/${APP_NAME}-${VERSION}-macos-${ARCH_LABEL}.dmg"

echo "==> Building ${APP_NAME} v${VERSION} (${ARCH_LABEL})"
if [[ "${SKIP_BUILD}" != "1" ]]; then
  cd "${REPO_ROOT}"
  if [[ -n "${TARGET}" ]]; then
    cargo build --release -p dbm-app --target "${TARGET}"
  else
    cargo build --release -p dbm-app
  fi
fi

if [[ ! -f "${BIN_PATH}" ]]; then
  echo "ERROR: Release binary not found at ${BIN_PATH}" >&2
  exit 1
fi

echo "==> Assembling ${APP_BUNDLE}"
rm -rf "${APP_BUNDLE}"
mkdir -p "${APP_BUNDLE}/Contents/MacOS" "${APP_BUNDLE}/Contents/Resources"

cp "${BIN_PATH}" "${APP_BUNDLE}/Contents/MacOS/${BIN_NAME}"
chmod +x "${APP_BUNDLE}/Contents/MacOS/${BIN_NAME}"

# Bundle AppIcon.icns (with automatic iconutil fallback from logo.png)
ICNS_SRC="${REPO_ROOT}/crates/dbm-app/assets/AppIcon.icns"
LOGO_PNG="${REPO_ROOT}/crates/dbm-app/assets/logo.png"
if [[ -f "${ICNS_SRC}" ]]; then
  cp "${ICNS_SRC}" "${APP_BUNDLE}/Contents/Resources/AppIcon.icns"
elif [[ -f "${LOGO_PNG}" ]] && command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
  echo "==> Generating AppIcon.icns from logo.png"
  ICONSET_DIR="${DIST_DIR}/AppIcon.iconset"
  rm -rf "${ICONSET_DIR}"
  mkdir -p "${ICONSET_DIR}"
  for size in 16 32 128 256 512; do
    sips -z "${size}" "${size}" "${LOGO_PNG}" --out "${ICONSET_DIR}/icon_${size}x${size}.png" >/dev/null
    size2=$((size * 2))
    sips -z "${size2}" "${size2}" "${LOGO_PNG}" --out "${ICONSET_DIR}/icon_${size}x${size}@2x.png" >/dev/null
  done
  iconutil -c icns "${ICONSET_DIR}" -o "${APP_BUNDLE}/Contents/Resources/AppIcon.icns"
  rm -rf "${ICONSET_DIR}"
fi

cat > "${APP_BUNDLE}/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>zh_CN</string>
    <key>CFBundleDisplayName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleExecutable</key>
    <string>${BIN_NAME}</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>${BUNDLE_ID}</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.developer-tools</string>
    <key>LSMinimumSystemVersion</key>
    <string>12.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key>
            <string>SQL Script</string>
            <key>CFBundleTypeRole</key>
            <string>Editor</string>
            <key>CFBundleTypeExtensions</key>
            <array>
                <string>sql</string>
            </array>
        </dict>
        <dict>
            <key>CFBundleTypeName</key>
            <string>SQLite Database</string>
            <key>CFBundleTypeRole</key>
            <string>Editor</string>
            <key>CFBundleTypeExtensions</key>
            <array>
                <string>db</string>
                <string>sqlite</string>
                <string>sqlite3</string>
            </array>
        </dict>
    </array>
</dict>
</plist>
EOF

echo "==> Signing ${APP_BUNDLE} (identity: ${CODESIGN_IDENTITY})"
if [[ "${CODESIGN_IDENTITY}" == "-" ]]; then
  codesign --force --deep --sign - "${APP_BUNDLE}"
else
  codesign --force --deep --options runtime --timestamp --sign "${CODESIGN_IDENTITY}" "${APP_BUNDLE}"
fi

echo "==> Creating DMG at ${DMG_PATH}"
rm -rf "${DMG_STAGING}" "${DMG_PATH}"
mkdir -p "${DMG_STAGING}"
cp -R "${APP_BUNDLE}" "${DMG_STAGING}/${APP_NAME}.app"
ln -s /Applications "${DMG_STAGING}/Applications"

hdiutil create \
  -volname "${APP_NAME}" \
  -srcfolder "${DMG_STAGING}" \
  -ov \
  -format UDZO \
  "${DMG_PATH}" >/dev/null

rm -rf "${DMG_STAGING}"

echo ""
echo "Packaging complete!"
echo "  App bundle: ${APP_BUNDLE}"
echo "  DMG image : ${DMG_PATH}"
du -sh "${APP_BUNDLE}" "${DMG_PATH}"
