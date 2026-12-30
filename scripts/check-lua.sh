#!/bin/sh
# Lints the plugin, checks that it parses, and runs the smoke test.
# Needs: brew install luajit luacheck
set -eu
cd "$(dirname "$0")/.."

luacheck plugin tests
for file in plugin/LrChonkCat.lrplugin/*.lua; do
    luajit -bl "$file" >/dev/null
done
luajit tests/plugin/smoke.lua
