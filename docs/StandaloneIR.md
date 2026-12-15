# Harmony-NG IR Editor 0.1.0

Experimental Windows x64 editor for Harmony 350 and 650 owners. You can plan and save button layouts without a Hub, Logitech account or USB cable.

**Local drafts only.** This build cannot read or program a remote. Keep using MyHarmony for hardware changes. No firmware, Hub runtime or Setup installation is required.

## Try a layout

1. Extract the ZIP and open **Harmony-NG IR Editor.exe**. The app is unsigned.
2. Enter a name such as Living room and choose **Add Harmony 350** or **Add Harmony 650**.
3. Pick an empty device slot. The 350 has four tap slots and four hold slots. The 650 editor has eight numbered slots.
4. Search by brand and model. This step downloads public data from the [Harmony IR Archive](https://github.com/pickysysadmin/logitech-harmony-ir-archive). Selecting a model saves its supported Pronto commands locally.
5. Select **Fill matching buttons** to populate empty buttons with unambiguous name matches. Select any button to assign a different command or clear it.
6. Choose **Devices** and **Review assignments** to check all configured devices together. **Undo last edit** restores the previous local state until the next edit or exit.

You can reopen saved devices and edit their mappings offline. Changes save automatically to `%LOCALAPPDATA%\Harmony-NG\standalone-ir.json`. Close the editor before copying this file as a backup. Only one editor can open the library at a time.

## Feedback

Please include the remote model, device brand and model, archive number and any missing or mislabeled button. The preview covers common physical buttons. Activities, favorites, 650 screen pages and USB sync are outside this release.
