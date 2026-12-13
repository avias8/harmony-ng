# Device library

Open **Devices → Add or manage devices** as a Hub administrator. The iPhone, iPad and GPUI Mac apps use the Hub overview. Mac Companion uses the sidebar.

## Add a remote

- **Harmony IR Archive** loads the [community archive](https://github.com/pickysysadmin/logitech-harmony-ir-archive) by pickysysadmin. Choose a manufacturer and search for the model number on your equipment. Search tolerates spaces and punctuation. The number next to a model distinguishes similar records. Some models have no published IR codes.
- **ReadyWare** opens [Remote Finder](https://readyware.net/signal-editor.html#finder) in your browser with the search text. Choose the matching remote and download **HarmonyNG batch .json** from the builder. Come back to **Import JSON** and choose the download. A single HarmonyNG command export also works. Leave any placeholder device ID alone.

Review the buttons, name the new device or choose an existing infrared device, and choose activities. **Review changes** shows the pending assignments. Only **Add to Hub** or **Save changes** writes to the Hub. The library does not test-fire commands or program your handset. Sync it separately in Setup if necessary.

## Keep a profile current

Choose **Check for new buttons**, then a device and a source. The archive reads the current manifest and index when opened, then loads only the selected brand, model and code set. The refresh button fetches the displayed list again. A warning identifies cached results during network outages. ReadyWare uses its live Finder and a new export for each comparison. Neither service receives a Hub password or login token.

The comparison matches names without regard to case. Existing buttons remain in place, even when a new file has a different signal. Review any differences and select missing buttons. Combined, plugin, Bluetooth and network devices cannot receive IR updates here. Only modulated Pronto IR is imported. Unsupported entries and duplicate names are counted and skipped. Files are limited to 4 MB.

**Manage activities** changes membership without rewriting remote maps or generating power steps. Remove sequence and number pad references in the activity editor before unchecking a required device.

## Recovery

The library verifies command batches before saving activities and reads each changed activity back. If a save stops, reopen the library and check the Hub before retrying. Select the partially saved device for updates to finish missing commands. Review activity membership separately. The Hub has no transaction spanning multiple requests. Avoid simultaneous edits from other clients.

## Local verification

Run `swift test` here for offline checks. The optional live test needs XcodeGen, an iOS simulator with the current debug app installed and internet access for the public Sony CDP222ES archive record. Start a fresh `python3 ../macos-companion/Tests/fixture.py` for each run. The simulator preview uses only that loopback Hub on port 18189 and skips stored credentials.

```sh
cd Simulator
xcodegen generate
xcodebuild test -project LibraryCheck.xcodeproj -scheme LibraryTests \
  -destination "id=$SIMULATOR_UDID" -parallel-testing-enabled NO
```

The test captures the library, command preview and activity changes in the test result. Stop the fixture when finished.
