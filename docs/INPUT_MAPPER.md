# Map remote buttons in Companion

Pair your remote in Setup. In desktop Companion, connect as a Hub administrator and
choose **Remotes → Map buttons** on the handset you want to change. **Try demo**
stores changes in memory until you close the demo.

1. Click a physical button on the drawing. Hover to check what it does. Editing
   and saving a map do not send equipment commands. Pressing a real button still
   runs its current action.
2. Choose **Default** for the normal assignment, or pick an activity for an override.
   Select a device and **Bind** a command. Alternatively, choose **Activities** to
   start a specific activity or stop the current one.
3. For example, bind PS3 **Up** to an Apple TV direction command, **Red** to
   receiver mute, and **PS** to start Movie night. A PlayStation console is optional.
4. **Reset button** removes that override. A default, older shared mapping or
   built-in device match may then apply. Review the selection before saving.
5. Choose **Save to Hub**. Companion checks the current remote, inventory and
   map before writing and checks the saved map afterwards. If a save is
   unconfirmed, reopen the mapper before retrying. The Hub uses whole-map
   writes. Avoid editing a single map from two apps at the same time.

## Touchscreen devices

On an Elite or Ultimate family handset, choose a device under **When browsing
a device**. Commands mapped here apply while that device is open. The Hub
routes these buttons to that device. Use activity overrides for cross-device
control. The dedicated Off key keeps its built-in behavior.

**On screen** and **Hidden** toggle commands in that device's list. A hard
key assignment takes precedence, including automatic matches such as Volume
Mute and Mute. Unbinding restores previously visible rows when no other key
uses them. Previously hidden commands stay hidden. Assigning a command never
deletes it from the equipment, from Companion, or from other handsets.

The drawing previews the first items in the list. After saving, use the Hub's
**Push settings** action to sync the handset. The mapper does not initiate a
sync or a firmware update. Companion and Smart Control handsets get button
assignments only. PS3 mappings have no touchscreen list.

## Input plugin contract

Use the existing [remote input manifest](PLUGINS.md#remote-input-plugins).
The Hub supplies the installed manifest through GET /api/plugins. The client
uses remote_definition.buttons values as stable input names. Old profiles
can supply pairing_hint. An optional remote_definition.mapper object adds
reviewable text for the input without shipping new editor code.

```json
{
  "version": 1,
  "labels": { "play": "Play", "select": "Enter" },
  "setup_steps": ["Wake the remote.", "Choose a button to assign."]
}
```

The shared hng-remotes parser accepts up to 64 button codes, labels up to
64 UTF-8 bytes tied to declared events and up to six plain text steps of
180 bytes each. Unsupported versions and malformed profiles block editing.
Declared buttons without a drawing hotspot appear as named controls.
A plugin cannot supply an executable, URL, save route, device target or
activity action through this descriptor. The host chooses the transport,
binding namespace and supported actions. Further transports need a reviewed
Hub adapter and matching client registration. The only plugin transport
implemented today is bluetooth-bd-v1.

## Compatibility

- New Bluetooth builds advertise bd_remote.scoped_mapping in GET /api/bt-status.
  Within the existing Bluetooth activity map, the Hub looks up ps3:<button>
  for the current activity, then the Sony default, then the original shared
  activity and default. Raw event names and BLE lookups stay unchanged.
  Device bindings carry commandId, transport and plugin when present.
- A legacy Hub can still use its original map with a single PS3 input.
  Companion warns that a future BLE input would share that map, refuses
  shared editing with another paired input, and disables ambiguous commands
  and legacy direct Bluetooth device targets. A Hub daemon update alone
  does not upgrade hub_btstack.
- RF maps save to the selected slot only. Device screen choices use the
  existing screen_buttons array. The mapper retains displaced rows in
  mapper_held and manually hidden rows in mapper_hidden to preserve
  custom labels, icons and selectors. Restored rows return at the end.
- Changing an activity's hardware bindings leaves custom activity screens,
  layers and sequences in place. Screen filtering applies to the handset's
  device list only. This does not change the browser or Apple clients.
