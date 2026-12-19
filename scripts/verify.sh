#!/bin/sh
# macOS release checks. Never point a test at a user's workspace or service.
set -eu
cd "$(dirname "$0")/.."
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
export MICRON_PROJECTS_DIR="$scratch/projects" MICRON_SETTINGS_DIR="$scratch/settings"
mkdir -p "$MICRON_PROJECTS_DIR" "$MICRON_SETTINGS_DIR"
python3 scripts/check_locales.py
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
nsh check tests/ui
sh scripts/test-ui.sh
bash scripts/package-macos.sh release
export MICRON_TEST_BIN_DIR="$PWD/target/release"
codesign --verify --deep --strict "$MICRON_TEST_BIN_DIR/Micron.app"
MICRON_TEST_BINARY="$MICRON_TEST_BIN_DIR/Micron.app/Contents/MacOS/Micron" python3 tests/integration/editor-mcp.py
