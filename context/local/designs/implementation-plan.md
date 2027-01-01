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
- [x] CI builds of the macOS binary (universal), ad-hoc signed after `lipo` (Apple silicon does not run unsigned code). Developer ID signing and notarization are Phase 10.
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

## Phase 7: purgeable history

Shows how much edit history can be purged and in which folders, so the user can decide whether cleaning is worth it and where. The user purges in LrC; the tool only reports.

- [x] Estimate the space each Clear History Steps choice would purge, Develop and All, and show both ([system design](system-design.md), section 6).
- [x] "History" page: the folder tree with drill-down and drill-up, showing for each folder both estimates, history size and size per photo (section 10).
- [x] The develop history finding gets the estimates and its advice.
- [x] `--redact` covers the new page.

Exit: fixture tests pass, including that each folder total equals its own photos plus its subfolders, and that the root total equals attributed history; the estimates match what LrC removes on the scratch catalog; completes on a 20,000-image test catalog within target.

Status: built, and the fixture and 20,000-image tests pass. On the test catalog it gives 388 MB for All, as Phase 4 did, and 244 MB for Develop. On the scratch catalog, Develop removed 6 steps (7,102 bytes) and then All removed 5 more (4,590 bytes), matching the estimates. The first Develop rule, by English step names, was wrong about virtual copy and external edit steps and was replaced; publish, print and tethered capture steps are not tested. The full analysis of the test catalog peaks at 250 to 350 MB of memory, within the 500 MB target.

## Phase 8: UI tweaks

Changes to the plugin dialog and report, made once all the data is collected, so they cover the history page too.

### Choose what to analyze

The plugin dialog has three checkboxes, for the AI data, previews and history breakdowns. All are checked the first time, and the choice is remembered.

- [x] Analyzer: `--skip-ai-data`, `--skip-previews` and `--skip-history`, which leave out reading `.lrcat-data`, reading the preview folders' contents, and the history queries by folder.
- [x] Plugin: the three checkboxes, stored in `LrPrefs` and passed to the analyzer.
- [x] Report: hide the tab of a skipped breakdown, and say that it was not chosen and that the purgeable total leaves it out.

Skipping a breakdown does not remove its size: the footprint still measures every folder, and the total on disk and the Findings tab still count it. The overview's chart, table and top findings leave out unchosen AI data and previews. The report's headline gives the total analyzed, which leaves them out too, with the total on disk smaller beside it. "Previews" covers smart previews too. Without the history breakdown, the history finding keeps its table size and has no estimates.

Exit: in all eight combinations, run from LrC, the footprint totals agree; a skipped breakdown has no tab; its store or database is not opened or copied, and skipped history queries do not run.

### Say "purgeable"

Much of this space is freed only by deleting something, such as history steps or previews, so "recoverable" and "reclaimable" promise too much. Both become "purgeable".

- [x] Report text and advice, release notes, README and install guide, where the word means freeing space.
- [x] Code names, and the CSV column `reclaimable_bytes` becomes `purgeable_bytes`. This changes the output format, so the format version becomes 2 in the analyzer and plugin.
- [x] Requirements, system design and interface documents. Background notes are dated records and stay as written.

Exit: neither old word is left in the report, its output files or the user documents.

### Consequences of each finding

The findings table gets a "Consequences" column. "What you can do" holds only the steps to take. "Consequences" says what taking them means for the workflow and the data: what is lost, whether it can be rebuilt and at what cost, and what stops working until then.

- [x] Split the text of every finding in two, including the findings used when there is no breakdown.
- [x] Show the new column in the report, and add a `consequences` column to `findings.csv` (part of format version 2).
- [ ] Check each consequence in LrC on the scratch catalog, or say in the text that it is not certain.
- [x] Where there is nothing to do, say so, and leave no consequence implied.
- [x] List findings with nothing to do in a table of their own, below the others, with no consequences column.

Each consequence starts with an emoji and a short label for how serious it is, so that color is not the only signal:

| Mark | Meaning | Example |
|---|---|---|
| ⚪ None | Nothing to do, or nothing changes | Core photo records |
| 🟢 Minor | Lightroom rebuilds it by itself, with at most a short wait | Discarding 1:1 previews |
| 🟡 Moderate | Can be rebuilt, but takes real time, effort or connected drives, or limits work until then | Discarding smart previews of offline originals |
| 🔴 Permanent | Something is lost for good | Clearing history steps |

- [x] Grade every finding by its worst outcome, taking the higher grade when unsure.
- [x] Add a key to the report, and a `gravity` column to `findings.csv` with the values `none`, `minor`, `moderate` and `permanent`.

Exit: every finding has steps and consequences; no consequence text is left among the steps; the table is readable at a laptop's window width.

### Tabs

```
📊 Overview | 📋 Findings | 📁 AI Data | 📁 Previews | 📁 History | 🗃️ Database Details
```

- [x] Rename the tabs and add the icons, hidden from screen readers.
- [x] Move the findings table to its own Findings tab. Overview keeps the first three findings, most purgeable first, with a link to the rest.
- [x] Use the new names in the README and install guide.

Exit: each tab opens its page; the three findings on Overview match the top of the Findings tab; the tabs fit on one line at a laptop's window width.

### README

A rewrite for someone who has never seen the tool, ready for release. Done last in the phase, so that it shows the finished report.

- [ ] What the tool does and why to use it; that it is read-only; how to install and run it; how to read each tab; what purging costs; supported versions and known limits. Development notes go after all of that.
- [ ] Install steps in full, in the README itself:
  - download the plugin zip from the GitHub Releases page;
  - unzip it and keep the folder somewhere permanent, since LrC runs the plugin from there;
  - add it in LrC's Plug-in Manager and run it from the Library menu;
  - say that the analyzer is unsigned (not notarized by Apple), so macOS blocks it the first time, and give the security exception: **Open Anyway** in System Settings > Privacy & Security, then confirm and authenticate. Include the Terminal fallback for when that button is missing, and warn to allow only a zip from the Releases page.
- [ ] Keep these steps in agreement with the [install guide](../../../packaging/INSTALL.md), which ships in the zip.
- [ ] Replace the early-development status and planned features with what the tool does.
- [ ] Screenshots of the plugin dialog and the report, taken from the test catalog, with `--redact` for report pages. No photos appear in them.
- [ ] The user approves every screenshot before it is committed, and again if it is retaken. Drafts stay in `var/`, which Git ignores. The repository is public, so a pushed image is hard to withdraw.

Exit: a new user can install and run the tool from the README and the install guide alone; every committed screenshot has the user's approval.

## Phase 9: Windows support

Until this phase, only macOS is supported. Code in earlier phases avoids macOS-only assumptions, such as path separators and shell quoting, where that costs little.

Needs from the user: the Windows machine, with LrC installed on it. It has no Adobe sign-in today; an existing subscription should cover a second computer.

Possible there without LrC, and at any earlier time: build the program, confirm `dbstat`, read a catalog copy, and simulate an open catalog with a script holding the locks that Phase 4 observes on macOS.

- [ ] Plugin launch check and running the analyzer from LrC, with spaces and non-ASCII paths.
- [ ] Snapshot and live reads of an open catalog, given that SQLite's locks are mandatory on Windows.
- [ ] Build the x64 binary in CI (MSVC) and confirm `dbstat` works.
- [ ] Windows install notes; decide on signing.

Exit: the earlier phases' exit criteria are met on Windows.

## Testing

- A script builds synthetic fixture catalogs, including one with 20,000 images, the largest size used for scalability testing. No real photo data is committed.
- `cargo test` for the core.
- Read-only check, both modes, LrC closed: the catalog is byte-identical afterwards and no files appeared beside it.
- WAL fixture with uncheckpointed data: snapshot mode sees it, live mode reports it as pending.
- Manual LrC checklist per supported platform, including paths with spaces and non-ASCII characters.

## Phase 10: signing and notarization

Postponed: a Developer ID Application certificate cannot be created because of a misconfiguration of the Apple developer account. Until then, users allow the analyzer by hand.

Needs from the user: the account fixed, and the certificate and notarization credentials added to GitHub as secrets.

- [ ] Sign with Developer ID and notarize the macOS binary in CI.
- [ ] Remove the unsigned notice and Open Anyway steps from the install guide and README.

Exit: a browser-downloaded zip runs with no security override.
