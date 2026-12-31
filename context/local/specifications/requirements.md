# LrChonkCat requirements

Status: draft for review. Related: [system design](../designs/system-design.md), [interface](../interfaces/plugin-analyzer.md), [implementation plan](../designs/implementation-plan.md).

## Purpose

Show a Lightroom Classic (LrC) user where Lightroom's disk space goes and what they can get back. That covers the catalog file and everything stored beside it: AI data, previews, smart previews, other folders and backups. Findings are ranked by recoverable space, not size.

The folder is the finest level of detail. Per-photo findings and lists are excluded because they are unlikely to scale.

## Goals

| ID | Requirement |
|---|---|
| G1 | One Library menu item runs the analysis from inside LrC. |
| G2 | The analyzer also runs from the command line without LrC. |
| G3 | Graphical report in the default browser, viewable offline. |
| G4 | The report shows the total footprint, with findings ranked by recoverable space. Data that is a normal cost of each photo is not presented as recoverable. |
| G5 | Overview pie chart with drill-down: group, bloat type, folder and subfolder. |
| G6 | Each bloat type shows size, estimated recoverable size, confidence, the steps to take and their consequences for the workflow and data. |
| G7 | Edit history has its own page: bytes and steps by folder and capture year, and the distribution of steps per photo as counts. |
| G8 | Edit history is summarized over the LrC folder tree, with drill-down and drill-up, showing recoverable size and size per photo. |
| G9 | Previews and smart previews have their own page and are never counted as catalog bloat. |
| G10 | Database Details view with per-table and per-index SQLite statistics and the SQL behind them. |
| G11 | Choice of snapshot analysis (default) or live read-only analysis. |
| G12 | The plugin dialog lets the user leave out the AI data breakdown or the previews breakdown. Both are included by default. Totals are complete either way. |

## Scale

Reference case, from the test catalog: about 320,000 images, a 4.7 GB `.lrcat` and 9.7 GB of `.lrcat-data`. Previews can reach 40 GB; the test catalog's were reset for testing and are 1.3 GB. The analyzer reads data for every photo but reports only totals. Time and memory targets are set after Phase 4 measurements.

## Platforms

- macOS (Apple silicon and Intel) first. Windows x64 is added in Phase 11; the design must not rule it out.
- LrC from Adobe Creative Cloud. The Mac App Store build is sandboxed and is not supported.
- The primary target is LrC 16.1. The minimum version is set after Phase 4; bulk history cleanup needs 16.0.
- The SDK is 14.3, the newest we know of. Anything it does not document is tested on LrC 16.1.

## Safety

- S1. The catalog and its sidecars are never written to, and no files are created beside them.
- S2. Nothing is deleted or optimized automatically. The tool only advises and creates collections.
- S3. Temporary catalog copies are removed after success, failure or cancellation. Copies left by a crash are removed at the next run.
- S4. The only catalog changes are collections the user asks for, made through the LrC SDK.

## Privacy

- P1. No network access.
- P2. Reports contain file paths and folder names. A redacted mode replaces them, for sharing.
- P3. No real catalog or photo data is committed to the repository.

## Later

- L1. The photos of folders worth attention can be put into LrC collections (Phase 9).
- L2. Choose any folder in the plugin dialog, with or without subfolders, and create a collection from its photos (Phase 10).

## Non-goals

- A desktop application window (Tauri).
- Modifying the catalog database directly, or clearing history or previews for the user.
- Analyzing the size of original photo files.
- Comparing reports over time.
