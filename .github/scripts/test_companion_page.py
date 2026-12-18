"""Exercise the public download page offline against synthetic GitHub releases."""

import hashlib
import unittest

import companion_page as page


def preview(number, **fields):
    values = {
        "tag_name": f"linux-companion-preview-{number}",
        "published_at": "2026-12-13T12:00:00Z",
        "draft": False,
        "prerelease": True,
        "assets": [{"name": name, "size": 123, "state": "uploaded"} for name in page.FILES | {page.SUMS}],
    }
    values.update(fields)
    return values


class TestCompanionPage(unittest.TestCase):
    def test_highest_complete_preview_even_if_an_earlier_build_finishes_last(self):
        partial = preview(14)
        partial["assets"][0]["state"] = "starter"
        items = [
            preview(9),
            preview(10),
            preview(11, draft=True),
            preview(12, prerelease=False),
            preview(13, assets=[]),
            partial,
            preview(15, published_at=None),
            preview(16, tag_name="v4.0.3"),
            preview("02"),
            preview("10/other"),
            preview(17, tag_name="linux-preview-17"),
        ]
        tag, _ = page.select_preview(items, "linux-companion-preview-9")
        self.assertEqual(tag, "linux-companion-preview-10")
        with self.assertRaises(ValueError):
            page.select_preview(items, "linux-companion-preview-11")
        with self.assertRaises(ValueError):
            page.select_preview(items[2:])

    def test_unified_download_uses_original_attested_companion_manifest(self):
        tag = "harmony-ng-0.60.0-preview.2"
        release = preview(2, tag_name=tag)
        with self.assertRaises(ValueError):
            page.select_preview([release])
        manifest = dict(release["assets"][0], name="Linux-Companion-SHA256SUMS.txt")
        release["assets"].append(manifest)
        selected, assets = page.select_preview([preview(90), release])
        self.assertEqual(selected, tag)
        self.assertEqual(assets[page.SUMS], manifest)
        html = page.render(page.PAGE.read_text(), tag, "0.60.0")
        self.assertIn(f"/{tag}/Linux-Companion-SHA256SUMS.txt", html)
        with self.assertRaises(ValueError):
            page.render(html, tag, "0.50.0")

    def test_unified_release_outranks_its_previews(self):
        def unified(tag):
            release = preview(1, tag_name=tag)
            release["assets"].append(dict(release["assets"][0], name="Linux-Companion-SHA256SUMS.txt"))
            return release

        items = [unified("harmony-ng-0.63.0-preview.4"), unified("harmony-ng-0.63.0"),
                 unified("harmony-ng-0.62.0"), unified("harmony-ng-0.63.0.1")]
        selected, _ = page.select_preview(items)
        self.assertEqual(selected, "harmony-ng-0.63.0")
        html = page.render(page.PAGE.read_text(), selected, "0.63.0")
        self.assertIn("Linux release ", html)
        self.assertIn("/harmony-ng-0.63.0/Linux-Companion-SHA256SUMS.txt", html)
        self.assertNotIn("preview.1", html)
        again = page.render(html, "harmony-ng-0.63.0-preview.5", "0.63.0")
        self.assertIn("Linux preview 5 ", again)
        with self.assertRaises(ValueError):
            page.select_preview([unified("harmony-ng-0.63.0")], "harmony-ng-0.64.0-preview.1")

    def test_checksum_file_and_every_download_must_match(self):
        _, assets = page.select_preview([preview(3)])
        rows = []
        for name in page.FILES:
            digest = hashlib.sha256(name.encode()).hexdigest()
            assets[name]["digest"] = "sha256:" + digest
            rows.append(f"{digest}  {name}\n")
        sums = "".join(rows).encode()
        assets[page.SUMS]["digest"] = "sha256:" + hashlib.sha256(sums).hexdigest()
        page.check_digests(assets, sums)
        with self.assertRaises(ValueError):
            page.check_digests(assets, sums + b"\n")
        assets[next(iter(page.FILES))]["digest"] = "sha256:" + "0" * 64
        with self.assertRaises(ValueError):
            page.check_digests(assets, sums)

    def test_all_links_change_together(self):
        template = page.PAGE.read_text()
        tag = "linux-companion-preview-27"
        rendered = page.render(template, tag, "1.2.3")
        self.assertIn("Linux preview 27 ", rendered)
        self.assertIn("Version 1.2.3", rendered)
        self.assertEqual(rendered.count(tag), 8)
        self.assertEqual(page.render(rendered, tag, "1.2.3"), rendered)
        self.assertNotIn("linux-companion-preview-1/", rendered)
        for name in page.FILES | {page.SUMS}:
            self.assertIn(f"/releases/download/{tag}/{name}", rendered)
        with self.assertRaises(ValueError):
            page.render(template, tag, "1.2.3<script>")
        with self.assertRaises(ValueError):
            page.render(template, tag + "/other", "1.2.3")
        with self.assertRaises(ValueError):
            page.render(template.replace(page.SUMS, "bad"), tag, "1.2.3")


if __name__ == "__main__":
    unittest.main()
