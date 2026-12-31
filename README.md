# LrChonkCat

A disk space analyzer for Adobe Lightroom Classic. It aims to show where Lightroom's disk space goes, how much of it you can get back, and which folders are responsible.

> **Status: early development.** On macOS the plugin reports the disk space used by the catalog, its tables and the folders beside it, and breaks AI data, previews and smart previews down by kind and folder. It does not yet estimate what you can recover from catalog history. Some of what follows is still planned.

To try it, follow the [install guide](packaging/INSTALL.md) with a zip from [Releases](https://github.com/ccwolfephoto/LrChonkCat/releases), or add `plugin/LrChonkCat.lrplugin` from a clone of this repository.

## Planned features

- **One menu item** in Lightroom Classic that runs the analysis.
- **A graphical report** in your browser, viewable offline, with pie charts and drill-down.
- **The whole footprint:** AI data, the catalog file, previews, smart previews and backups, ranked by what you can recover.
- **Folder summaries** over your Lightroom folder tree. Folders are the finest level of detail.
- **An advanced view** with per-table and per-index SQLite statistics and the SQL behind them.
- **Later:** collections and a folder picker, to act on what the report finds.

## How it will work

A small Lua plugin starts a Rust program, which reads the catalog and writes an HTML report.

```
Lightroom Classic ─▶ plugin (Lua) ─▶ analyzer (Rust) ─▶ report in your browser
```

The analyzer works on a temporary copy of the catalog by default. An optional live mode reads the catalog file directly, without the most recent changes that Lightroom has not yet written into it.

## Safety and privacy

- The analyzer never writes to your catalog or the files beside it.
- Nothing is deleted or optimized for you.
- No network access.
- Reports contain folder names and paths. Check them before sharing.

## Platforms

| Platform | Status |
|---|---|
| macOS (Apple silicon and Intel) | First target |
| Windows x64 | Later |

The target is Lightroom Classic 16.1. The minimum supported version is not yet decided. The Mac App Store build is not supported.

## Roadmap

| Phase | Work |
|---|---|
| 0 | Plugin launch check |
| 1 | Spike: AI data |
| 2 | Release pipeline |
| 3 | Footprint report, run from the plugin |
| 4 | Spike: previews and other assumptions |
| 5 | AI data breakdown |
| 6 | Previews breakdown |
| 7 | Catalog and history by folder |
| 8 | Collections |
| 9 | Folder picker |
| 10 | Windows support |
| 11 | macOS signing and notarization |

## Documentation

- [Requirements](context/local/specifications/requirements.md)
- [System design](context/local/designs/system-design.md)
- [Plugin and analyzer interface](context/local/interfaces/plugin-analyzer.md)
- [Implementation plan](context/local/designs/implementation-plan.md)

## Development

To test everything outside Lightroom, and to build the analyzer and a zip in `dist/`:

```sh
brew install luajit luacheck
./scripts/check.sh
./scripts/build-analyzer.sh
./scripts/package.py
```

To release, tag a commit on `main` and push the tag. CI does the rest.

```sh
git tag v0.1.0 origin/main
git push origin v0.1.0
```

The analyzer needs a Rust toolchain; see [analyzer/README.md](analyzer/README.md). The Lightroom Classic SDK is not included in this repository; download it from the [Adobe Developer Console](https://developer.adobe.com/console/servicesandapis) and unzip it under `context/reference-repos/`, which Git ignores.

## Author

Clinton C. Wolfe (ccwolfephoto)

## License

Copyright 2027 ccwolfephoto

Licensed under the [Apache License 2.0](LICENSE).

Adobe and Lightroom are trademarks of Adobe. This project is not affiliated with or endorsed by Adobe.
