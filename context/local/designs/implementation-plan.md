# LrChonkCat implementation plan

Status: draft for review. Related: [requirements](../specifications/requirements.md), [system design](system-design.md), [interface](../interfaces/plugin-analyzer.md).

Each phase ends with its exit criteria met before the next starts. Each phase leaves `main` releasable: unfinished features are not exposed in the plugin.

## Phase 0: launch check

Proves only that LrC can load and launch our plugin. No analyzer, no external program, no data passed back, no catalog changes.

- [x] `plugin/LrChonkCat.lrplugin/` with `Info.lua` and one Library menu item.
- [x] The menu item shows a dialog with the plugin version and the catalog path (`catalog:getPath()`).
- [x] Load it through the Plug-in Manager in LrC 16.1.

Exit: the dialog appears on macOS with the right path.

## Phase 1: AI data spike

Finds out how deep the report on `.lrcat-data` can go. It is the largest item in the test catalog (9.7 GB) and a RocksDB database ([notes](../background/first-look-test-catalog.md)). The levels are those in the [system design](system-design.md), section 8.

Work on a copy until a read-only open is shown to write nothing.

- [x] Open a copy read-only with `rust-rocksdb`; list any file it creates or changes.
- [x] Record column families, key format, value sizes and the role of the `.blob` files.
- [x] Find how entries link to photos, such as through the digest columns in the catalog.
- [x] On a scratch catalog, compare before and after adding and removing a mask, Denoise and Remove, including whether the space is ever freed.
- [x] Try reading the original while LrC has it open.
- [x] Measure what the RocksDB library adds to build time and binary size.

Needs from the user: a scratch catalog, and the AI edits made in LrC.

Results: [spike notes](../background/ai-data-spike.md).

Exit: go or no-go for each of the four levels, and for reading while LrC is open; notes in `context/local/background/`; design documents updated.

## Phase 2: release pipeline

Releasing is continuous: any build of `main` may be released, at any time the user chooses. A release is made by pushing a tag `vX.Y.Z`; CI checks that the commit is on `main`, builds the zip with that version and publishes a GitHub Release. Other builds carry the latest released version and the commit, and are kept as CI artifacts.

- [x] CI that builds the plugin zip with a version number and runs the tests, including `scripts/check.sh`.
- [x] License notices and install guide in the zip, updated as features land.

- [x] Publish a GitHub Release from a version tag.

Exit: CI produces a zip that installs through the Plug-in Manager.

Exit met on macOS with LrC 16.1. `v0.1.0` was published from its tag.

## Phase 3: footprint report

A thin version from end to end: the plugin starts the analyzer, which measures the whole footprint and opens a report.

- [x] Rust workspace (`analyzer/core`, `analyzer/cli`) and a short Rust primer for the user.
- [x] Toolchain with both macOS targets (`rustup`; the Homebrew Rust on the development Mac has only Apple silicon). Done in CI only.
- [x] Run a trivial program from the plugin with `LrTasks.execute`, using paths with spaces and non-ASCII characters. Spaces checked in LrC; non-ASCII only outside it.
- [x] Snapshot and live modes, with the safety rules (S1, S3). Check APFS cloning, including a catalog on an external drive. An external drive is not tested.
- [x] File and folder sizes, `dbstat` statistics by category, `report.json`, `tables.csv`, status, progress, cancel.
- [x] Report: overview pie by group and type, and the advanced table view with its SQL.
- [x] Plugin: mode choice, launch, progress and cancel; open the report; show errors from `status.txt`.
- [x] CI builds of the macOS binary (universal), ad-hoc signed after `lipo` (Apple silicon does not run unsigned code). Developer ID signing and notarization are Phase 11.
- [x] When the analyzer does not start, the plugin says that macOS may have blocked it and points to the install guide.
- [x] Test a browser-downloaded zip, which macOS quarantines: record what is blocked and whether **Open Anyway** appears when LrC starts the analyzer; correct the [install guide](../../../packaging/INSTALL.md) to match.

Status: done ([results](../background/phase-3-checks.md)). Not tested: non-ASCII paths in LrC (checked only outside it), a catalog on an external drive, Edge, and a Mac that has never run the tool.

Exit: runs from LrC on the test catalog; table sizes match `dbstat` queries run with `sqlite3`; category totals reconcile with file sizes; read-only checks pass; the report opens offline in Safari and Chrome; a browser-downloaded zip runs by following the install guide. Edge and a fresh Mac are not tested.

## Phase 4: spike on previews and remaining assumptions

Test catalog: `var/test-cat/test-cat.lrcat` (ignored by Git). WAL mode and a live read while LrC is open are already confirmed ([notes](../background/first-look-test-catalog.md)).

- [x] LrC's locking behavior, checkpoint frequency and typical `-wal` size.
- [x] Map `Previews.lrdata`, `previews.db` and `Smart Previews.lrdata`, including both preview layouts.
- [x] Explore the rest of the schema: history, settings, snapshots, before-settings, folder tables; and what fills `Helper.lrdata`.
- [x] On a scratch catalog, run both Clear History Steps choices and Optimize Catalog; measure the effect on the `.lrcat` and `.lrcat-data` and identify milestone steps. Phase 1 showed only that clearing from the History panel releases AI data.
- [x] Time the attribution queries, the snapshot and a live scan.

Results: [spike notes](../background/previews-history-spike.md). The older preview layout and Publish steps are not tested.

Exit: time and memory targets; schema and timing notes in `context/local/background/`; design documents updated.

## Phase 5: AI data breakdown

As deep as Phase 1 showed to be possible.

- [x] Sizes by kind of AI data, then by folder.
- [x] AI data page in the report, with drill-down.

Exit: parts add up to the size of `.lrcat-data`, with any remainder shown; reading writes nothing to it.

Exit met on the test catalog. Entry counts by kind match the Phase 1 spike tools.

## Phase 6: previews breakdown

- [x] Standard, 1:1 and orphaned previews, and smart previews, by folder.
- [x] Previews page in the report.

Exit: parts add up to the folder sizes, with any remainder shown; spot checks against LrC agree.

Exit met: parts add up on the test and scratch catalogs, and the levels counted as 1:1 are the ones LrC removed when discarding them on the scratch catalog.

## Phase 7: catalog and history by folder

- [ ] Folder-level findings with advice, `findings.csv`, `folders.csv`.
- [ ] Edit history page, with recoverable space and size per photo.
- [ ] Folder rollup with drill-down and drill-up.
- [ ] Redacted mode.

Exit: fixture tests pass, including that each folder total equals its own photos plus its subfolders, and that the root total equals attributed history; spot checks against LrC agree; completes on a 20,000-image test catalog within target.

## Phase 8: collections

- [ ] Results dialog listing finding categories.
- [ ] CSV parser; chunked collection creation from the largest N folders per finding.
- [ ] Check that catalog folder paths work with `getFolderByPath`.

Exit: a collection holds the photos of the chosen folders.

## Phase 9: folder picker

Lets the user choose which folders to collect, such as one shoot, instead of only the largest N.

- [ ] Folder picker in the results dialog, with an option to include subfolders.
- [ ] Show each folder's photo count and size for the chosen finding, from `folders.csv`.

Exit: the collection holds exactly the chosen folders' photos; the picker stays responsive on a 20,000-image test catalog.

## Phase 10: Windows support

Until this phase, only macOS is supported. Code in earlier phases avoids macOS-only assumptions, such as path separators and shell quoting, where that costs little.

Needs from the user: the Windows machine, with LrC installed on it. It has no Adobe sign-in today; an existing subscription should cover a second computer.

Possible there without LrC, and at any earlier time: build the program, confirm `dbstat`, read a catalog copy, and simulate an open catalog with a script holding the locks that Phase 4 observes on macOS.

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

## Phase 11: signing and notarization

Postponed: a Developer ID Application certificate cannot be created because of a misconfiguration of the Apple developer account. Until then, users allow the analyzer by hand.

Needs from the user: the account fixed, and the certificate and notarization credentials added to GitHub as secrets.

- [ ] Sign with Developer ID and notarize the macOS binary in CI.
- [ ] Remove the Open Anyway steps from the install guide.

Exit: a browser-downloaded zip runs with no security override.
