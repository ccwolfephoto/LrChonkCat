# LrChonkCat system design

Status: draft for review. Related: [requirements](../specifications/requirements.md), [interface](../interfaces/plugin-analyzer.md), [implementation plan](implementation-plan.md).

Statements marked **(unverified)** or `*` are assumptions not yet tested.

macOS comes first. Windows support is Phase 9, and the Windows notes below apply then.

## 1. Architecture

```
Lightroom Classic
  └─ LrChonkCat.lrplugin (Lua)
       │ catalog:getPath(), LrTasks.execute
       ▼
     chonkcat (Rust) ──reads──▶ .lrcat (copy or live) and sidecar folders
       │ writes a run folder: report.html, CSV, JSON, status
       ▼
  ├─ browser opens report.html
  └─ plugin reads status.txt and progress.txt
```

| Part | Location | Role |
|---|---|---|
| Plugin | `plugin/LrChonkCat.lrplugin/` | Menu, launch, progress, dialog. Binaries in `bin/macos/` and `bin/windows/`. |
| Core library | `analyzer/core/` | Catalog access, sizes, attribution, findings, report |
| CLI | `analyzer/cli/` | Argument handling around the core, so a Tauri shell could reuse the core later |

Crates: `rusqlite` with the `bundled` feature, which compiles SQLite with `dbstat` enabled, so no custom build is needed (tested on Apple silicon with rusqlite 0.44.0 and SQLite 3.55.0; Windows not yet tested), `rocksdb` for `.lrcat-data` (builds C++ and needs `libclang`), `serde`, `serde_json`, `clap`, `walkdir`, `anyhow`.

## 2. Decisions

| Decision | Chosen | Rejected, and why |
|---|---|---|
| Database access | External program | Lua in LrC: the SDK gives no database access |
| Language | Rust | Go: easier to learn, but `dbstat` support needs checking and a later Tauri window fits less well. Python: needs an interpreter, especially on Windows. |
| UI | Static HTML report | Tauri: more build and packaging work, plus a channel back to the plugin. LrView: poor graphics. |
| Charts | Vendored ECharts 6.1.0, inlined | CDN: breaks offline use and P1 |
| Data files | CSV and JSON for the user and tools; two small text files for the plugin | JSON for the plugin: the SDK has no documented parser. Generated Lua: means evaluating output. |

## 3. Flow

1. The user picks Library > Plug-in Extras > "Analyze Catalog Size" (`LrLibraryMenuItems`, as in the SDK sample `helloworld.lrdevplugin`).
2. A dialog offers snapshot or live mode, remembered in `LrPrefs`. From Phase 8 it also has checkboxes for the AI data, previews and history breakdowns, checked the first time and remembered. A skipped breakdown keeps its size in the footprint.
3. The plugin runs the analyzer with `LrTasks.execute` in an async task and shows progress from `progress.txt`.
4. The plugin opens `report.html`.

The tool is read-only: the plugin changes nothing in the catalog. The user acts on the report in LrC, for example by selecting a folder and clearing its history.

## 4. Reading the catalog

| | Snapshot (default) | Live (opt-in) |
|---|---|---|
| Reads | A temporary copy of `.lrcat` and `-wal` | The original `.lrcat` |
| WAL contents | Included | Ignored: results are as of the last checkpoint |
| Extra disk space | Up to catalog plus WAL | None |
| Consistency | Compare size and mtime around the copy, retry; optional `quick_check` | Compare size and mtime around the scan, retry, then flag |

**Snapshot.** Check free space first. The copy is the only database opened read-write. On macOS an APFS clone on the same volume should make this nearly free **(unverified)**, including for catalogs on external drives, where the temporary folder must be on that volume but outside the catalog folder. Windows does a full copy.

**Live.** Open with URI `immutable=1`, `SQLITE_OPEN_READ_ONLY` and `PRAGMA query_only`. SQLite then takes no locks, ignores the WAL and creates nothing. A plain `mode=ro` connection is not used: it can write to `-shm`, and it takes locks in a catalog that LrC is using. While idle LrC 16.1 holds no lock on the catalog file.

Live mode has two limits, both shown to the user:

- **Staleness.** The report header gives the mode, the main file's modification time and the pending `-wal` size. Recent imports and edits may be missing. The plugin skips folders it cannot find and reports the count.
- **Checkpoint during the scan.** Pages can be mixed, giving wrong numbers or a "database is malformed" error. The message says this concerns the read, not proven damage to the catalog, and suggests retrying or using snapshot mode. A longer scan makes this more likely.

## 5. Bloat types

| Group | Type | Measured from | Remedy |
|---|---|---|---|
| Catalog | Develop history | `Adobe_libraryImageDevelopHistoryStep`* | Clear History Steps (section 6), then Optimize Catalog |
| Catalog | XMP metadata copies (stored compressed) | `Adobe_AdditionalMetadata` | Normal cost per photo; report only |
| Catalog | Develop settings | `Adobe_imageDevelopSettings` | Normal cost per photo; report only |
| Catalog | Before-settings | `Adobe_imageDevelopBeforeSettings` | Report only; no remedy known |
| Catalog | Snapshots and virtual copies | snapshot and image tables* | Delete unused ones |
| Catalog | Free pages | freelist | Optimize Catalog |
| Catalog | Plug-in, publish, keyword, face data | related tables* | Remove unused plug-ins, services, keywords |
| Catalog | Rejected photos | flag in `Adobe_images`* | Remove from catalog |
| Catalog | Indexes and core photo records | `dbstat` | Inherent; shown so totals add up |
| Catalog | Unused space inside pages | `dbstat` unused | Not counted as purgeable |
| WAL | Uncheckpointed `-wal` | file size | Quit LrC normally |
| AI data | Denoise, Remove, masks and other results in `.lrcat-data` | RocksDB entries, section 8 | Delete unneeded AI edits, clear the history that refers to them, then Optimize Catalog and restart (section 8) |
| Previews | Standard and 1:1 previews | `Previews.lrdata`, `previews.db`* | Discard 1:1, lower size or quality |
| Previews | Orphaned previews | `previews.db`* against the catalog | Rebuild previews |
| Smart previews | All, and orphaned | `Smart Previews.lrdata`* | Discard where originals are online |
| Other | Helper, Sync and other `.lrdata` | folder size | Report only |
| Backups | Old backups | backups folder | Delete old ones |

Rules:

- Inherent data is not called bloat. "Purgeable" is always labeled an estimate.
- Unused space inside pages is not purgeable: on the test catalog, rebuilding the database saved 11 MB although 739 MB showed as unused ([notes](../background/first-look-test-catalog.md)). It appears in Database Details only.
- Findings are ranked by purgeable space. For history that is the steps LrC can clear, not the whole table.
- Rows can overlap (a rejected photo also has history). Size totals count each byte once, by table. Cross-cutting findings such as rejected photos are listed but not added to totals.
- Catalog space returns to disk only after Optimize Catalog.
- Reconciliation: `dbstat` page sizes plus free pages should match the file size. Show any remainder as "Unclassified".

## 6. History cleanup in LrC 16

Select photos in Grid, right-click > Clear History Steps. LrC 16 also offers a scheduled cleanup, according to Adobe's [Develop module help](https://helpx.adobe.com/lightroom-classic/desktop/process-and-develop-photos/develop-module-options.html) (not tested). Measured behavior ([spike notes](../background/previews-history-spike.md)):

| Choice | Keeps |
|---|---|
| Clear Develop History Steps Except Last | Import and Export steps, and the newest develop step |
| Clear All History Steps Except Last | The newest step only |

What this means for the design:

- Estimate purgeable bytes for both choices and show both. The bytes are those of the stored step text, which is less than the history table takes.
- No column marks the type of a step, so it is taken from the name. The Develop choice keeps steps whose names end with a date and time in parentheses, in any language. Measured for import, export, virtual copy and external edit steps; assumed for publish, print and tethered capture*.
- If no step has such a name, the Develop choice is not estimated.
- Advice says that "last" means newest, not current, and that clearing cannot be undone, so back up first.
- The space returns to the catalog file only after Optimize Catalog, whatever the confirmation says about exit.
- On LrC older than 16.0, the report says that bulk cleanup needs an upgrade.
- AI data goes only once nothing refers to it (section 8). A kept step may still refer to it*.
- LrC 16 reportedly has `catalog:getRecordDevelopHistory` and `catalog:recordDevelopHistory` ([third-party notes](https://github.com/jimjohnbeebe-jpg/LrC_Autonomous_Gateway/issues/362)). The 14.3 SDK, the newest we know of, does not document them. The plugin may read the setting if the function exists and mention it, never change it.

## 7. Analysis

- **Disk:** logical file sizes of `.lrcat`, `-wal`, `.lrcat-data`, each `.lrdata` folder and the backups folder (default location, or user-selected).
- **Tables:** `dbstat` in aggregate mode per table and index; page size, page count, freelist count, journal mode.
- **Folders:** stored bytes from history and XMP tables, joined image to folder and summed in SQL*. No per-photo results are written.
- **Previews by folder:** join `previews.db` to catalog images and sum by folder*. `previews.db` is read under the same read-only rules as the catalog.
- **Unknown schema:** still report file and table sizes, skip attribution and say so.
- **Scale:** aggregate in SQL, stream rows to the CSV writer, and never load blobs or whole results into memory. `quick_check` reads the whole database, so it runs only with `--verify`.

## 8. AI data in `.lrcat-data`

A RocksDB database, keyed by 32-digit digests that the develop settings, history, snapshots and before-settings refer to ([spike notes](../background/ai-data-spike.md)). The analyzer opens it read-only, directly, with RocksDB's log directed outside the folder.

| Kind | Identified by field | Share on the test catalog |
|---|---|---|
| Denoise | `OriginalInstanceDigest` | 70% |
| Remove, alternative results | `pm_patch_variation` | 18% |
| Remove, applied patches | `pm_patch` | 11% |
| Masks | `MaskDigest`, `pm_patch_mask` | 1% |
| Other | remaining fields | under 1% |

How it is counted:

- The analyzer reads the entries before the catalog, so an edit made during a run cannot make an entry look unreferenced.
- An entry has one kind, taken from the field names that refer to it, in the order of the table above.
- An entry counts in one folder: that of the first photo (lowest id) that refers to it. Unreferenced entries go under "Unknown folder".
- History cleanup releases what no current settings, snapshot, before-settings or newest history step refers to. That is the estimate for Clear All History Steps Except Last; the Develop choice is not estimated. The AI Data page shows this figure.
- The Denoise, Remove and mask findings count their whole size as purgeable, since the user can also remove the edit. This is an upper bound: data shared with snapshots or virtual copies was not tested. The advice also offers exporting those photos as JPEGs and deleting the raws; that this releases the AI data was not tested.
- Root folders whose names differ at most in case are shown by their full paths.

On the test catalog the whole analysis took 36 s with a peak of 109 MB of memory, and 432 MB of AI data was estimated purgeable.

| Level | Shows | Result |
|---|---|---|
| 1 | Total size and entry count | Go |
| 2 | Split by kind | Go |
| 3 | By folder, through the referring image | Go |
| 4 | Unreferenced entries | Possible; almost none found on the test catalog |

- Entries referenced only by history count toward what history cleanup can purge. This was confirmed on a scratch catalog: they were removed after history was cleared, the catalog optimized and LrC restarted.
- Entries that current settings refer to are not purgeable by history cleanup, including unused Remove variations.
- Unreferenced entries may just be waiting for Optimize Catalog and a restart, so the advice for them is to do that.
- Entries shared by several photos or history steps count once in totals.
- Level 4 is reported as low confidence and never leads to deleting anything.
- A field name the analyzer does not know is reported as "Other".
- The same data is included in catalog backups, so the backups page says so.
- RocksDB is offered under Apache 2.0 or GPLv2; we use Apache 2.0 and include its notice.

## 9. More from the `.lrdata` folders

| Source | Analysis |
|---|---|
| `Previews.lrdata` | By folder, through `previews.db`; standard against 1:1 (a level at full size); orphans; 1:1 previews of rejected or long-unedited photos |
| `root-pixels.db` | Its share of the preview total |
| `Smart Previews.lrdata` | By folder, through `AgDNGProxyInfo`; orphans; share whose originals are online |
| `Helper.lrdata` | Mostly a metadata search cache; size only |
| `Sync.lrdata` | Size only |

Discarding 1:1 previews frees space at once. The older single-file preview layout has not been seen; files that match no row are reported as "Other previews".

How it is counted:

- 1:1 means the levels Discard 1:1 Previews removes: in a preview that has a full-size level, those above the first level that reaches the standard preview size. Measured on the scratch catalog with a standard size of 1440: from an 8192 photo, levels up to 2048 stayed and 4096 and 8192 went; from a 5184 photo, levels up to 2592 stayed and 5184 went.
- `previews.db` stores `imageId` as a REAL.
- A smart preview's original is online if the file exists at the catalog's path for it. The file is not opened.
- Purgeable means 1:1 previews, smart previews with the original online, and previews of photos not in the catalog (low confidence: no way to remove those is known).
- `root-pixels.db` and `previews.db` belong to no folder.

On the test catalog the whole analysis took 35 s with a peak of 129 MB of memory.

## 10. Folder rollup

Edit history is summed over the folder tree as LrC shows it, from root folder down to subfolder.

- Each folder shows its **total** (including subfolders) and its **own** photos: purgeable bytes, bytes per photo, history bytes, step count, photos with history, average and largest bytes per photo, and share of the parent.
- Drill down by clicking a folder. Drill up with breadcrumbs or an "Up" control, back to all root folders.
- Folders are ranked by purgeable bytes. Total size mostly follows photo count, so it is not the default order.
- A one-line strip of the current folder's children, each as wide as its share, sits above a sortable table. The folder's own photos appear as one entry, so the parts add up to the total.
- A virtual copy counts in its master's folder. Photos with no resolvable folder go under "Unknown".
- Folders come from `AgLibraryRootFolder`, `AgLibraryFolder` and `AgLibraryFile`, joined to `Adobe_images`*.
- The whole folder tree with its totals goes into the HTML. Folders are the lowest level: the largest-photo figure shows whether one photo dominates, without listing photos.
- The same tree is built generically, so previews and AI data can use it where sizes can be attributed to folders.

## 11. Report

One self-contained HTML file with data, CSS and chart library inlined. From Phase 8 the tabs are Overview, Findings, AI Data, Previews, History and Database Details; Overview keeps only the first three findings.

1. **Overview:** pie of the total footprint by group, estimated purgeable size, findings ranked by purgeable size.
2. **Drill-down:** click through group, type, folder and subfolder, with breadcrumbs. Pies keep few slices and fold the rest into "Other". Folders use a one-line strip.
3. **Edit history:** bytes and step counts, distribution of steps per photo, the folder rollup (section 10), capture years, and age of steps if recorded.
4. **Previews:** standard, 1:1 and orphaned previews, and smart previews.
5. **Database Details:** sortable table of every table and index (category, rows, pages, total, payload, unused bytes, average row size, percent of file) with the SQL used, plus page size, freelist count and journal mode.

All drill-down data is aggregated by folder, so the file grows with the number of folders, not photos.

## 12. Risks

| # | Risk | Response |
|---|---|---|
| 1 | Copying an open catalog fails, especially on Windows, where SQLite's locks are mandatory | Try live mode, which should skip the locked byte page **(unverified)**; else analyze the latest backup zip, or run the CLI with LrC closed |
| 2 | The undocumented schema changes between LrC versions | Degrade to table sizes; record tested versions |
| 3 | The newest SDK (14.3) is older than the target LrC (16.1), and the catalog schema or SDK behavior may differ | Test plugin calls and schema on LrC 16.1; check for undocumented functions before calling them |
| 4 | Quoting and non-ASCII paths through `LrTasks.execute`, especially on Windows | Test early on macOS, and on Windows in Phase 9 |
| 5 | Unsigned binaries are blocked or flagged | See distribution |

## 13. Distribution

- macOS: universal binary (`lipo`), ad-hoc signed. Developer ID signing and notarization are postponed to Phase 10, because a misconfiguration of the Apple developer account prevents creating the certificate. Until then macOS blocks or may block the downloaded binary, and the install guide explains how to allow it.
- Windows: x64 build. Signing is optional at first; SmartScreen or antivirus warnings are possible.
- GitHub Actions builds both and packages one plugin zip with third-party license notices.
- A tag `vX.Y.Z` on `main` publishes that zip as a GitHub Release; the tag is the only source of the version.

## 14. Open questions

- Can LrC be installed on the Windows machine under the existing subscription (needed in Phase 9)?
- Can unused Remove variations be discarded while the Remove stays applied?
