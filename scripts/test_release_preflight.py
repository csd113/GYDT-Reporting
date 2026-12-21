#!/usr/bin/env python3
"""Release preflight tests. All generated binaries and metadata are synthetic."""

import hashlib
import io
import json
import plistlib
import shutil
import struct
import tempfile
import unittest
import warnings
import zipfile
from pathlib import Path
from unittest.mock import patch

import release_preflight as gate

FIXTURES = json.loads((Path(__file__).resolve().parents[1] / "tests/release-inventories.json").read_text())
FULL, IMPORTER_ONLY = FIXTURES["releases"]


def pe(version=None):
    data = bytearray(320)
    data[:2] = b"MZ"
    struct.pack_into("<I", data, 60, 64)
    data[64:70] = b"PE\0\0\x64\x86"
    struct.pack_into("<HHHH", data, 70, 1, 0, 0, 0)
    struct.pack_into("<H", data, 84, 8)
    struct.pack_into("<H", data, 88, 0x20B)
    if version:
        head = "VS_VERSION_INFO\0".encode("utf-16le")
        record = bytearray(struct.pack("<HHH", 0, 52, 0) + head)
        record.extend(b"\x00" * (-len(record) % 4))
        major, minor, patch_no = map(int, version.split("."))
        a, b = major << 16 | minor, patch_no << 16
        record.extend(struct.pack("<13I", 0xFEEF04BD, 0x10000, a, b, a, b, *([0] * 7)))
        record.extend((gate.APP_EXE + "\0").encode("utf-16le"))
        struct.pack_into("<H", record, 0, len(record))
        data[96:104] = b".rsrc\0\0\0"
        struct.pack_into("<II", data, 112, len(record), 160)
        data[160:160 + len(record)] = record
    return data


class ReleaseTest(unittest.TestCase):
    TAG = "v1.0.5"

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.home = Path(self.temp.name)
        self.mac, self.win, self.wp = gate.names(self.TAG)
        self.package()
        self.sums()

    def package(self, mac="1.0.5", win="1.0.5", wp="1.0.5", catalogue=None, profile=None, camera="bundled",
                media=False, plugin_name="GYDT Sample Results Importer"):
        if profile is None:
            profile = (gate.PROFILE / "profile.json").read_bytes()
        def app_info(version):
            return ("Version " + version).encode("ascii") + profile
        with zipfile.ZipFile(self.home / self.mac, "w") as z:
            z.writestr(gate.MAC + "Info.plist", plistlib.dumps({
                "CFBundleIdentifier": "com.getyourdrugstested.sample-reporting.profile",
                "CFBundleDisplayName": gate.APP, "CFBundleExecutable": "gydt-results-compiler",
                "CFBundleVersion": mac, "CFBundleShortVersionString": mac,
            }))
            z.writestr(gate.MAC + "MacOS/gydt-results-compiler", bytes.fromhex("cffaedfe0c000001") + app_info(mac))
            z.writestr(gate.MAC + "Resources/AppIcon.icns", b"synthetic")
        with zipfile.ZipFile(self.home / self.win, "w") as z:
            helper = bytes(pe())
            embedded = b""
            if camera in ("bundled", "tampered"):
                expected = hashlib.sha256(helper).hexdigest().encode("ascii")
                if camera == "tampered":
                    helper = helper[:-1] + b"x"
                embedded = gate.CAMERA_RECORD + struct.pack("<I", len(helper)) + expected + helper
            z.writestr(gate.APP_EXE, pe(win) + app_info(win) + embedded)
            if camera == "loose":
                z.writestr("GYDT-camera.exe", helper)
        approved = Path(gate.__file__).resolve().parents[1] / "data/embedded-profile/substances-catalog.xml"
        with zipfile.ZipFile(self.home / self.wp, "w") as z:
            for f in gate.PLUGIN_FILES:
                value = {
                    gate.PLUGIN + ".php": f"<?php\n * Plugin Name: {plugin_name}\n * Version: {wp}\n * Update URI: {gate.ROOT}\n",
                    "substances-catalog.xml": approved.read_bytes() if catalogue is None else catalogue,
                }.get(f, "synthetic")
                z.writestr(gate.PLUGIN + "/" + f, value)
            if media:
                z.writestr(gate.PLUGIN + "/media.php", "synthetic")

    def sums(self, archives=None):
        path = self.home / gate.MANIFEST
        path.write_text("".join(
            f"{hashlib.sha256((self.home / n).read_bytes()).hexdigest()}  {n}\n"
            for n in archives or (self.mac, self.win, self.wp)
        ))
        return path

    def inventory(self, release, **changes):
        self.home = Path(tempfile.mkdtemp(dir=self.temp.name))
        tag = release["tag_name"]
        self.mac, self.win, self.wp = gate.names(tag)
        version = tag[1:]
        self.package(**({"mac": version, "win": version, "wp": version, "media": True} | changes))
        files = [a["name"] for a in release["assets"] if a["name"] != gate.MANIFEST]
        for name in (self.mac, self.win):
            if name not in files:
                (self.home / name).unlink()
        self.sums(files)
        return tag

    def metadata(self, release):
        assets = []
        for asset in release["assets"]:
            data = (self.home / asset["name"]).read_bytes()
            assets.append(asset | {"size": len(data), "digest": "sha256:" + hashlib.sha256(data).hexdigest()})
        return release | {"assets": assets}

    def test_importer_only_requires_explicit_selection_and_exact_files(self):
        tag = self.inventory(IMPORTER_ONLY)
        gate.check(self.home, tag, importer_only=True)
        with self.assertRaises(gate.Hold):
            gate.check(self.home, tag)
        for extra in (self.mac, self.win, "demo.zip"):
            (self.home / extra).write_bytes(b"extra")
            with self.subTest(extra=extra), self.assertRaises(gate.Hold):
                gate.check(self.home, tag, importer_only=True)
            (self.home / extra).unlink()
        (self.home / self.wp).rename(self.home / "GYDT-Sample-Results-Importer-v1.1.0.zip")
        with self.assertRaises(gate.Hold):
            gate.check(self.home, tag, importer_only=True)

    def test_cli_reports_only_the_checked_archives(self):
        for release, flags in ((FULL, []), (IMPORTER_ONLY, ["--importer-only"])):
            tag = self.inventory(release)
            cli = ["release_preflight.py", tag, "--directory", str(self.home), *flags]
            with patch("sys.argv", cli), patch("sys.stdout", new_callable=io.StringIO) as out:
                gate.main()
            output = out.getvalue()
            for name in (self.mac, self.win, self.wp, gate.MANIFEST):
                self.assertEqual(name in output, (self.home / name).exists())

    def test_importer_only_checks_plugin_even_with_matching_hash(self):
        for change in ({"wp": "1.1.0"}, {"plugin_name": "Demo"}, {"media": False}, {"catalogue": b"demo"}):
            tag = self.inventory(IMPORTER_ONLY, **change)
            with self.subTest(change=change), self.assertRaises(gate.Hold):
                gate.check(self.home, tag, importer_only=True)

    def test_importer_only_requires_one_correct_manifest_row(self):
        tag = self.inventory(IMPORTER_ONLY)
        manifest = self.home / gate.MANIFEST
        row = manifest.read_text()
        for text in ("", row * 2, row.replace(self.wp, self.win), row + row.replace(self.wp, self.mac),
                     row.replace("  ", " "), "0" * 64 + "  " + self.wp + "\n", row * 50):
            manifest.write_text(text)
            with self.subTest(text=text[:120]), self.assertRaises(gate.Hold):
                gate.check(self.home, tag, importer_only=True)
        manifest.unlink()
        with self.assertRaises(gate.Hold):
            gate.check(self.home, tag, importer_only=True)

    def test_draft_checks_exact_inventory_and_downloaded_bytes(self):
        def download(command, **kwargs):
            self.assertEqual(command[:4], ["gh", "release", "download", tag])
            self.assertCountEqual([command[i + 1] for i, arg in enumerate(command) if arg == "--pattern"],
                                  [asset["name"] for asset in release["assets"]])
            target = Path(command[command.index("--dir") + 1])
            for path in self.home.iterdir():
                shutil.copyfile(path, target / path.name)

        for release, importer_only in ((FULL, False), (IMPORTER_ONLY, True)):
            tag = self.inventory(release)
            details = {"tagName": tag, "isDraft": True, "isPrerelease": False, "assets": self.metadata(release)["assets"]}
            with patch.object(gate.subprocess, "check_output", return_value=json.dumps(details)), \
                    patch.object(gate.subprocess, "run", side_effect=download) as fetch:
                with self.assertRaises(gate.Hold):
                    gate.check_draft(tag, importer_only=not importer_only)
                fetch.assert_not_called()
                gate.check_draft(tag, importer_only=importer_only)
                (self.home / self.wp).write_bytes(b"tampered")
                with self.assertRaisesRegex(gate.Hold, "SHA-256 mismatch"):
                    gate.check_draft(tag, importer_only=importer_only)

    def test_public_checks_exact_inventory_and_downloaded_bytes(self):
        def response(url, timeout):
            if url == f"{gate.RELEASES_API}/tags/{tag}":
                return io.BytesIO(json.dumps(metadata).encode())
            prefix = f"{gate.ROOT}/releases/download/{tag}/"
            self.assertTrue(url.startswith(prefix))
            return io.BytesIO((self.home / url.removeprefix(prefix)).read_bytes())

        for release, importer_only in ((FULL, False), (IMPORTER_ONLY, True)):
            tag = self.inventory(release)
            metadata = self.metadata(release)
            with patch.object(gate.urllib.request, "build_opener") as client:
                fetch = client.return_value.open
                fetch.side_effect = response
                with self.assertRaises(gate.Hold):
                    gate.check_published(tag, importer_only=not importer_only)
                self.assertEqual(fetch.call_count, 1)
                gate.check_published(tag, importer_only=importer_only)
                for change in ({"digest": "sha256:" + "0" * 64}, {"size": metadata["assets"][0]["size"] + 1}):
                    with patch.dict(metadata["assets"][0], change), self.assertRaisesRegex(gate.Hold, "disagrees"):
                        gate.check_published(tag, importer_only=importer_only)
                with patch.dict(metadata["assets"][0], size=1), self.assertRaisesRegex(gate.Hold, "size limit"):
                    gate.check_published(tag, importer_only=importer_only)
                (self.home / self.wp).write_bytes(b"tampered")
                with self.assertRaisesRegex(gate.Hold, "SHA-256 mismatch"):
                    gate.check_published(tag, importer_only=importer_only)

    def test_invalid_remote_metadata_stops_before_download(self):
        tag = self.inventory(IMPORTER_ONLY)
        published = self.metadata(IMPORTER_ONLY)
        assets = published["assets"]
        draft = {"tagName": tag, "isDraft": True, "isPrerelease": False, "assets": assets}
        bad_assets = [{"assets": value} for value in (
            assets[:1], assets + [assets[0]], assets + [{"name": "other.zip"}],
            [assets[0], assets[0]], [None, assets[1]], FULL["assets"], None,
            [assets[0] | {"state": "new"}, assets[1]], [assets[0], assets[1] | {"size": 4097}],
        )]
        for change in bad_assets + [{"isDraft": False}, {"isPrerelease": True}, {"tagName": "v1.1.0"}]:
            with self.subTest(draft=change), patch.object(gate.subprocess, "run") as fetch, \
                    patch.object(gate.subprocess, "check_output", return_value=json.dumps(draft | change)):
                with self.assertRaises(gate.Hold):
                    gate.check_draft(tag, importer_only=True)
                fetch.assert_not_called()
        for change in bad_assets + [{"draft": True}, {"prerelease": True}, {"published_at": None},
                                    {"published_at": "2026-02-30T00:00:00Z"}, {"tag_name": "v1.1.0"}]:
            with self.subTest(published=change), patch.object(gate.urllib.request, "build_opener") as client:
                fetch = client.return_value.open
                fetch.return_value = io.BytesIO(json.dumps(published | change).encode())
                with self.assertRaises(gate.Hold):
                    gate.check_published(tag, importer_only=True)
                self.assertEqual(fetch.call_count, 1)

    def test_malformed_or_oversized_metadata_blocks_download(self):
        tag = self.inventory(IMPORTER_ONLY)
        oversized = json.dumps(self.metadata(IMPORTER_ONLY)).encode() + b" " * gate.MAX_METADATA
        for payload in (b"{", b"[]", b"null", oversized):
            with patch.object(gate.urllib.request, "build_opener") as client:
                fetch = client.return_value.open
                fetch.return_value = io.BytesIO(payload)
                with self.assertRaises(gate.Hold):
                    gate.check_published(tag, importer_only=True)
                self.assertEqual(fetch.call_count, 1)

    def test_complete(self):
        gate.check(self.home, self.TAG)

    def test_legacy_1_0_4_has_side_by_side_helper(self):
        self.package(win="1.0.4", camera="loose")
        gate.check_zip(self.home / self.win, 1, "1.0.4")

    def test_reject_missing_tampered_or_loose_helper_for_1_0_5(self):
        for kind in ("missing", "tampered", "loose"):
            with self.subTest(camera=kind), self.assertRaises(gate.Hold):
                self.package(camera=kind)
                self.sums()
                gate.check(self.home, self.TAG)

    def test_missing_asset(self):
        (self.home / self.win).unlink()
        with self.assertRaises(gate.Hold):
            gate.check(self.home, self.TAG)

    def test_extra_demo_asset(self):
        (self.home / "demo.zip").write_bytes(b"synthetic")
        with self.assertRaises(gate.Hold):
            gate.check(self.home, self.TAG)

    def test_mismatched_metadata_even_with_current_hashes(self):
        for part in ("mac", "win", "wp"):
            with self.subTest(package=part), self.assertRaises(gate.Hold):
                self.package(**{part: "1.0.6"})
                self.sums()
                gate.check(self.home, self.TAG)

    def test_new_importer_requires_the_media_owner_module(self):
        self.package(wp="1.0.9")
        with self.assertRaises(gate.Hold):
            gate.check_zip(self.home / self.wp, 2, "1.0.9")
        with zipfile.ZipFile(self.home / self.wp, "a") as z:
            z.writestr(gate.PLUGIN + "/media.php", "synthetic")
        gate.check_zip(self.home / self.wp, 2, "1.0.9")

    def test_1_0_8_requires_the_exact_carried_1_0_7_importer(self):
        tag = "v1.0.8"
        self.mac, self.win, self.wp = gate.names(tag)
        self.assertEqual(self.wp, "GYDT-Sample-Results-Importer-v1.0.7.zip")
        for path in self.home.iterdir():
            path.unlink()
        self.package(mac="1.0.8", win="1.0.8", wp="1.0.7")
        self.sums()
        with self.assertRaisesRegex(gate.Hold, "differs from the original release"):
            gate.check(self.home, tag)
        with patch.dict(gate.CARRIED_IMPORTER, {tag: ("1.0.7", gate.sha(self.home / self.wp))}):
            gate.check(self.home, tag)
            with self.assertRaisesRegex(gate.Hold, "requires a full release"):
                gate.check(self.home, tag, importer_only=True)
        self.assertEqual(gate.names("v1.0.9")[2], "GYDT-Sample-Results-Importer-v1.0.9.zip")

    def test_duplicate_manifest_row(self):
        manifest = self.sums()
        original = manifest.read_text()
        manifest.write_text(original + original.splitlines()[0] + "\n")
        with self.assertRaises(gate.Hold):
            gate.check(self.home, self.TAG)

    def test_duplicate_member(self):
        with warnings.catch_warnings(), zipfile.ZipFile(self.home / self.win, "a") as z:
            warnings.simplefilter("ignore", UserWarning)
            z.writestr(gate.APP_EXE, pe("1.0.5"))
        self.sums()
        with self.assertRaises(gate.Hold):
            gate.check(self.home, self.TAG)

    def test_hash_mismatch(self):
        (self.home / self.win).write_bytes(b"changed")
        with self.assertRaises(gate.Hold):
            gate.check(self.home, self.TAG)

    def test_qa_profile_rejected(self):
        self.package(profile=b'{"profile_id":"disposable-qa"}')
        self.sums()
        with self.assertRaises(gate.Hold):
            gate.check(self.home, self.TAG)

    def test_synthetic_catalogue_rejected(self):
        self.package(catalogue=b"demo catalogue")
        self.sums()
        with self.assertRaises(gate.Hold):
            gate.check(self.home, self.TAG)

    def test_published_event_requires_complete_stable_set_before_download(self):
        assets = [{"name": name} for name in (*gate.names(self.TAG), gate.MANIFEST)]
        event = {"action": "published", "repository": {"full_name": "csd113/GYDT-Reporting"},
                 "release": {"tag_name": self.TAG, "draft": False, "prerelease": False, "assets": assets}}
        with patch.object(gate, "check_published") as download:
            gate.check_published_event(event)
            download.assert_called_once_with(self.TAG)
            download.reset_mock()
            for overrides in ({"assets": assets[:-1]}, {"draft": True}, {"prerelease": True}, IMPORTER_ONLY):
                with self.assertRaises(gate.Hold):
                    gate.check_published_event(event | {"release": event["release"] | overrides})
            download.assert_not_called()


if __name__ == "__main__":
    unittest.main()
