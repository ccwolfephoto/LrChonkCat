#!/bin/sh
# Lints and tests the analyzer, the plugin and the package.
# Needs: Rust, python3, sqlite3, and brew install luajit luacheck
set -eu
cd "$(dirname "$0")/.."
. scripts/rust-env.sh

manifest=analyzer/Cargo.toml
cargo fmt --manifest-path "$manifest" --all --check
cargo clippy --locked --manifest-path "$manifest" --all-targets -- -D warnings
cargo test --locked --manifest-path "$manifest"
# The smoke test runs this build from the plugin.
cargo build --locked --release --manifest-path "$manifest"

luacheck plugin tests
for file in plugin/LrChonkCat.lrplugin/*.lua; do
    luajit -bl "$file" >/dev/null
done
luajit tests/plugin/smoke.lua
python3 -B -m unittest discover -s tests/package
