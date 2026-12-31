# Sourced by the build scripts. RocksDB's Rust bindings are generated with libclang,
# which on macOS comes with Apple's developer tools but is not found by itself.
if [ "$(uname)" = Darwin ] && [ -z "${LIBCLANG_PATH-}" ]; then
    developer=$(xcode-select -p)
    for dir in "$developer/Toolchains/XcodeDefault.xctoolchain/usr/lib" "$developer/usr/lib"; do
        if [ -f "$dir/libclang.dylib" ]; then
            export LIBCLANG_PATH="$dir" DYLD_FALLBACK_LIBRARY_PATH="$dir"
            break
        fi
    done
fi
