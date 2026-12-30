#!/bin/zsh
# 验证、构建并更新用户授权的 /Applications/pet.app；任何验证失败均保留旧应用。
set -euo pipefail
PROJECT_DIR="${0:A:h:h}"
export PATH="$HOME/.cargo/bin:$PATH"
cd "$PROJECT_DIR"
if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "此安装脚本仅支持 macOS；其他平台请运行 npm run tauri build。" >&2
  exit 1
fi
npm run build
npm test
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --locked -- -D warnings
npm run tauri -- build --bundles app
python3 "$PROJECT_DIR/scripts/install-macos.py"
