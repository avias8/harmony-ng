# Plugin planning in Setup and Companion

The compact view answers whether a package is likely to fit. Open **Hub details** in the mobile or native Mac library, or **Hub and plugin details** in the desktop tools, to see the last refresh. Expand a plugin in the mobile or native Mac library for its description, footprint and removal options. The figures describe the selected Hub, never the phone or computer. RAM changes over time. A fit estimate cannot guarantee installation, startup, pairing or device compatibility.

## Shared measurements

Use the shared Rust implementation in `app/plugins/src/resources.rs`. Build a new `OnHub::inventory` from each successful plugin listing, attach the matching raw marketplace with `resources.market`, and call `advice` on entries returned by the existing trusted library. Clear snapshots when switching Hubs. Setup and desktop Companion on Windows, Linux and macOS use the same planning view. They first use the inventory. Where those numbers are missing, an authenticated administrator can also see available RAM from the selected Hub’s status or system information. There is no background polling. A missing reading stays unknown. Both desktop tools recheck storage before sending an install request.

| Source | Existing fields | Optional fields awaiting Hub or catalog support |
| --- | --- | --- |
| GET /api/plugins | storage.total_bytes, storage.free_bytes, plugins[].size_bytes, plugins[].running | mem_total_kb, mem_available_kb, plugins[].rss_kb |
| GET /api/system-info | mem_total_kb, mem_available_kb for a permitted session | None |
| GET /api/plugins/marketplace | marketplace entries with id, version, sha256 and unpacked_bytes where known | marketplace[].ram_required_kb |

The shared catalog accepts the proposed fields. Firmware and catalog support are still needed for per-plugin RAM readings and forecasts. Use integer KiB for fields ending in _kb. Omit unavailable values. Never substitute nominal RAM, swap, download size or the entire daemon's RSS for plugin RAM.

- Report current resident memory only for a running, separately attributable plugin. Shared pages may be counted by multiple processes. Do not sum the rows to calculate system usage.
- Publish a conservative additional RAM requirement for each measured package under representative load. For updates account for overlap with the running version. Match the exact version and SHA-256. Ambiguous estimates are ignored. These fields never grant trust or permission.
- Keep the existing full unpacked storage requirement plus 256 KiB reserve, including updates. The Hub still checks temporary space, integrity and installation constraints. A known storage shortage blocks install. A low RAM estimate warns. Unknown measurements keep the normal confirmation flow.
- On legacy firmware the clients can show installed sizes and system memory where available. Without a forecast they cannot confirm fit even when storage is sufficient. Do not expose additional diagnostics to restricted accounts.

For acceptance, test constrained and roomy Hubs with the same package, a missing forecast, an update with insufficient staging space, a disabled plugin, and an in-process input profile. Confirm that changing usage alone does not invalidate plugin identity and that a known space shortage at refresh prevents installation.
