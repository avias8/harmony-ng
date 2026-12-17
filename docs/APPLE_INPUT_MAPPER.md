# Apple equipment and button mapping

Open Remotes (Handsets in the standalone Mac Companion), then **Map buttons**
on a supported handset. Select a hotspot or choose **All buttons**. Use
**Default** for general assignments and **During** for an activity override.
Reset removes the local assignment and reveals inherited behavior.
**Browsing** appears only for touchscreen devices. Assigning an on-screen
command to a physical key holds the original row for restoration. Review and
save the draft, then use the normal Hub sync for RF handsets.

Matter requires both a running bridge and a real button in the device inventory.
Configure remote keys in Matter first. In Apple Home, choose the corresponding
bridge button and configure its single press to run a scene or control accessories.
Using the same bridge button from two remotes invokes the same automation.
Older bridge builds may require an RF handset before they expose buttons.

## Integration

- The GPUI Mac Setup and Companion equipment panels and the iPhone/iPad app
  present the SwiftUI editor in app/device-library over their existing authenticated
  transports. The standalone SwiftUI Companion links the same editor via
  app/macos-companion/build.sh. Keep app/input-editor/include with the crate.
  The Mac and simulator harnesses import its C module and copy each JSON
  response into Swift Data before releasing the original buffer with free().
  The Mac catalog uses the shared plugin library.
  Configuration opens the Hub setup page without forwarding a token. Use
  Setup for Apple TV pairing and combining an existing infrared device.
- app/input-editor builds the existing desktop draft and model sources with
  an offline adapter. Keep the desktop sources, app/input_art_build.rs,
  app/apple_library_build.rs, app/matter_targets.rs, app/remotes and the
  input-editor crate together when staging builds. No firmware schema change.
- The build checks the registered photo's digest. The PS3 remote's name, buttons
  and layout come from the plugin installed on the Hub. Without a layout for that
  photo, the editor shows the shared drawing. A future transport needs an explicit source,
  identity checks, registered image and reviewed key set. Marketplace metadata
  alone cannot register it. Legacy shared Bluetooth mapping refuses a second
  Bluetooth input. Scoped mapping depends on bd_remote.scoped_mapping.
- The editor does not send controls. It fingerprints the opening snapshot,
  rechecks it and confirms Hub ID and admin access immediately before a single
  save. It requires a boolean acknowledgement and compares the complete map and
  Hub ID afterwards. This is optimistic verification. The Hub has no atomic conditional
  write, so avoid concurrent edits. Reopen after an interrupted save.
- watchOS shows paired RF status in Devices. tvOS and visionOS provide handset
  information and mapping guidance. Use a phone, tablet or Mac for editing.

## Reproduce with fictional data

On an Apple silicon Mac with Xcode and cached Rust dependencies, run from the
repository root. The first two commands run the offline tests and optionally
capture the actual SwiftUI editor in a standalone Mac window.

```sh
app/input-editor/check.sh /tmp/ps3.png
app/input-editor/check.sh /tmp/elite.png elite
(cd app/macos-companion && bash build.sh debug)
```

For iOS use the aarch64-apple-ios-sim Rust target, boot an iPhone or iPad
simulator, then run app/input-editor/simulator.sh with its simulator UDID.
The script captures a PNG in the working directory and removes its fixture
app. The fixture uses no Keychain, discovery, Hub or equipment connection.
The harness exercises the production view and mapping logic, not the host
application's navigation, OS permissions or a physical Bluetooth stack.
