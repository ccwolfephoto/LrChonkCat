# LrChonkCat implementation plan

Status: draft for review. Related: [requirements](../specifications/requirements.md), [system design](system-design.md), [interface](../interfaces/plugin-analyzer.md).

Each phase ends with its exit criteria met before the next starts. Each phase leaves `main` releasable: unfinished features are not exposed in the plugin.

## Phase 0: launch check

Proves only that LrC can load and launch our plugin. No analyzer, no external program, no data passed back, no catalog changes.

- [x] `plugin/LrChonkCat.lrplugin/` with `Info.lua` and one Library menu item.
- [x] The menu item shows a dialog with the plugin version and the catalog path (`catalog:getPath()`).
- [x] Load it through the Plug-in Manager in LrC 16.1.

Exit: the dialog appears on macOS with the right path.

## Phase 1: release pipeline

Releasing is continuous: any build of `main` may be released, at any time the user chooses.

- [ ] CI that builds the plugin zip with a version number and runs the tests, including `scripts/check-lua.sh`.
- [ ] License notices and install guide in the zip, updated as features land.

Exit: CI produces a zip that installs through the Plug-in Manager.

## Phase 2: spike

Throwaway experiments to test the assumptions the design rests on.

Test catalog: `var/test-cat/test-cat.lrcat` (ignored by Git).

- [ ] Snapshot and live reads of a catalog that LrC has open.
- [ ] LrC's journal mode, locking behavior, checkpoint frequency and typical `-wal` size.
- [ ] Explore the schema: history, XMP, settings, snapshots, folder tables, `previews.db`, `.lrcat-data`.
- [ ] Map `.lrcat-data`: layout, file types, links to develop settings and history. Compare before and after adding and removing a mask, Denoise and Remove, on a scratch catalog.
- [ ] Map `Previews.lrdata` and `Smart Previews.lrdata`, including both preview layouts.
- [ ] Add the 16.1 SDK to `context/reference-repos/` and re-check the SDK calls in the design.
- [ ] On a scratch catalog, run both Clear History Steps choices and Optimize Catalog; measure the effect on the `.lrcat` and `.lrcat-data` and identify milestone steps.
- [ ] Time `dbstat`, the attribution queries, the snapshot, and a live scan.
- [ ] From the Phase 0 plugin, run a trivial program with `LrTasks.execute`, using paths with spaces and non-ASCII characters.
- [ ] Check APFS cloning for a catalog on an external drive.

Exit: go or no-go on each read mode; time and memory targets; schema and timing notes in `context/local/background/`; design documents updated.

## Phase 3: analyzer core

- [ ] Rust workspace (`analyzer/core`, `analyzer/cli`) and a short Rust primer for the user.
- [ ] Both read modes, with the safety rules (S1, S3).
- [ ] Toolchain with both macOS targets (`rustup`; the Homebrew Rust on the development Mac has only Apple silicon).
- [ ] CI builds of the macOS binary (universal), with Developer ID signing and notarization.
- [ ] File and folder sizes, `dbstat` statistics, `report.json`, `tables.csv`, status, progress, cancel.

Exit: table sizes match `dbstat` queries run with `sqlite3` on a test database; read-only checks pass; the packaged binary runs on a fresh Mac.

## Phase 4: report

- [ ] Overview pie, drill-down, findings list and advice.
- [ ] Advanced view with SQL.
- [ ] Redacted mode.

Exit: opens offline in Safari, Chrome and Edge; category totals reconcile with file sizes.

## Phase 5: attribution

- [ ] Folder-level findings, `findings.csv`, `folders.csv`.
- [ ] Edit history and previews pages.
- [ ] Folder rollup with drill-down and drill-up.

Exit: fixture tests pass, including that each folder total equals its own photos plus its subfolders, and that the root total equals attributed history; spot checks against LrC agree; completes on a 20,000-image test catalog within target.

## Phase 6: plugin runs the analyzer

One direction only: the plugin starts the analyzer and opens the report. It reads just `status.txt` and `progress.txt`.

- [ ] Mode choice, launch, progress and cancel.
- [ ] Open `report.html` in the default browser; show errors from `status.txt`.

Exit: end to end on macOS with a 20,000-image test catalog.

## Phase 7: collections

- [ ] Results dialog listing finding categories.
- [ ] CSV parser; chunked collection creation from the largest N folders per finding.
- [ ] Check that catalog folder paths work with `getFolderByPath`.

Exit: a collection holds the photos of the chosen folders.

## Phase 8: folder picker

Lets the user choose which folders to collect, such as one shoot, instead of only the largest N.

- [ ] Folder picker in the results dialog, with an option to include subfolders.
- [ ] Show each folder's photo count and size for the chosen finding, from `folders.csv`.

Exit: the collection holds exactly the chosen folders' photos; the picker stays responsive on a 20,000-image test catalog.

## Phase 9: Windows support

Until this phase, only macOS is supported. Code in earlier phases avoids macOS-only assumptions, such as path separators and shell quoting, where that costs little.

Needs from the user: the Windows machine, with LrC installed on it. It has no Adobe sign-in today; an existing subscription should cover a second computer.

Possible there without LrC, and at any earlier time: build the program, confirm `dbstat`, read a catalog copy, and simulate an open catalog with a script holding the locks that Phase 2 observes on macOS.

- [ ] Plugin launch check and running the analyzer from LrC, with spaces and non-ASCII paths.
- [ ] Snapshot and live reads of an open catalog, given that SQLite's locks are mandatory on Windows.
- [ ] Build the x64 binary in CI (MSVC) and confirm `dbstat` works.
- [ ] Check catalog folder paths with `getFolderByPath`, and collection creation.
- [ ] Windows install notes; decide on signing.

Exit: the earlier phases' exit criteria are met on Windows.

## Testing

- A script builds synthetic fixture catalogs, including one with 20,000 images, the largest size used for scalability testing. No real photo data is committed.
- `cargo test` for the core.
- Read-only check, both modes, LrC closed: the catalog is byte-identical afterwards and no files appeared beside it.
- WAL fixture with uncheckpointed data: snapshot mode sees it, live mode reports it as pending.
- Manual LrC checklist per supported platform, including paths with spaces and non-ASCII characters.
