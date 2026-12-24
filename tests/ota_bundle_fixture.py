"""Synthetic remote build artifacts for offline release packaging tests."""

import tarfile


def remote_build(root, *, omit=None, shared=False):
    arm = root / "arm"
    arm.mkdir()
    for variant in (["static", "shared"] if shared else ["static"]):
        binary_dir = arm if variant == "static" else arm / "shared"
        binary_dir.mkdir(exist_ok=True)
        bundle = "remote_ui.ota.gz" if variant == "static" else "remote_ui-shared.ota.gz"
        with tarfile.open(arm / bundle, "w:gz") as tar:
            for name in ("remote_ui", "remote_sync", "init.sh", "rcS.local", "remote_watchdog.sh",
                         "safe_reboot.sh", "factory_reset.sh", "themes/colourful/theme.json"):
                if name == omit:
                    continue
                member = (binary_dir if name == "remote_ui" else arm) / name
                member.parent.mkdir(parents=True, exist_ok=True)
                prefix = variant if name == "remote_ui" else "stand-in"
                member.write_bytes(f"{prefix} {name}".encode())
                tar.add(member, arcname=name)
    return arm
