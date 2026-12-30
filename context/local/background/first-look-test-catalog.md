# First look at the test catalog

2026-12-30, macOS, LrC 16.1 with the catalog open. One catalog, one run: early input to Phase 3, not its conclusions.
Method: system `sqlite3 -readonly` with `immutable=1`, and file listings. Size and mtime of `.lrcat`, `-wal` and `-shm` were unchanged.

## Sizes

| Item | Size |
|---|---|
| `.lrcat` | 4.7 GB |
| `.lrcat-wal` | 4 MB |
| `.lrcat-data` | 9.7 GB |
| `Previews.lrdata` | 1.3 GB |
| `Helper.lrdata` | 1.2 GB |
| `Smart Previews.lrdata` | 972 MB |
| `Sync.lrdata` | 96 MB |

Also present: an `Excire Search.excat` folder (788 KB), from a plug-in.

## Database

- WAL mode (header bytes 18-19 are `02 02`). `PRAGMA journal_mode` reports `delete` on an `immutable` connection, so read the header instead.
- 4096-byte pages, 1,219,871 pages, 50 free.
- `Adobe_images` has 319,868 rows, 533 of them virtual copies; `AgLibraryFile` has 319,335.
- Previews were reset for testing, so their size here is not typical (previously about 40 GB).
- A full `dbstat` scan took 11 s (cache state unknown).

| Table | MB | Unused bytes within pages |
|---|---|---|
| `Adobe_AdditionalMetadata` | 1633 | 11% |
| `Adobe_imageDevelopSettings` | 1113 | 34% |
| `Adobe_libraryImageDevelopHistoryStep` | 781 | 12% |
| `Adobe_imageDevelopBeforeSettings` | 217 | 25% |
| `AgMetadataSearchIndex` | 98 | 6% |

## `.lrcat-data`

A RocksDB database (`rocksdb_version=10.6.2` in its OPTIONS file). Nearly all of its size is in 40 `.blob` files.

## Implications to check

- XMP and develop settings are each larger than history here. The design calls XMP mostly inherent and does not list `Adobe_imageDevelopBeforeSettings`.
- Reading keys and value sizes through RocksDB could give per-item AI data sizes. To check: a read-only open that writes nothing while LrC runs, how keys link to photos, and the cost of building the RocksDB library.

## Further measurements

Same day, same method, LrC open.

- **Rebuild test:** `VACUUM INTO` a temporary copy (since deleted) gave 4,985 MB against 4,997 MB, a saving of 11 MB (0.2%). The 739 MB that `dbstat` reports as unused within pages is therefore not recoverable this way.
- **XMP** is already zlib-compressed (all 319,890 rows).
- **Largest columns:** XMP 1,399 MB, develop settings text 669 MB, history step text 618 MB, before-settings text 158 MB (73,570 rows).
- **History:** 550,805 steps across 319,816 photos; median 2 steps, 99th percentile 15, maximum 208. The top 10% of photos hold 32% of steps.
- **Recoverable history:** text of all but the latest step per photo is 370 MB. Milestone steps that LrC keeps would lower this.
- **Folders:** 4,712 in the catalog, 1,982 with history. Rolling history up by folder took 0.55 s.
