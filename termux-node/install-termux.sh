#!/data/data/com.termux/files/usr/bin/bash
set -euo pipefail
pkg update -y
pkg install -y rust clang make openssl pkg-config
if ! command -v cargo >/dev/null; then echo "Rust installation failed" >&2; exit 1; fi
cd "$(dirname "$0")"
cargo build --release
mkdir -p "$HOME/.local/bin"
cp target/release/dce-node "$HOME/.local/bin/dce-node"
echo "Installed: $HOME/.local/bin/dce-node"
echo "Add $HOME/.local/bin to PATH if needed, then run: dce-node init"
