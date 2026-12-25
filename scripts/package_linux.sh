#!/usr/bin/env bash
set -euo pipefail

# ControlDB Linux .tar.gz (& optional .deb) packaging script
# Usage:
#   bash scripts/package_linux.sh
#   TARGET=x86_64-unknown-linux-gnu bash scripts/package_linux.sh
#   SKIP_BUILD=1 bash scripts/package_linux.sh
#   SKIP_DEB=1 bash scripts/package_linux.sh

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

APP_NAME="${APP_NAME:-ControlDB}"
BIN_NAME="ControlDB"
SKIP_BUILD="${SKIP_BUILD:-0}"
SKIP_DEB="${SKIP_DEB:-0}"
TARGET="${TARGET:-}"

VERSION="$(
  awk -F'"' '/^version[[:space:]]*=/ { print $2; exit }' "${REPO_ROOT}/Cargo.toml"
)"
VERSION="${VERSION:-0.1.0}"

if [[ -n "${TARGET}" ]]; then
  ARCH_LABEL="${TARGET%%-*}"
  BIN_PATH="${REPO_ROOT}/target/${TARGET}/release/${BIN_NAME}"
else
  ARCH_LABEL="$(uname -m)"
  BIN_PATH="${REPO_ROOT}/target/release/${BIN_NAME}"
fi

case "${ARCH_LABEL}" in
  x86_64|amd64) DEB_ARCH="amd64" ;;
  aarch64|arm64) DEB_ARCH="arm64" ;;
  *) DEB_ARCH="${ARCH_LABEL}" ;;
esac

DIST_DIR="${REPO_ROOT}/dist"
STAGE_NAME="${APP_NAME}-${VERSION}-linux-${ARCH_LABEL}"
STAGE_DIR="${DIST_DIR}/${STAGE_NAME}"
TARBALL_PATH="${DIST_DIR}/${STAGE_NAME}.tar.gz"
DEB_STAGE="${DIST_DIR}/.deb-staging"
DEB_PATH="${DIST_DIR}/${APP_NAME}-${VERSION}-linux-${DEB_ARCH}.deb"

echo "==> Building ${APP_NAME} v${VERSION} for Linux (${ARCH_LABEL})"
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

echo "==> Assembling ${STAGE_DIR}"
rm -rf "${STAGE_DIR}" "${TARBALL_PATH}"
mkdir -p "${STAGE_DIR}"

cp "${BIN_PATH}" "${STAGE_DIR}/${BIN_NAME}"
chmod +x "${STAGE_DIR}/${BIN_NAME}"

LOGO_PNG="${REPO_ROOT}/crates/dbm-app/assets/logo.png"
if [[ -f "${LOGO_PNG}" ]]; then
  cp "${LOGO_PNG}" "${STAGE_DIR}/controldb.png"
fi

if [[ -f "${REPO_ROOT}/LICENSE" ]]; then
  cp "${REPO_ROOT}/LICENSE" "${STAGE_DIR}/LICENSE"
fi

cat > "${STAGE_DIR}/controldb.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=${APP_NAME}
Comment=Native cross-platform database & data warehouse manager
Exec=${BIN_NAME}
Icon=controldb
Terminal=false
Categories=Development;Database;
StartupWMClass=${BIN_NAME}
EOF

cat > "${STAGE_DIR}/install.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
mkdir -p "${HOME}/.local/bin" "${HOME}/.local/share/applications" "${HOME}/.local/share/icons/hicolor/256x256/apps"
install -m 755 "${HERE}/ControlDB" "${HOME}/.local/bin/ControlDB"
if [[ -f "${HERE}/controldb.png" ]]; then
  install -m 644 "${HERE}/controldb.png" "${HOME}/.local/share/icons/hicolor/256x256/apps/controldb.png"
fi
sed "s|^Exec=.*|Exec=${HOME}/.local/bin/ControlDB|" "${HERE}/controldb.desktop" \
  > "${HOME}/.local/share/applications/controldb.desktop"
echo "Installed ControlDB to ${HOME}/.local/bin/ControlDB"
EOF
chmod +x "${STAGE_DIR}/install.sh"

echo "==> Creating tarball at ${TARBALL_PATH}"
tar -C "${DIST_DIR}" -czf "${TARBALL_PATH}" "${STAGE_NAME}"

if [[ "${SKIP_DEB}" != "1" ]] && command -v dpkg-deb >/dev/null 2>&1; then
  echo "==> Creating Debian package at ${DEB_PATH}"
  rm -rf "${DEB_STAGE}" "${DEB_PATH}"
  mkdir -p \
    "${DEB_STAGE}/DEBIAN" \
    "${DEB_STAGE}/usr/bin" \
    "${DEB_STAGE}/usr/share/applications" \
    "${DEB_STAGE}/usr/share/icons/hicolor/256x256/apps"

  install -m 755 "${BIN_PATH}" "${DEB_STAGE}/usr/bin/${BIN_NAME}"
  install -m 644 "${STAGE_DIR}/controldb.desktop" "${DEB_STAGE}/usr/share/applications/controldb.desktop"
  if [[ -f "${LOGO_PNG}" ]]; then
    install -m 644 "${LOGO_PNG}" "${DEB_STAGE}/usr/share/icons/hicolor/256x256/apps/controldb.png"
  fi

  cat > "${DEB_STAGE}/DEBIAN/control" <<EOF
Package: controldb
Version: ${VERSION}
Section: database
Priority: optional
Architecture: ${DEB_ARCH}
Maintainer: ControlDB Maintainers
Description: High-performance native database and data warehouse manager
 Built with 100% Pure Rust and GPUI GPU-accelerated rendering.
EOF

  dpkg-deb --build --root-owner-group "${DEB_STAGE}" "${DEB_PATH}" >/dev/null
  rm -rf "${DEB_STAGE}"
fi

echo ""
echo "Packaging complete!"
echo "  Bundle dir : ${STAGE_DIR}"
echo "  Tarball    : ${TARBALL_PATH}"
if [[ -f "${DEB_PATH}" ]]; then
  echo "  Debian pkg : ${DEB_PATH}"
  du -sh "${TARBALL_PATH}" "${DEB_PATH}"
else
  du -sh "${TARBALL_PATH}"
fi
