#!/bin/bash
# Builds Windowsill for Windows from Linux and puts a ready-to-use folder in dist/.
# Needs: Rust 1.92 or newer with the x86_64-pc-windows-gnu target, and mingw-w64.
# No ready-made Windows target for your Rust? Install its source and run: BUILD_STD=1 scripts/pack.sh
set -euo pipefail
cd "$(dirname "$0")/.."; T=x86_64-pc-windows-gnu; R=target/$T/release; O=dist/Windowsill
if [ -n "${BUILD_STD:-}" ]; then RUSTC_BOOTSTRAP=1 cargo build --release -Z build-std=std,panic_abort --target $T; else cargo build --release --target $T; fi
rm -rf "$O"; mkdir -p "$O"; cp "$R/Windowsill.exe" "$R/WebView2Loader.dll" icon.png package/* "$O/"; cp -r ui "$O/ui"
echo "Done: $O"
