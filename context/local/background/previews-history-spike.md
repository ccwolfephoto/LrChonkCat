# Phase 4: previews, history cleanup and schema

2026-12-30, macOS, LrC 16.1. Test catalog (copies only) and a scratch catalog. Tools: [spikes/history-previews](../../../spikes/history-previews/).

## History cleanup

Grid, right-click > **Clear History Steps**, with two choices. Measured on five photos.

| Choice | Keeps, for each photo |
|---|---|
| Clear Develop History Steps Except Last | Import and Export steps, and the newest develop step |
| Clear All History Steps Except Last | Only the newest step |

- "Last" is the newest step, not the current one. A photo whose current step was older lost that step; it looked the same afterwards.
- Snapshots survive both.
- The confirmation says "Space will be freed up when Lightroom exits". The catalog file did not shrink at exit: the pages stayed free inside it until Optimize Catalog.
- **Not tested:** Publish and Print steps (assumed kept by the Develop choice), step names in other languages, AI data referred to by a kept Export step, and the automatic scheduled cleanup.

Estimate on the test catalog (550,805 steps, 648 MB of step text in an 819 MB table):

| Choice | Steps removed | Text removed |
|---|---|---|
| All except last | 230,989 | 388 MB |
| Develop except last | 106,245 | 255 MB |

## History schema

- `Adobe_libraryImageDevelopHistoryStep`: `image`, `name`, `dateCreated`, `text`. Index on `(image, dateCreated)`.
- The current step is `Adobe_imageDevelopSettings.historySettingsID`, which holds the step's `id_global`. It matched all 293,592 photos that have one; it is the newest step in all but 125.
- Folders: `Adobe_images.rootFile` > `AgLibraryFile.folder` > `AgLibraryFolder` (`parentId`, `pathFromRoot`) > `AgLibraryRootFolder.absolutePath`.

## Previews

- `Previews.lrdata` holds one file per level, `X/XXXX/<uuid>-<digest>_<long side>`, plus `previews.db` and `root-pixels.db`.
- All 10,647 files matched a `PyramidLevel` row with the same `fileSize`.
- `uuid` is `AgLibraryFile.id_global`; `ImageCacheEntry.imageId` is `Adobe_images.id_local`, which gives the folder.
- A 1:1 preview adds levels up to the full size (here 4096 and 8192): about 14 MB a photo. A level is full size when its long side equals the larger of `Pyramid.croppedWidth` and `croppedHeight`; small photos reach full size at ordinary levels.
- **Discard 1:1 Previews** freed the space at once.
- The older single-file preview layout was not seen.

## Smart previews

1,425 DNG files, each named by `AgDNGProxyInfo.fileUUID`, which is `AgLibraryFile.id_global`. So they can be summed by folder.

## Helper.lrdata

1.3 GB on the test catalog, nearly all `metadatahelper.db`: one table, `AgImagesMetadata`, with a row per image. It looks like a cache for metadata search. Whether LrC rebuilds it if removed is not tested.

## Open catalog

- While idle, LrC held no SQLite lock on the catalog file, only the usual lock on `-shm`.
- The write-ahead log reached about 4 MB. The catalog file was not written between its earlier save and LrC quitting, so live mode can miss a whole session's changes. Quitting checkpointed it and removed the log.

## Timing on the test catalog

| Query, summed by folder | Seconds |
|---|---|
| History, all steps | 0.5 |
| History, what each cleanup choice removes | 5 |
| XMP | 2.7 |
| Develop settings | 4.3 |
| Previews | 0.1 |

A snapshot is cloned in under 0.2 s and table sizes take about 10 s. Proposed targets for the reference catalog: a full report in under 60 s using under 200 MB of memory.
