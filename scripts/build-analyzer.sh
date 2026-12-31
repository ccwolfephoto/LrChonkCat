#!/bin/sh
# Builds the analyzer and puts it in the plugin folder.
# Usage: scripts/build-analyzer.sh [--universal]
# --universal builds for Apple silicon and Intel, which needs both Rust targets
# (rustup target add aarch64-apple-darwin x86_64-apple-darwin).
set -eu
cd "$(dirname "$0")/.."
. scripts/rust-env.sh

out=plugin/LrChonkCat.lrplugin/bin/macos
export MACOSX_DEPLOYMENT_TARGET=11.0
mkdir -p "$out"
if [ "${1-}" = --universal ]; then
    for target in aarch64-apple-darwin x86_64-apple-darwin; do
        cargo build --release --locked --manifest-path analyzer/Cargo.toml --target "$target"
    done
    lipo -create -output "$out/chonkcat" \
        analyzer/target/aarch64-apple-darwin/release/chonkcat \
        analyzer/target/x86_64-apple-darwin/release/chonkcat
else
    cargo build --release --locked --manifest-path analyzer/Cargo.toml
    cp analyzer/target/release/chonkcat "$out/chonkcat"
fi
# Apple silicon runs only signed code. This ad-hoc signature needs no certificate.
codesign --force --sign - "$out/chonkcat"
