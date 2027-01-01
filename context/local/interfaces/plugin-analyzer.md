# Plugin and analyzer interface

Status: draft, format version 2. Related: [system design](../designs/system-design.md).

## Command

```
chonkcat analyze --catalog <path.lrcat> --out <run-dir>
                 [--mode snapshot|live]    default: snapshot
                 [--backups-dir <path>]    default: "Backups" beside the catalog
                 [--redact]                replace paths and names in report files
                 [--verify]                run quick_check (slow)
                 [--skip-ai-data]          no AI data breakdown (Phase 8)
                 [--skip-previews]         no previews or smart previews breakdown (Phase 8)
                 [--skip-history]          no history breakdown (Phase 8)
```

`<run-dir>` is a new or empty folder for each run, outside the catalog folder. It may already hold `cancel`.

## Exit codes

| Code | `status.txt` code | Meaning |
|---|---|---|
| 0 | `ok` | Success |
| 0 | `ok_unstable` | Live mode: the catalog changed during every retry; results are flagged |
| 0 | `ok_partial` | Schema not recognized; sizes only, no attribution |
| 2 | `usage` | Bad arguments |
| 3 | `catalog_unreadable` | Missing, locked or not a catalog |
| 4 | `no_space` | Not enough room for a snapshot |
| 5 | `snapshot_unstable` | Could not get a consistent copy |
| 6 | `read_inconsistent` | SQLite reported corruption while reading |
| 7 | `cancelled` | User cancelled |
| 1 | `internal` | Anything else |

The plugin treats a missing `status.txt` as `internal`.

## Run folder

| File | Reader | Content |
|---|---|---|
| `status.txt` | plugin | Line 1: format version. Line 2: code. Line 3: message. Written last. |
| `progress.txt` | plugin | One line: `<percent> <phase>`. Replaced atomically. |
| `cancel` | analyzer | Created by the plugin to request a stop |
| `findings.csv` | user | One row per finding category |
| `tables.csv` | user | Per-table and per-index statistics |
| `report.html` | user | The report: aggregates by type and folder |
| `report.json` | tools | The report data, including `format_version` |

The plugin refuses a run whose format version it does not know. That version covers all files in the folder.

## CSV rules

RFC 4180, UTF-8 without BOM, header row, comma separator, fields quoted when needed. Sizes are integer bytes. The plugin reads no CSV file; it reads `status.txt` and `progress.txt` with `LrFileUtils.readFile`, which the SDK recommends over `io` for non-ASCII paths.

### findings.csv

| Column | Meaning |
|---|---|
| `finding_id` | Stable identifier, such as `develop_history` |
| `kind` | Group: `catalog`, `wal`, `ai_data`, `previews`, `smart_previews`, `other`, `backups` |
| `title` | Display name |
| `folder_count` | Folders affected; 0 if not applicable |
| `photo_count` | Number of photos affected; 0 if not applicable |
| `bytes` | Space used |
| `purgeable_bytes` | Estimate; empty if unknown |
| `confidence` | `high`, `medium`, `low` |
| `advice` | Steps the user can take; several steps are numbered, one to a line, and a line starting with `•` opens an alternative. Backing up first and restarting Lightroom afterwards apply to all, so the report says them once and no row repeats them |
| `consequences` | What those steps mean for the workflow and data |
| `gravity` | How serious the consequences are: `none`, `minor`, `moderate`, `permanent` |
| `actionable` | `false` if there is nothing for the user to do; the report lists these apart and does not count them as purgeable |

AI data has one finding for each kind: `ai_denoise`, `ai_remove`, `ai_variations`, `ai_masks`, `ai_other`, `ai_unreferenced` and `ai_overhead` (database files and overhead). Their sizes add up to `.lrcat-data`. If it cannot be broken down there is one finding, `ai_data`. Their `folder_count` counts folders holding that kind. For `ai_denoise`, `ai_remove`, `ai_variations` and `ai_masks`, `purgeable_bytes` is the whole size, assuming the edit is removed. `report.json` keeps the history cleanup figure in `ai`.

Previews have `preview_standard`, `preview_full` (1:1), `preview_orphaned`, `preview_other`, `preview_root_pixels` and `preview_database`, which add up to `Previews.lrdata`. Smart previews have `smart_online`, `smart_offline`, `smart_orphaned` and `smart_other`, which add up to `Smart Previews.lrdata`. Without a breakdown there are the findings `previews` and `smart_previews`.

In `report.json`, `ai` and `previews` each hold `kinds` and a `folders` tree, and are null without a breakdown. A note gives the reason, except in a redacted report.

The `develop_history` finding's `purgeable_bytes` is for Clear All History Steps Except Last, and its advice gives both choices. In `report.json`, `history` holds the three `history_kinds` and a `folders` tree, with `history_develop_known` false if the Develop choice could not be estimated.

A skipped breakdown gives the same single findings (`ai_data`, or `previews` and `smart_previews`). A skipped history breakdown leaves the `develop_history` finding with its size and no estimates. The report says what was not chosen, also when redacted.

### tables.csv

`name, type, table_name, category, rows, pages, total_bytes, payload_bytes, unused_bytes, avg_row_bytes, pct_of_file`

`rows` and `avg_row_bytes` are empty for indexes.

\* Unverified until Phase 4.
