# Installing LrChonkCat

LrChonkCat shows how much disk space the catalog and the folders beside it use, and what you could purge. It shows AI data, previews and develop history by folder. It only reads your catalog.

Tested with Lightroom Classic 16.1 on macOS. Windows has not been tested.

## Caution

**You act on LrChonkCat's suggestions entirely at your own risk.** Many of them are destructive: they permanently delete edits, history, previews or even original photos, and cannot be undone. Read each one carefully, with its consequences, and make sure you understand it fully before you use it. If in doubt, do not do it. Back up your catalog **and your photos** first, and try it on a few photos before many.

The suggestions have not all been tried in Lightroom, and the figures are estimates. LrChonkCat comes with no warranty of any kind; see the `LICENSE` file.

## Install

1. Unzip the download and move the folder somewhere you will keep it. Lightroom runs the plugin from there.
2. In Lightroom Classic, open **File > Plug-in Manager** and click **Add**.
3. Choose `LrChonkCat.lrplugin` inside the folder.
4. In the Library module, run **Library > Plug-in Extras > Analyze Catalog Size**, choose how and what to analyze, and click **Analyze**. The report opens in your browser.

The catalog is only read. Reports include folder paths, so check them before sharing.

## If macOS blocks the analyzer

The analyzer is not signed with an Apple Developer ID or notarized, so macOS may refuse to run it. Only allow it if you downloaded the zip from this project's [Releases page](https://github.com/ccwolfephoto/LrChonkCat/releases).

**Allow it in System Settings:**

1. In Lightroom, run **Library > Plug-in Extras > Analyze Catalog Size**. macOS says that “chonkcat” was not opened. Click **Done**, not **Move to Trash**.

   <img src="https://raw.githubusercontent.com/ccwolfephoto/LrChonkCat/main/docs/images/macos-not-opened.png" alt="macOS message: chonkcat Not Opened, with the buttons Move to Trash and Done" width="260">

   Lightroom then says that the analyzer did not run. Click **OK**.

   <img src="https://raw.githubusercontent.com/ccwolfephoto/LrChonkCat/main/docs/images/macos-did-not-run.png" alt="Lightroom message: The analyzer did not run" width="260">

2. Open **System Settings > Privacy & Security** and scroll down to **Security**. Next to the message about `chonkcat`, click **Allow Anyway**. Some versions of macOS call this button **Open Anyway**.

   <img src="https://raw.githubusercontent.com/ccwolfephoto/LrChonkCat/main/docs/images/macos-security.png" alt="The Security section: chonkcat was blocked to protect your Mac, with the button Allow Anyway" width="560">

3. macOS asks whether to open “chonkcat”. If it does not ask by itself, run **Analyze Catalog Size** again. Click **Open Anyway**.

   <img src="https://raw.githubusercontent.com/ccwolfephoto/LrChonkCat/main/docs/images/macos-open.png" alt="macOS message: Open chonkcat? with the buttons Move to Trash, Open Anyway and Done" width="260">

4. Confirm with Touch ID, or click **Use Password…** and enter an administrator’s name and password.

   <img src="https://raw.githubusercontent.com/ccwolfephoto/LrChonkCat/main/docs/images/macos-authenticate.png" alt="macOS asks for Touch ID or a password" width="260">

5. Run **Analyze Catalog Size** again, if the report has not opened.

You only do this once: later runs need none of these steps. A new version of the plugin is likely to need it again.

**If System Settings shows no such button**, remove the download mark from the plugin folder. In Terminal, type the following with a space at the end, drag `LrChonkCat.lrplugin` onto the window, and press Return:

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
