# Plugin and analyzer interface

Status: draft, format version 1. Related: [system design](../designs/system-design.md).

## Command

```
chonkcat analyze --catalog <path.lrcat> --out <run-dir>
                 [--mode snapshot|live]    default: snapshot
                 [--backups-dir <path>]    default: "Backups" beside the catalog
                 [--redact]                replace paths and names in report files
                 [--verify]                run quick_check (slow)
                 [--skip-ai-data]          no AI data breakdown (Phase 7)
                 [--skip-previews]         no previews or smart previews breakdown (Phase 7)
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
| `findings.csv` | user; plugin from Phase 9 | One row per finding category |
| `folders.csv` | user; plugin from Phase 9 | One row per finding and folder. Written from Phase 8. |
| `tables.csv` | user | Per-table and per-index statistics |
| `report.html` | user | The report: aggregates by type and folder |
| `report.json` | tools | The report data, including `format_version` |

The plugin refuses a run whose format version it does not know. That version covers all files in the folder.

## CSV rules

RFC 4180, UTF-8 without BOM, header row, comma separator, fields quoted when needed. Sizes are integer bytes. The plugin reads files with `LrFileUtils.readFile`, which the SDK recommends over `io` for non-ASCII paths, and its parser must handle quoted fields with commas, quotes and line breaks.

### findings.csv

| Column | Meaning |
|---|---|
| `finding_id` | Stable identifier, such as `develop_history` |
| `kind` | Group: `catalog`, `wal`, `ai_data`, `previews`, `smart_previews`, `other`, `backups` |
| `title` | Display name |
| `folder_count` | Folders affected; 0 if not applicable |
| `photo_count` | Number of photos affected; 0 if not applicable |
| `bytes` | Space used |
| `reclaimable_bytes` | Estimate; empty if unknown |
| `confidence` | `high`, `medium`, `low` |
| `advice` | Steps the user can take |
| `consequences` | What those steps mean for the workflow and data (Phase 7) |
| `gravity` | How serious the consequences are: `none`, `minor`, `moderate`, `permanent` (Phase 7) |

AI data has one finding for each kind: `ai_denoise`, `ai_remove`, `ai_variations`, `ai_masks`, `ai_other`, `ai_unreferenced` and `ai_overhead` (database files and overhead). Their sizes add up to `.lrcat-data`. If it cannot be broken down there is one finding, `ai_data`. Their `folder_count` counts folders holding that kind, ahead of `folders.csv`.

Previews have `preview_standard`, `preview_full` (1:1), `preview_orphaned`, `preview_other`, `preview_root_pixels` and `preview_database`, which add up to `Previews.lrdata`. Smart previews have `smart_online`, `smart_offline`, `smart_orphaned` and `smart_other`, which add up to `Smart Previews.lrdata`. Without a breakdown there are the findings `previews` and `smart_previews`.

In `report.json`, `ai` and `previews` each hold `kinds` and a `folders` tree, and are null without a breakdown. A note gives the reason, except in a redacted report.

A skipped breakdown gives the same single findings (`ai_data`, or `previews` and `smart_previews`). The report says it was not chosen, also when redacted.

### folders.csv

| Column | Meaning |
|---|---|
| `finding_id` | Matches `findings.csv` |
| `folder_path` | Absolute folder path as stored in the catalog*, for `catalog:getFolderByPath` |
| `photo_count` | Affected photos directly in the folder |
| `bytes` | Space for those photos, excluding subfolders |
| `reclaimable_bytes` | Estimate of what can be recovered; empty if unknown |
| `max_photo_bytes` | Largest single photo's share |

Rows are grouped by finding, most recoverable first, then largest. No row describes a single photo. `--redact` does not apply to this file, because the plugin needs real paths, so it is not for sharing.

### tables.csv

`name, type, table_name, category, rows, pages, total_bytes, payload_bytes, unused_bytes, avg_row_bytes, pct_of_file`

`rows` and `avg_row_bytes` are empty for indexes.

\* Unverified until Phase 4.
