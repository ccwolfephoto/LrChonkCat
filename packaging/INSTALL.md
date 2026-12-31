# Installing LrChonkCat

LrChonkCat is in early development. It reports how much disk space the catalog and the folders beside it use, and shows AI data and previews by kind and folder, with an estimate of what you can recover from them. It does not yet estimate that for history.

Tested with Lightroom Classic 16.1 on macOS. Windows has not been tested.

## Install

1. Unzip the download and move the folder somewhere you will keep it. Lightroom runs the plugin from there.
2. In Lightroom Classic, open **File > Plug-in Manager** and click **Add**.
3. Choose `LrChonkCat.lrplugin` inside the folder.
4. In the Library module, run **Library > Plug-in Extras > Analyze Catalog Size**, choose how to read the catalog and click **Analyze**. The report opens in your browser.

The catalog is only read. Reports include folder paths, so check them before sharing.

## If macOS blocks the analyzer

The analyzer is not signed with an Apple Developer ID or notarized, so macOS may refuse to run it. Only allow it if you downloaded the zip from this project's [Releases page](https://github.com/ccwolfephoto/LrChonkCat/releases).

**Open Anyway:**

1. Run **Analyze Catalog Size** once. macOS says that it could not verify that “chonkcat” is free of malware. Click **Done**, not **Move to Trash**.
2. Open **System Settings > Privacy & Security** and scroll down to **Security**.
3. Next to the message about `chonkcat`, click **Open Anyway**.
4. Confirm when asked again, then authenticate with your password or Touch ID.
5. Run **Analyze Catalog Size** again.

You only do this once: later runs need none of these steps. A new version of the plugin is likely to need it again.

**If there is no Open Anyway button**, remove the download mark from the plugin folder. In Terminal, type the following with a space at the end, drag `LrChonkCat.lrplugin` onto the window, and press Return:

```sh
xattr -dr com.apple.quarantine 
```

You may need to do this again after installing an update.

## Update

In the Plug-in Manager, select LrChonkCat and click **Remove**, then add the new version as above.

## Uninstall

Click **Remove** in the Plug-in Manager, then delete the folder.

## License

Apache License 2.0, in the `LICENSE` file. Licenses of included third-party software are in `THIRD-PARTY-NOTICES.txt`.
