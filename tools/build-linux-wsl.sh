#!/usr/bin/env bash
set -euo pipefail

export PATH="/home/frozen/.npm-global/bin:/home/frozen/.cargo/bin:$PATH"

if ! command -v pnpm >/dev/null 2>&1; then
  npm install -g pnpm@12.26.0
fi

if ! command -v rustup >/dev/null 2>&1; then
  export RUSTUP_DIST_SERVER="https://rsproxy.cn"
  export RUSTUP_UPDATE_ROOT="https://rsproxy.cn/rustup"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs |
    sh -s -- -y --profile minimal
fi

# shellcheck disable=SC1091
source "$HOME/.cargo/env"

cd /home/frozen/datave-release
if [ "${SKIP_PNPM_INSTALL:-0}" != "1" ]; then
  pnpm install --frozen-lockfile
fi
pnpm tauri build --bundles appimage,deb

out=/mnt/f/DataVE/release/v0.1.3/linux-x64
mkdir -p "$out"
find src-tauri/target/release/bundle -type f \( -name '*.AppImage' -o -name '*.deb' \) -exec cp -v {} "$out/" \;

cd "$out"
sha256sum ./*.AppImage ./*.deb > SHA256SUMS.txt
ls -lh
