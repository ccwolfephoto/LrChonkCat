# LrChonkCat

A disk space analyzer for Adobe Lightroom Classic. It shows where Lightroom's disk space goes, how much of it you could purge, which folders hold it, and what purging it would cost you.

## Motivation

I am a dance photographer, splitting my time between in-studio shoots and performance photography.  My main catalog has about 180K images and is 12GB when zipped for backup. It takes 25 minutes to optimize and compress for backup - so "backup on exit" becomes impractical if I am switching catalogs. Painful backup means infrequent backup, and infrequent backup means unacceptable risk.

Why is my catalog so big? What can I do?

Splitting is one obvious answer, but I need global search. I'd at least like to make an informed decision, and find out if there is gross waste.

# Introducing LrChonkCat

A catalog that has been in use for years grows in places you cannot easily see: AI data from Denoise, Remove and masks, previews, smart previews, and develop history. LrChonkCat measures them (on a throwaway copy of your catalog by default) and writes a report that opens in your browser.

You can use the report to explore exactly **what** is taking up space, and **where** it is coming from (which folder).

I've found the folder browsing to be the most insightful tool.

In adition, LrChonkCat will make suggestions (findings) that you may choose to follow. **LrChonkCat only makes suggestions in a HTML report. It takes no action on its own:** it never changes or deletes anything. If you decide to follow a suggestion, you carry out its steps yourself, by hand, in Lightroom.

> [!CAUTION]
> **You may choose to act on LrChonkCat's suggestions entirely at your own risk.** Many of the suggestions are destructive: they permanently delete edits, history, previews or even original photos, and cannot be undone. Read each one carefully, with its consequences, and make sure you understand it fully before you manually follow the instructions. If in doubt, do not do it. Back up your catalog **and your photos** first, and try it on a few photos before many.
>
> The suggestions have not all been thoroughly tried in Lightroom, may not be appropriate in all situations, and the figures are estimates. LrChonkCat comes with no warranty of any kind; see the [license](LICENSE).

## What it does not do

- **It does not address splitting catalogs.** Splitting your catalog is probably the best thing you can do to shrink your footprint, but LrChonkCat has no idea about your subject matter or shooting habits.

- **It is read-only.** It never changes, deletes or optimizes anything in your catalog or the files beside it. You act on the report yourself, in Lightroom.

- **It does not use AI itself.** While LrChonkCat was created using AI, its analytic process is entirely offline, local, and deterministic. It's just Rust, and it's open-source. It "only" looks at your catalog files, not your images.

- **It does not use the network.** The report is a single file that works offline.

- **It does not measure your photo files.** It measures the catalog and what Lightroom keeps beside it.

## Install

You need macOS and Lightroom Classic from Adobe Creative Cloud.

1. Open the [Releases page](https://github.com/ccwolfephoto/LrChonkCat/releases) and, under the latest release, download the file named `LrChonkCat-….zip`.
2. Unzip it and move the folder somewhere you will keep it. Lightroom runs the plugin from there, so do not leave it in Downloads if you clear that out.
3. In Lightroom Classic, open **File > Plug-in Manager** and click **Add**.
4. Choose `LrChonkCat.lrplugin` inside the folder.

### Allow the analyzer to run

The analyzer program inside the plugin is **not signed with an Apple Developer ID or notarized by Apple**, so macOS blocks it the first time. Only allow it if you downloaded the zip from this project's [Releases page](https://github.com/ccwolfephoto/LrChonkCat/releases).

1. In Lightroom, run **Library > Plug-in Extras > Analyze Catalog Size**. macOS says that “chonkcat” was not opened. Click **Done**, not **Move to Trash**.

   <img src="docs/images/macos-not-opened.png" alt="macOS message: chonkcat Not Opened, with the buttons Move to Trash and Done" width="260">

   Lightroom then says that the analyzer did not run. Click **OK**.

   <img src="docs/images/macos-did-not-run.png" alt="Lightroom message: The analyzer did not run" width="260">

2. Open **System Settings > Privacy & Security** and scroll down to **Security**. Next to the message about `chonkcat`, click **Allow Anyway**. Some versions of macOS call this button **Open Anyway**.

   <img src="docs/images/macos-security.png" alt="The Security section: chonkcat was blocked to protect your Mac, with the button Allow Anyway" width="560">

3. macOS asks whether to open “chonkcat”. If it does not ask by itself, run **Analyze Catalog Size** again. Click **Open Anyway**.

   <img src="docs/images/macos-open.png" alt="macOS message: Open chonkcat? with the buttons Move to Trash, Open Anyway and Done" width="260">

4. Confirm with Touch ID, or click **Use Password…** and enter an administrator’s name and password.

   <img src="docs/images/macos-authenticate.png" alt="macOS asks for Touch ID or a password" width="260">

5. Run **Analyze Catalog Size** again, if the report has not opened.

You only do this once: later runs need none of these steps. A new version of the plugin is likely to need it again.

### To Update

To update, remove LrChonkCat in the Plug-in Manager and add the new version. To uninstall, remove it there and delete the folder.

## Run it

In the Library module, choose **Library > Plug-in Extras > Analyze Catalog Size**.

<img src="docs/images/dialog.png" alt="The plugin dialog, with sections for how to analyze and what to analyze" width="550">

**How to analyze:**

- **Analyze a temporary copy** (recommended) includes your most recent changes. The copy is deleted afterwards. It may need free disk space.
- **Read the catalog file directly** makes no copy, but misses changes that Lightroom has not yet written into the file.

**What to analyze:** AI data, previews and smart previews, and develop history are each optional, and your choice is remembered. Leaving out AI data saves the most time. On a catalog with 21 GB of data, a full run took about 35 seconds, and about 12 without AI data.

Click **Analyze**. The report opens in your browser.

## Read the report

![The Overview tab: totals, a donut chart of where the space goes and a table of the same figures](docs/images/overview.png)

At the top:

- **Total analyzed** is the size of what this run looked into.
- **Purgeable at most** is an upper estimate of what you could free. Much of it means giving something up.
- **Total on disk** includes what you chose not to analyze.

| Tab | What it shows |
|---|---|
| 📊 Overview | A chart of where the space goes, and the three findings with the most to purge. Click a slice to see what is in it. |
| 📋 Findings | Every kind of data: its size, how much is purgeable, the steps to purge it and their consequences. Data there is nothing to do about is listed separately. |
| 📁 AI Data | Denoise, Remove, masks and other AI data, by kind and folder. |
| 📁 Previews | Standard and 1:1 previews and smart previews, by kind and folder. |
| 📁 History | What each **Clear History Steps** choice would remove, by folder. |
| 🗃️ Database Details | Size and row count of every table and index in the catalog, with the SQL used. |

On the three folder tabs, each column is a folder, as wide as its share and colored by the kinds of data in it. Point at one for its sizes, and click one to see its subfolders.

**Findings:**

![The Findings tab: sizes, steps and consequences for Denoise and Remove](docs/images/findings.png)

**AI Data:**

![The AI Data tab: sizes by kind, and a column for each folder](docs/images/ai.png)

**Previews:**

![The Previews tab: sizes by kind of preview, and a column for each folder](docs/images/previews.png)

**History:**

![The History tab: what each Clear History Steps choice would remove, by folder](docs/images/history.png)

**Database Details:**

![The Database Details tab: size and row count of each table and index](docs/images/database.png)

Folder names in these pictures are replaced with numbers.

## What purging costs

**Back up your catalog before you act on the report.** Each finding is marked by the worst that can happen:

| Mark | Meaning |
|---|---|
| ⚪ None | Nothing to do, or nothing changes |
| 🟢 Minor | Lightroom rebuilds it, with at most a short wait |
| 🟡 Moderate | It can be rebuilt with time, effort or connected drives |
| 🔴 Permanent | Something is lost for good |

Much of the largest space is usually 🔴. Turning off Denoise, deleting Remove edits or masks, and clearing history give up work that you may not be able to get back. Some findings offer to keep the look of a photo as a JPEG and delete the raw file. That deletes your original: copy it elsewhere first if you may ever want it.

The space inside the catalog returns only after **File > Optimize Catalog**. AI data also needs Lightroom to be restarted.

## Supported versions and known limits

- **macOS only.** Windows is planned.
- **Lightroom Classic 16.1** is the version it has been tested with. **Clear History Steps** needs 16.0 or later. The Mac App Store build is not supported.
- The release is built for Apple silicon and Intel, and has been tested on Apple silicon.
- Adobe does not document the catalog's layout. A future version could change it, and then the report may show total sizes without breakdowns.
- Purgeable figures are estimates. The AI figures assume you remove the edit, and have not been tested for photos with snapshots or virtual copies.
- The history estimate has not been tested with publish, print or tethered capture steps.
- Backups are measured only in the `Backups` folder beside the catalog.
- A catalog on an external drive has not been tested.
- Check the menu and filter names in the report's steps against your version of Lightroom.

## Privacy

A report contains your folder names and paths. Check it before you share it.

## Development

A Lua plugin starts a Rust program, which reads the catalog and writes the report.

```
Lightroom Classic ─▶ plugin (Lua) ─▶ analyzer (Rust) ─▶ report in your browser
```

To test everything outside Lightroom, and to build the analyzer and a zip in `dist/`:

```sh
brew install luajit luacheck
./scripts/check.sh
./scripts/build-analyzer.sh
./scripts/package.py
```

To use a clone in Lightroom, build the analyzer, then add `plugin/LrChonkCat.lrplugin` in the Plug-in Manager.

To release, tag a commit on `main` and push the tag. CI does the rest.

```sh
git tag vX.Y.Z origin/main
git push origin vX.Y.Z
```

The analyzer needs a Rust toolchain; see [analyzer/README.md](analyzer/README.md). The Lightroom Classic SDK is not included in this repository; download it from the [Adobe Developer Console](https://developer.adobe.com/console/servicesandapis) and unzip it under `context/reference-repos/`, which Git ignores.

Design documents: [requirements](context/local/specifications/requirements.md), [system design](context/local/designs/system-design.md), [plugin and analyzer interface](context/local/interfaces/plugin-analyzer.md) and [implementation plan](context/local/designs/implementation-plan.md).

## Author

Clinton C. Wolfe (ccwolfephoto)

Created with Claude Code using the Claude Sonnet 5.6 model.

## License

Copyright 2027 ccwolfephoto

Licensed under the [Apache License 2.0](LICENSE).

Adobe and Lightroom are trademarks of Adobe. This project is not affiliated with or endorsed by Adobe.
