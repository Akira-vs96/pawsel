#!/usr/bin/env bash
set -euo pipefail

REPO="Akira-vs96/pawsel"
BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
ICON_DIR="${HOME}/.local/share/icons/hicolor/256x256/apps"
INSTALL_BIN="${BIN_DIR}/pawsel"
INSTALL_DESKTOP="${APP_DIR}/pawsel.desktop"
INSTALL_ICON="${ICON_DIR}/pawsel.png"

if [[ "${1:-}" == "--uninstall" ]]; then
  rm -f "${INSTALL_BIN}" "${INSTALL_DESKTOP}" "${INSTALL_ICON}"
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "${APP_DIR}" || true
  echo "Pawsel has been uninstalled."
  exit 0
fi

ARCH="$(uname -m)"
if [[ "${ARCH}" != "x86_64" ]]; then
  echo "Warning: Prebuilt Linux binaries target x86_64 (detected ${ARCH})."
  echo "You can build from source with: cargo install --git https://github.com/${REPO}"
  exit 1
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

URL="https://github.com/${REPO}/releases/latest/download/pawsel-linux-x86_64.tar.gz"
echo "Downloading Pawsel from ${URL} ..."
curl -fsSL "${URL}" -o "${TMP_DIR}/pawsel.tar.gz"

echo "Extracting ..."
tar -xzf "${TMP_DIR}/pawsel.tar.gz" -C "${TMP_DIR}"

mkdir -p "${BIN_DIR}" "${APP_DIR}" "${ICON_DIR}"
install -m 755 "${TMP_DIR}/pawsel" "${INSTALL_BIN}"
if [[ -f "${TMP_DIR}/pawsel.png" ]]; then
  install -m 644 "${TMP_DIR}/pawsel.png" "${INSTALL_ICON}"
fi

cat > "${INSTALL_DESKTOP}" <<EOF
[Desktop Entry]
Type=Application
Name=Pawsel
GenericName=Desktop Pet Companion
Comment=Lightweight cross-platform pixel-art desktop pet companion
Exec=${INSTALL_BIN}
Icon=${INSTALL_ICON}
Terminal=false
Categories=Utility;Game;
StartupNotify=false
EOF

command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "${APP_DIR}" || true
echo ""
echo "Installed Pawsel to ${INSTALL_BIN}"
echo "Launch from your application menu or run: pawsel"
echo "To uninstall: curl -fsSL https://raw.githubusercontent.com/${REPO}/main/install.sh | bash -s -- --uninstall"
