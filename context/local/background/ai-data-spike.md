# Phase 1: AI data spike

2026-12-30, macOS, LrC 16.1, test catalog (9.7 GB `.lrcat-data`). Tools: [spikes/ai-data](../../../spikes/ai-data/).

## Format

- RocksDB written by 10.6.2; read here with the `rocksdb` crate 0.25.0 (RocksDB 11.8.1).
- One column family, `default`, bytewise key order, no compression.
- Values of 256 bytes or more are in blob files. Blob garbage collection is enabled.
- 20,754 entries, 9,903 MB of values against 9,905 MB of blob files, so there is almost no dead space now.
- Keys are 32 hex digits (one other key is RocksDB's own integrity entry).

## Link to the catalog

Keys appear as values of settings fields in develop settings, history, snapshots and before-settings. History text is zlib-compressed after a 4-byte length.

| Field | Entries | MB | Likely meaning |
|---|---|---|---|
| `OriginalInstanceDigest` | 1,293 | 6,951 | Denoise output |
| `pm_patch_variation` | 6,735 | 1,763 | Remove: alternative results (confirmed below) |
| `pm_patch` | 7,293 | 1,045 | Remove: applied patches (confirmed below) |
| `MaskDigest`, `pm_patch_mask` | 5,064 | 110 | Masks |
| `CompressedSettings` and others | about 370 | 35 | Settings and depth tables |

- Every entry of the two large value types is referenced. 99 small settings entries (31 KB in all) are not, besides RocksDB's own entry.
- "Denoise output" rests on co-occurrence: `Denoise` is in 99% of the settings rows holding `OriginalInstanceDigest`, and in no others.
- Referenced only by history: 1,444 entries, 412 MB. Clearing that history releases them (see the scratch catalog test).
- 19,060 entries belong to one image; 1,594 are shared by two or more.

## Safety

A read-only open changed no file in a copy (size, time and hash), with RocksDB's log directed elsewhere. With the default log setting, size and time did not change either. Reading the original while LrC had it open worked and changed no size or time.

## Cost

Reading all entries took 6 s; matching them to the catalog took 57 s in Python. A clean release build took 111 s on Apple silicon; the stripped tool is 6.7 MB. The build needs `libclang` (on this Mac: `LIBCLANG_PATH` and `DYLD_FALLBACK_LIBRARY_PATH` set to `/Library/Developer/CommandLineTools/usr/lib`).

## Levels

| Level | Result |
|---|---|
| 1, totals | Go |
| 2, by kind | Go |
| 3, by folder | Go: references give the image, and images give folders |
| 4, unreferenced | Possible, but almost nothing to find here |

## Scratch catalog test

Three raw photos, one AI edit each, measured on clones after every step ([snapshot.py](../../../spikes/ai-data/snapshot.py)). One run, on macOS with LrC 16.1.

| Step | AI entries | MB | Referred to by | History steps |
|---|---|---|---|---|
| Import | 0 | 0 | none | 3 |
| Subject mask on photo 1 | 1 | 0.03 | settings and history | 5 |
| Denoise on photo 2 | 2 | 14.1 | settings and history | 6 |
| Generative Remove on photo 3 (three variations) | 8 | 15.2 | settings and history (one small entry: neither) | 11 |
| Delete the mask, Denoise and Remove | 8 | 15.2 | history only | 14 |
| Clear history on each photo | 8 | 15.2 | none | 3 |
| Optimize Catalog, quit, reopen | 0 | 0 | none | 3 |

The counts leave out RocksDB's own integrity entry.

- Field meanings are confirmed by cause: Denoise adds `OriginalInstanceDigest` (14.1 MB); a mask adds `MaskDigest`; Remove with three variations adds one `pm_patch` (0.36 MB), two `pm_patch_variation` (0.73 MB together) and `pm_patch_mask`.
- Deleting an AI edit frees nothing while history refers to it.
- Clearing history removes the references but not the data.
- After Optimize Catalog and a restart, the entries were gone and `.lrcat-data` fell from 16 MB to 130 KB. Which of the two removed them was not measured.

## Still open

- Whether Optimize Catalog alone or the restart removes unreferenced entries.
- Whether unused Remove variations can be discarded while the Remove stays applied.
- Data shared by virtual copies or snapshots.
- A catalog whose entries are already in blob files: the scratch entries had not been flushed from RocksDB's log when last measured before removal.
