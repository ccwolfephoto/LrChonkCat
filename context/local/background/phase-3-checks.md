# Phase 3 checks

2026-12-30, macOS, Apple silicon, test catalog (5.0 GB `.lrcat`, LrC closed).

| Check | Result |
|---|---|
| Time, snapshot and live | About 10 s each |
| Peak memory | 14 MB |
| Table sizes against `sqlite3` `dbstat` | All 441 tables and indexes agree, both modes |
| Catalog after both runs | `.lrcat` hash and `.lrcat-data` sizes and times unchanged; no new files beside it |
| Temporary copy afterwards | Removed |
| Report in headless Chrome | Renders, drill-down works, no console errors |
| Plugin with stand-ins for the SDK | Runs the built analyzer on paths with spaces, quotes and accented letters |

Findings: AI data 10.4 GB, catalog 5.0 GB, previews 2.6 GB, Helper and Sync 1.4 GB, smart previews 1.0 GB. Only free pages (176 KB) and backups are estimated as recoverable so far; this catalog has no backups folder.

Sizes are decimal (1 GB = 1,000,000,000 bytes), as Finder shows them.

## In Lightroom Classic

Run from the plugin on the test catalog (LrC 16.1, snapshot mode): finished in 12 s and the report opened. The progress bar first stayed at 30% for most of the run, because all table sizes were read in one query. They are now read one table at a time, which gives the same numbers; the longest pause is 2.5 s, and the bar was seen to move in LrC.

Live mode and cancel also work in LrC. Error messages from `status.txt` have only been checked with stand-ins.

A newly added Lua file gave "Could not load toolkit script" until LrC was restarted.

## Downloaded zip

The CI-built universal zip (`0.1.0-5fde139`), downloaded in a browser and run from LrC: macOS refused to run `chonkcat` ("Apple could not verify…"). **Open Anyway** appeared under Privacy & Security, followed by a second confirmation and authentication, after which the report opened. Later runs needed none of these steps. The install guide now says so. The Terminal command was not needed and has not been tried.

## Other checks by hand

The report works in Safari. The plugin works on paths with spaces. The plugin's "The analyzer did not run" message appeared when macOS blocked the analyzer. Not tested: non-ASCII paths in LrC, an external drive, Edge, and a Mac that has never run the tool.
