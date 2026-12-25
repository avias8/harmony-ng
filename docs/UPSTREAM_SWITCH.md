# Moving a Hub from this fork to upstream firmware

This fork and upstream (Harmony-NG/harmony-ng) are meant to consolidate. This page says what stands
between a Hub on the fork's firmware and upstream's, and how it gets there.

## How the two differ (checked at fork 4.1.9, upstream release 4.0.1)

| | Fork | Upstream | For a switch |
| --- | --- | --- | --- |
| Release signing key | its own | two others | A Hub refuses the other side's releases |
| Update feed | `avias8/harmony-ng`, branch `ota4-time64` | `Harmony-NG/harmony-ng`, branch `ota4-time64` | Changes with the firmware |
| Platform | `v4-time64` | `v4-time64` | Same toolchain ABI and package layout |
| Flash layout | Linux 6.18, one data partition | the same | No repartitioning |
| Version numbers | 4.1.x | 4.0.x | A Hub installs only a newer number |
| Kernel and root file system | the fork's | upstream's | Written by the switch |

A later upstream release may change any of these. Check again before a switch.

## The approach: a handover release

The fork's key holder takes upstream's own build, checks it, and signs a manifest for the same
files with the fork's key (`scripts/handover_ota.py`). A Hub installs it like any update. From
then on it runs upstream's firmware: upstream's keys, upstream's feed, upstream's version number.

No firmware change is needed, and no Hub trusts upstream's key for firmware before the switch.

Not chosen:

* **Add upstream's key to the fork firmware.** Every Hub would accept upstream firmware at any
  time, long before anyone decides to switch, and still refuse it for its lower version number.
* **Ask upstream to trust the fork's key.** It is upstream's decision, and it would let the fork
  sign upstream Hubs.
* **Reinstall with Setup or `build/deploy_hub.py`.** Works today, but needs a computer for each Hub.

### A Hub never moves by itself

The handover goes to a branch of its own, `ota-handover`, which no firmware reads by default. It
must never go to `ota4-time64` or `ota-beta-time64`, where every Hub would be offered it. The
owner asks for it once, with the source named in that one request, so nothing is saved:

```sh
curl -X POST http://<hub>:8089/api/update-apply \
  -H 'Content-Type: application/json' \
  -d '{"repo":"https://raw.githubusercontent.com/avias8/harmony-ng/ota-handover"}'
```

(With sign-in turned on, the request needs the owner's credentials, see [API.md](API.md).) Do not
put that address in the Hub's update source setting: it would still be there after the switch, and
upstream firmware refuses what it finds there.

## When a handover may be made

Not yet. The script refuses an upstream release that is older than the upstream code the fork has
already taken, because the Hub may hold settings that release does not know. Upstream 4.0.1 is such
a release: it has no input-switching profiles (`inputSwitching`).

Also before the first one:

1. Every Hub that switches runs a fork release whose settings upstream understands. Fork 4.1.9
   keeps input names in an older form that only later fork firmware converts, so update first.
2. Try it on one test Hub with a computer at hand. Nothing here has run on a Hub.

## Making one

```sh
git fetch upstream main
git clone --depth 1 -b ota4-time64 https://github.com/Harmony-NG/harmony-ng /tmp/upstream-release
python3 scripts/handover_ota.py --upstream /tmp/upstream-release --upstream-commit <release commit> \
    --fork-ref <tag of the fork release the Hubs run> --version <above that release, e.g. 4.900.0> \
    --out /tmp/handover
```

Then sign `/tmp/handover/manifest.json` as any release (`tools/ota_sign.c sign`, into
`manifest.json.sig`) and publish the folder as the branch `ota-handover`. After the switch the Hub
reports upstream's version, not the handover's number.

## What the Hub keeps and loses

Settings, pairings and installed plugins are on the data partition, which an update does not
replace. What upstream firmware does not have stops working, even where its data stays:

* pairing a network device or a Bluetooth host from the remote's screen
* now playing on the remote
* the fork's plugin catalog: installed plugins stay, updates come from upstream's catalog
* a Sony BD Remote set up on the fork may need registering again

Check this list against the upstream release at the time. The remotes keep the fork's screen
firmware until they are updated from the Hub.

## Way back

* **Programs that do not start:** the Hub returns to the previous programs and settings by itself
  (`update_trial.sh`). The kernel and root file system are not rolled back.
* **By choice:** upstream firmware refuses the fork's signature, so install a fork build from a
  computer with `build/deploy_hub.py`. Take a backup of the Hub before switching.

## Later

Once upstream has what the fork's users need, the apps can offer the request above as a button.
