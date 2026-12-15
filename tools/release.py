"""Validate the release tag and extract its reviewed changelog section."""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def notes(tag, manifest, changelog):
    version = re.search(r'^version = "([^"]+)"$', manifest, re.M)[1]
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag) or tag != f"v{version}":
        raise ValueError(f"Expected tag v{version}")
    section = changelog.partition(f"\n## {version}\n")[2].partition("\n## ")[0].strip()
    if not section:
        raise ValueError(f"Missing release notes for {version}")
    return section


def prepare(version, manifest, changelog):
    """Promote reviewed Unreleased notes and bump only the crate version."""
    if not re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}", version):
        raise ValueError("Expected MAJOR.MINOR.PATCH")
    current = re.search(r'^version = "([^"]+)"$', manifest, re.M)[1]
    if tuple(map(int, version.split("."))) <= tuple(map(int, current.split("."))):
        raise ValueError(f"Version must exceed {current}")
    heading = "\n## Unreleased\n"
    if changelog.count(heading) != 1 or f"\n## {version}\n" in changelog:
        raise ValueError("Expected one Unreleased heading and a new version")
    updated = changelog.replace(heading, heading + f"\n## {version}\n")
    manifest = manifest.replace(f'version = "{current}"', f'version = "{version}"', 1)
    notes(f"v{version}", manifest, updated)
    return manifest, updated


if __name__ == "__main__":
    manifest = ROOT / "sdk/Cargo.toml"
    changelog = ROOT / "CHANGELOG.md"
    if sys.argv[1:2] == ["--prepare"]:
        new_manifest, new_log = prepare(sys.argv[2], manifest.read_text(), changelog.read_text())
        manifest.write_text(new_manifest)
        changelog.write_text(new_log)
    else:
        print(notes(sys.argv[1], manifest.read_text(), changelog.read_text()))
