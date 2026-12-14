// Only public Setup release candidates from this fork with both assets uploaded.
const base = "https://github.com/avias8/harmony-ng/releases";

function pickSetup(releases) {
  const choices = [];
  for (const release of releases) {
    const tag = release.tag_name;
    const match = /^harmony-ng-(\d+\.\d+\.\d+)-preview\.([1-9]\d*)$/.exec(tag)
      || /^(?:setup-v|desktop-setup-)(\d+\.\d+\.\d+)-rc\.([1-9]\d*)$/.exec(tag);
    if (!match || release.draft || !release.prerelease || !release.published_at) continue;
    const name = "Harmony-NG-Setup-" + match[1] + "-windows-x64.zip";
    const uploaded = file => release.assets?.find(a => a.name === file && a.state === "uploaded" && a.size > 0);
    const zip = uploaded(name);
    if (!zip || !uploaded(name + ".sha256")) continue;
    const url = base + "/download/" + tag + "/" + name;
    choices.push({
      title: match[1] + " · Preview " + match[2],
      version: [...match[1].split("."), match[2]].map(Number),
      size: (zip.size / 1048576).toFixed(1) + " MiB",
      zip: url,
      sha: url + ".sha256",
      notes: base + "/tag/" + tag
    });
  }
  choices.sort((a, b) => {
    for (let i = 0; i < a.version.length; i++) {
      if (a.version[i] !== b.version[i]) return b.version[i] - a.version[i];
    }
    return 0;
  });
  return choices[0];
}

async function showDownload() {
  const status = document.querySelector("#setup-status");
  try {
    const result = await fetch("https://api.github.com/repos/avias8/harmony-ng/releases?per_page=100", {
      credentials: "omit", referrerPolicy: "no-referrer", signal: AbortSignal.timeout(8000)
    });
    if (!result.ok) throw new Error("Release list unavailable");
    const candidate = pickSetup(await result.json());
    if (!candidate) {
      status.textContent = "No Windows preview is available yet.";
      return;
    }
    for (const key of ["zip", "sha", "notes"]) {
      document.querySelector("#setup-" + key).href = candidate[key];
    }
    status.textContent = candidate.title + " · " + candidate.size;
    document.querySelector("#setup-links").hidden = false;
  } catch {
    status.textContent = "Couldn’t check for a Windows download. Check GitHub Releases directly.";
  }
}

if (typeof document !== "undefined") showDownload();
if (typeof module !== "undefined") module.exports = { pickSetup };
