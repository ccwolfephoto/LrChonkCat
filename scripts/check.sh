#!/bin/sh
# Lints the plugin, checks that it parses, runs the smoke test and tests the package.
# Needs: python3, and brew install luajit luacheck
set -eu
cd "$(dirname "$0")/.."

luacheck plugin tests
for file in plugin/LrChonkCat.lrplugin/*.lua; do
    luajit -bl "$file" >/dev/null
done
luajit tests/plugin/smoke.lua
python3 -B -m unittest discover -s tests/package
