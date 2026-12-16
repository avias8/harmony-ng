# Updating a plugin without losing its settings

Use **Update** in the plugin library. Leave the installed plugin in place. **Uninstall** removes its private data, which may include pairing keys. The updater preserves a deliberate stop or disable choice. A manual stop lasts until the Hub restarts. Disable the plugin to keep it off across restarts.

If two catalogs offer the same archive under different repositories, an installed plugin is updated from its own repository. When neither is its repository, or the plugin is not installed yet, the Hub stops instead of choosing one. Keep the existing plugin and its data in place until the source is clear.

## What the Hub does

1. Check the release against the selected source and digest, validate the archive and read its manifest. Keep the installed version running while staging. The archive still needs temporary RAM. The Hub checks the unpacked size plus a 2 MiB margin against available temporary space.
2. Prepare any settings corrections against the current device inventory. Check the full saved file before rewriting it. A conflicting setting or an unknown migration path stops the update.
3. Stage the release beside the installed copy. Link identical regular files at the same relative path after comparing their bytes, ownership, permissions and link count. Copy changed files and anything that could not be linked. Never modify a shared file in place. The installed copy remains available for rollback.
4. Stop the old instance, recheck shared files and verify that the settings still match. Switch directories, save any corrected device settings through the normal configuration store and start the replacement if appropriate. A failed launch triggers rollback. A successful launch confirms that the program could execute. It cannot guarantee later health, pairing or control of a physical device.
5. Clear recovery state after a confirmed switch, then remove the previous package. The Hub leaves the plugin's own `HARMONY_PLUGIN_DATA` directory alone throughout. A plugin remains responsible for any private state its own executable changes.

If the response is lost, **refresh the plugin list before retrying**. Check the version, running state and any recovery warning. A browser can relay a release once if the Hub reports a download failure (HTTP 502) and the selected catalog supplied a SHA-256. The same digest is checked by the Hub in either case.

### When storage is tight

The planner reserves 256 KiB for configuration by default. A settings rewrite also needs room for the larger of the planned and restored device files, plus a 130-byte recovery record. Filesystem metadata and concurrent writes can consume additional space.

On JFFS2, an update that would otherwise be too large can try copying in windows of at most 64 KiB. Each window must fit above the reserve and settings budget. The Hub syncs the writes and checks actual free space again. It never assumes a compression ratio or counts the current installation as free. Fresh installs and filesystems without this capability require space for the entire copy.

If staging runs short, the old release stays installed. A release that replaces one large, poorly compressible executable may still need nearly its full size again. Keep a backup and free unrelated storage before retrying. Removing the plugin to make room can lose its saved state.

### Recovery

During a settings change the Hub writes only the previous and intended SHA-256 digests to `.<id>.txn` alongside the package directories. The record contains no device values. On restart, the saved device file selects the matching package. A rollback records the expected restored file and retires the failed candidate. If the Hub cannot determine a consistent pair, it keeps the recovery files and blocks normal lifecycle changes for that plugin.

If **verification pending** persists after refreshing, keep the files in place. Avoid further edits or uninstalling. Record the plugin ID, versions and error for support. Do not post the device file, backup, logs with secrets or pairing data. Recovering an ambiguous state may require a verified backup.

## How a plugin requests a settings correction

The release author declares the new settings schema in the manifest. Schema numbers describe saved settings independently of package versions. An existing unversioned settings layout is schema 0. New schemas are integers from 1 to 65535.

The following manifest excerpt fixes a misspelled field and swaps two preset values. A Hub on schema 0 applies both fixes. A Hub on schema 1 only needs the preset swap. A reinstall with schema 2 does neither. Include the normal package identity, entry point, device details and other required capabilities in the complete manifest.

```json
{
  "needs": ["config-migrations-v1"],
  "config_schema": 2,
  "device_definition": {
    "config_fields": [
      { "key": "address", "type": "string" },
      { "key": "mode", "type": "number" }
    ]
  },
  "config_migrations": [
    {
      "from": 0,
      "changes": [
        { "key": "adress", "rename_to": "address" },
        { "key": "mode", "remap": [{ "from": 1, "to": 2 }, { "from": 2, "to": 1 }] }
      ]
    },
    {
      "from": 1,
      "changes": [
        { "key": "mode", "remap": [{ "from": 1, "to": 2 }, { "from": 2, "to": 1 }] }
      ]
    }
  ]
}
```

### Rules and limits

- Include `config-migrations-v1` in `needs` for every release using `config_schema`. Keep existing requirements such as `ipv6`. Use a suitable `min_harmony_version` when a supporting firmware version is assigned. Older Hubs that validate `needs` reject an unsupported capability. Earlier builds may ignore it.
- Supply one direct plan from each supported older schema to the target. An empty `changes` array explicitly means no correction is needed. Up to 8 plans, 16 distinct changes per plan and 32 remap pairs per change are allowed. Skipped releases work without installing intermediate versions if the direct plan exists. A downgrade or missing plan stops the update.
- A schema change on an installed plugin requires a tracked, non-development installation from the same repository. The target ID, version, repository, URL and digest must match the Hub catalog. A local development upload cannot request a migration. A fresh schema-aware install cannot guess the schema of devices left behind by an absent plugin.
- The old and new fields must be declared in `device_definition.config_fields` with the same type. Use strings, signed 32-bit integers or booleans. An unset optional number stored as an empty string stays unset. Keep passwords, pairing material, private files and authentication state outside these rules. The Hub blocks password types, fields marked `sensitive` or `secret` and common credential names including `regist_key`. A name check cannot detect every secret.
- A rule may rename, remap or do both. Each value is matched once against the original value. Missing source fields and unmapped values are left alone. A matching existing destination is retained. A differing destination, overlapping rules or inconsistent mirrored configs cancel the whole update. No delete operation or custom migration script is supported.
- Rules cover only the plugin's own device `config` and `plugins[id]`, including combined IR devices. An `irWhen` reference follows a renamed field only for that plugin's commands. A change that would switch their current IR routing is rejected. The rules cannot reassign buttons, change activities, rewrite other plugins or modify remote profiles.

### Client support

Authenticated administrators can read the following optional fields from `GET /api/plugins`. The install and pull routes keep their existing permissions.

| Field | Meaning |
| --- | --- |
| `config_migrations: 1` | This Hub supports version 1 of the declarative settings contract. |
| `plugins[].manifest.config_schema` | Installed settings layout. Existing unversioned layouts start at schema 0. |
| `storage.reuse_unchanged: true` | The Hub can check exact files for reuse. |
| `storage.reserve_bytes` | Flash space reserved by the Hub. Desktop keeps at least 256 KiB. |
| `storage.update_window_bytes` | Optional low-space write window. Omitted on other filesystems. |
| `plugins[].update_pending: true` | Verification remains pending. Display the Hub's reason and block normal changes. |

Never infer support from a firmware version string. The native Rust desktop clients recheck the selected inventory and show **Hub will check space** when the update might fit. Clients without the capability fields can retain the conservative full-copy test. An estimate never authorizes a write.

## What the offline measurements establish

A host fixture with 4 KiB free above the reserve reused a byte-identical 600 KiB file. Changing a single byte or refusing the link removed that saving. A separate JFFS2 simulation gave a changed 600 KiB payload 384 KiB of working space. It completed when writes cost half their logical size and stopped at full cost. Actual savings depend on the Hub filesystem and release contents.

The following matched build comparison uses the implementation on top of `35862ee8`. The MIPS builds used Bootlin 2026.08-1, identical build identifiers and UTC timestamp (`SOURCE_DATE_EPOCH=1797206400`), size optimization, link-time optimization and stripped binaries. The daemon delegates TLS to the shared fetch utility. The browser rows count separately gzipped text assets. A Hub uses one web interface.

| Bytes | Baseline | Candidate | Growth |
| --- | ---: | ---: | ---: |
| Stripped daemon | 901,648 | 918,040 | 16,392 |
| Daemon compressed with gzip -9 | 413,488 | 422,489 | 9,001 |
| Static RAM, data plus BSS | 707,100 | 707,128 | 28 |
| Legacy web assets | 650,779 | 651,770 | 991 |
| Modular web assets | 348,432 | 349,205 | 773 |

Gzip size excludes packaging and filesystem overhead. Static RAM excludes stacks, temporary files, parsed JSON trees and other heap allocations.

## Validation before release

Use `tests/test_plugin_config.c` for rule validation, `tests/plugin_update_cases.h` through the plugin manager suite for storage and interruption fixtures, and `tests/test_plugin_updates.py` with the host daemon for authenticated API checks. The browser regression suite is `tests/test_webui_plugin_library.mjs`.

On approved 32 MB and 64 MB test units, record the firmware build, plugin versions and digest, configuration size, filesystem, initial and minimum free flash, available RAM, peak temporary space and elapsed time. Repeat with one asset-heavy release and one changed executable, both with and without settings changes. Verify disabled state, actual plugin health, existing pairings, learned commands and the selected IR route. Use synthetic interruption tests for rollback. Host simulation cannot establish physical flash savings or power-loss resilience.
