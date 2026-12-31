"""Builds the plugin zip and runs the smoke test on what comes out of it."""
import pathlib
import subprocess
import sys
import tempfile
import unittest
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import package  # noqa: E402


class PackageTest(unittest.TestCase):
    def test_release_zip_installs_and_runs(self):
        with tempfile.TemporaryDirectory() as tmp:
            target = package.build_zip(package.version_for("v1.2.3"), pathlib.Path(tmp))
            with zipfile.ZipFile(target) as archive:
                names = archive.namelist()
                archive.extractall(tmp)
            top = "LrChonkCat-1.2.3"
            for name in ("INSTALL.md", "LICENSE", "LrChonkCat.lrplugin/LICENSE",
                         "LrChonkCat.lrplugin/Info.lua"):
                self.assertIn(f"{top}/{name}", names)
            self.assertFalse([n for n in names if "/." in n])
            if package.BINARY.is_file():
                self.assertIn(f"{top}/THIRD-PARTY-NOTICES.txt", names)
                with zipfile.ZipFile(target) as archive:
                    entry = archive.getinfo(f"{top}/LrChonkCat.lrplugin/bin/macos/chonkcat")
                self.assertTrue(entry.external_attr >> 16 & 0o111, "the analyzer is not executable")
            subprocess.run(["luajit", "tests/plugin/smoke.lua",
                            f"{tmp}/{top}/LrChonkCat.lrplugin/", "1.2.3"], cwd=ROOT, check=True)

    def test_development_build_is_marked_with_the_commit(self):
        *_, build = package.version_for(None)
        self.assertTrue(build)

    def test_bad_tags_are_refused(self):
        for tag in ("1.2.3", "v1.2", "v1.2.3-rc1", "v01.2.3", "v1.2.3'"):
            with self.assertRaises(ValueError, msg=tag):
                package.version_for(tag)


if __name__ == "__main__":
    unittest.main()
