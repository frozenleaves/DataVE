# Releasing DataVE

Published releases: <https://git.lcx.ac.cn/frozenleaves/DataVE/releases>

## Version source

Update the version in all three places before tagging:

- `package.json`
- `src-tauri/Cargo.toml`
- `src-tauri/tauri.conf.json`

The current release is `0.1.3`.

## Windows x64

Run from the repository root:

```powershell
pnpm install
pnpm tauri build --bundles nsis
.\scripts\package-windows-release.ps1 -Version 0.1.3
```

Outputs:

```text
release/v0.1.3/windows-x64/
  DataVE.exe
  DataVE_0.1.3_x64-setup.exe
  DataVE_0.1.3_windows-x64-portable.zip
  SHA256SUMS.txt
  v0.1.3.md
```

`DataVE.exe` is the standalone Tauri executable. It requires the Microsoft
WebView2 Runtime, which is present on normal Windows 10/11 installations. The
NSIS installer handles installation and WebView2 bootstrap.

## macOS

Build on macOS with Xcode command line tools:

```bash
pnpm install
rustup target add aarch64-apple-darwin x86_64-apple-darwin
pnpm tauri build --target universal-apple-darwin --bundles dmg,app
```

Signing/notarization requires an Apple Developer certificate and is not
configured in this repository.

## Linux x64

Build on Ubuntu 24.04 or a compatible distribution:

```bash
sudo apt-get install -y \
  build-essential libssl-dev libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf
pnpm install
pnpm tauri build --target x86_64-unknown-linux-gnu --bundles appimage,deb
```

## Native CI

`.gitea/workflows/release.yml` builds Windows, macOS universal and Linux x64
artifacts on native runners and uploads them as workflow artifacts. The runner
must have Node, pnpm, Rust and the platform Tauri dependencies available (the
workflow installs Linux packages explicitly).

A Gitea release page and asset upload are intentionally not automated because
they require a repository token. Upload the files from `release/` (Windows) or
the CI artifacts after the tag build.

## Tagging

```powershell
git tag -a v0.1.3 -m "DataVE v0.1.3"
git push origin v0.1.3
```
