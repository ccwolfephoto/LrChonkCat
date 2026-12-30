# LrChonkCat

A size analyzer for Adobe Lightroom Classic catalogs. It aims to show where the space goes, how much of it you can recover, and which folders are responsible.

> **Status: early development.** The plugin only shows a launch-check dialog; it does not analyze anything yet. Everything below describes what is planned.

To try the launch check, open **File > Plug-in Manager** in Lightroom Classic, click **Add**, choose `plugin/LrChonkCat.lrplugin`, then run **Library > Plug-in Extras > Analyze Catalog Size**.

## Planned features

- **One menu item** in Lightroom Classic that runs the analysis.
- **A graphical report** in your browser, viewable offline, with pie charts and drill-down.
- **A breakdown of bloat:** develop history, XMP copies, snapshots, free space, AI data, previews, smart previews and old backups, each with advice.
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
| 1 | Release pipeline |
| 2 | Spike: test assumptions about the catalog |
| 3 | Analyzer core |
| 4 | Report |
| 5 | Attribution by folder |
| 6 | Plugin runs the analyzer |
| 7 | Collections |
| 8 | Folder picker |
| 9 | Windows support |

## Documentation

- [Requirements](context/local/specifications/requirements.md)
- [System design](context/local/designs/system-design.md)
- [Plugin and analyzer interface](context/local/interfaces/plugin-analyzer.md)
- [Implementation plan](context/local/designs/implementation-plan.md)

## Development

To lint and test the plugin's Lua outside Lightroom:

```sh
brew install luajit luacheck
./scripts/check-lua.sh
```

The analyzer will need a Rust toolchain. The Lightroom Classic SDK is not included in this repository; download it from the [Adobe Developer Console](https://developer.adobe.com/console/servicesandapis) and unzip it under `context/reference-repos/`, which Git ignores.

## Author

Clinton C. Wolfe (ccwolfephoto)

## License

Copyright 2027 ccwolfephoto

Licensed under the [Apache License 2.0](LICENSE).

Adobe and Lightroom are trademarks of Adobe. This project is not affiliated with or endorsed by Adobe.
