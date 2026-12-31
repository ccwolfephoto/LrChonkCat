# The analyzer

The Rust program behind the plugin. Its command line and output files are described in the [interface](../context/local/interfaces/plugin-analyzer.md).

Building needs `libclang`, for the RocksDB bindings. On macOS it comes with Apple's developer tools; point `cargo` at it once per shell, from the top of the repository (the build scripts do this themselves). The first build compiles RocksDB and takes a few minutes.

```sh
. scripts/rust-env.sh
cd analyzer
cargo run --release -- analyze --catalog /path/to/My.lrcat --out /tmp/report --mode live
open /tmp/report/report.html
```

## A short Rust primer

**Tools.** `cargo` does nearly everything: `cargo build` compiles, `cargo run` compiles and runs, `cargo test` runs the tests, `cargo clippy` suggests improvements and `cargo fmt` formats. Run them in this folder.

**Layout.** `Cargo.toml` is like a `package.json` or gemspec: name, dependencies (called *crates*) and build settings. `Cargo.lock` records the exact versions and is committed. This is a *workspace* of two crates: `core` (the library, which does the work) and `cli` (arguments only). Build output goes in `target/`.

**Reading the code.** Start at `run` in [core/src/lib.rs](core/src/lib.rs); it calls everything else in order.

| You see | It means |
|---|---|
| `let x = 1;` / `let mut x = 1;` | A variable that cannot change / can change |
| `&value` | Lend the value without giving it away. The compiler checks that loans do not outlive it. |
| `Option<T>` | Either `Some(value)` or `None`. There is no null. |
| `Result<T, E>` | Either `Ok(value)` or `Err(error)`. There are no exceptions. |
| `?` | If this is an error, return it now; otherwise carry on with the value. |
| `match` | A switch that must cover every case |
| `\|x\| x + 1` | A small unnamed function (closure) |
| `#[derive(...)]` | Generate the usual code for a type |
| `impl Drop` | Code that runs when a value goes out of scope. The temporary catalog copy is deleted this way. |

## Files

| File | Job |
|---|---|
| `core/src/lib.rs` | The order of a run |
| `core/src/snapshot.rs` | The temporary copy |
| `core/src/db.rs` | Table statistics, in snapshot or live mode |
| `core/src/disk.rs` | Folder sizes |
| `core/src/ai.rs` | AI data in `.lrcat-data`, by kind and folder |
| `core/src/previews.rs` | Previews and smart previews, by kind and folder |
| `core/src/folders.rs` | The folder tree both are added up over |
| `core/src/report.rs` | Findings and result files |
| `core/src/run_dir.rs` | Status, progress and cancel |
| `core/report/` | The report page and the bundled [ECharts](https://echarts.apache.org/) |
| `core/tests/analyze.rs` | Tests on made-up catalogs |

## Updating ECharts

Replace `echarts.min.js`, `LICENSE` and `NOTICE` in `core/report/vendor/` with those from the npm package `echarts`. The version there now is 6.1.0.
