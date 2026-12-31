#!/usr/bin/env python3
"""Builds the plugin zip in dist/ and prints its path.

Usage: scripts/package.py [--tag vX.Y.Z] [--out DIR]

With --tag the zip is a release with that version. Without it, the version is
that of the latest release tag (0.0.0 if none) and the build is the commit.
"""
import argparse
import pathlib
import re
import subprocess
import sys
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
PLUGIN = ROOT / "plugin" / "LrChonkCat.lrplugin"
TAG = re.compile(r"v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)")
VERSION_LINE = re.compile(r"^(\s*VERSION = ).*$", re.MULTILINE)


def git(*args):
    return subprocess.run(["git", "-C", str(ROOT), *args], check=True,
                          capture_output=True, text=True).stdout.strip()


def version_for(tag):
    """Returns (major, minor, revision, build or None)."""
    if tag is not None:
        match = TAG.fullmatch(tag)
        if not match:
            raise ValueError(f"tag {tag!r} is not of the form vX.Y.Z")
        return (*map(int, match.groups()), None)
    released = [TAG.fullmatch(t) for t in git("tag", "--merged", "HEAD").split()]
    latest = max((tuple(map(int, m.groups())) for m in released if m), default=(0, 0, 0))
    build = git("rev-parse", "--short", "HEAD")
    if git("status", "--porcelain", "--", "plugin", "packaging", "scripts", "LICENSE"):
        build += "-modified"
    return (*latest, build)


def stamp(info_lua, version):
    major, minor, revision, build = version
    fields = f"major = {major}, minor = {minor}, revision = {revision}"
    if build:
        fields += f", build = '{build}'"
    stamped, count = VERSION_LINE.subn(lambda m: f"{m[1]}{{ {fields} }},", info_lua)
    if count != 1:
        raise ValueError(f"expected one VERSION line in Info.lua, found {count}")
    return stamped


def build_zip(version, out_dir):
    major, minor, revision, build = version
    name = f"LrChonkCat-{major}.{minor}.{revision}" + (f"-{build}" if build else "")
    out_dir.mkdir(parents=True, exist_ok=True)
    target = out_dir / f"{name}.zip"
    with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED) as archive:
        for path in sorted(PLUGIN.rglob("*")):
            relative = path.relative_to(PLUGIN)
            if path.is_dir() or any(part.startswith(".") for part in relative.parts):
                continue
            entry = f"{name}/{PLUGIN.name}/{relative.as_posix()}"
            if relative.as_posix() == "Info.lua":
                archive.writestr(entry, stamp(path.read_text(encoding="utf-8"), version),
                                 zipfile.ZIP_DEFLATED)
            else:
                archive.write(path, entry)
        # The license also goes inside the plugin folder, so it stays with an installed copy.
        archive.write(ROOT / "LICENSE", f"{name}/{PLUGIN.name}/LICENSE")
        archive.write(ROOT / "LICENSE", f"{name}/LICENSE")
        archive.write(ROOT / "packaging" / "INSTALL.md", f"{name}/INSTALL.md")
    return target


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--tag", help="release tag, vX.Y.Z")
    parser.add_argument("--out", type=pathlib.Path, default=ROOT / "dist")
    args = parser.parse_args()
    try:
        print(build_zip(version_for(args.tag), args.out))
    except ValueError as error:
        sys.exit(f"package: {error}")


if __name__ == "__main__":
    main()
