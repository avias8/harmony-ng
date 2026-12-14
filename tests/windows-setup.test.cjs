const assert = require("node:assert/strict");
const { pickSetup } = require("../docs/windows-setup.js");
const tag = "setup-v0.2.0-rc.2";
const file = "Harmony-NG-Setup-0.2.0-windows-x64.zip";
const candidate = {
  tag_name: tag, published_at: "2026-12-12", prerelease: true,
  assets: [file, file + ".sha256"].map(name => ({
    name, state: "uploaded", size: 1234, browser_download_url: "https://invalid.example"
  }))
};
for (const change of [
  { draft: true }, { prerelease: false }, { published_at: null }, { tag_name: "setup-runtime-v4.0.2" },
  { tag_name: "v4.0.2" }, { tag_name: tag + "/bad" }, { tag_name: "setup-v0.3.0-rc.1" },
  { assets: candidate.assets.slice(0, 1) }, { assets: candidate.assets.map(a => ({ ...a, size: 0 })) },
  { assets: candidate.assets.map(a => ({ ...a, state: "starter" })) }
]) assert.equal(pickSetup([{ ...candidate, ...change }]), undefined);
assert.equal(pickSetup([]), undefined);
const newer = { ...candidate, tag_name: "setup-v0.2.0-rc.10" };
const result = pickSetup([candidate, newer]);
assert.equal(result.zip, "https://github.com/avias8/harmony-ng/releases/download/setup-v0.2.0-rc.10/" + file);
assert.equal(result.sha, result.zip + ".sha256");
assert.equal(result.notes, "https://github.com/avias8/harmony-ng/releases/tag/setup-v0.2.0-rc.10");

const desktopTag = "desktop-setup-0.50.0-rc.1";
const desktopFile = "Harmony-NG-Setup-0.50.0-windows-x64.zip";
const desktopCandidate = {
  tag_name: desktopTag, published_at: "2026-12-14", prerelease: true,
  assets: [desktopFile, desktopFile + ".sha256"].map(name => ({
    name, state: "uploaded", size: 2048, browser_download_url: "https://invalid.example"
  }))
};
const selected = pickSetup([newer, desktopCandidate]);
assert.equal(selected.title, "0.50.0 · Preview 1");
assert.equal(selected.zip, "https://github.com/avias8/harmony-ng/releases/download/desktop-setup-0.50.0-rc.1/" + desktopFile);
assert.equal(selected.sha, selected.zip + ".sha256");
const unified = {
  ...desktopCandidate, tag_name: "harmony-ng-0.60.0-preview.2",
  assets: desktopCandidate.assets.map(asset => ({ ...asset, name: asset.name.replace("0.50.0", "0.60.0") }))
};
assert.equal(pickSetup([desktopCandidate, unified]).title, "0.60.0 · Preview 2");
assert.equal(pickSetup([{ ...unified, assets: desktopCandidate.assets }]), undefined);
console.log("Windows Setup release selection passed");
