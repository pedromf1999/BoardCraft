"""Writes THIRD-PARTY.txt: the libraries in the program, with their licences.

    python3 packaging/third_party.py OUT TARGET [TARGET ...]
"""

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LICENCE = re.compile(r"^(LICEN[CS]E|COPYING|NOTICE|UNLICENSE)", re.I)
PROGRAMS = ["-p", "boardcraft", "-p", "boardcraft-cli"]
LINE = "\n\n" + "=" * 72 + "\n"


def cargo(*words):
    return subprocess.run(
        ["cargo", *words], cwd=ROOT, check=True, capture_output=True, encoding="utf-8"
    ).stdout


def licences_in(folder):
    return sorted(p for p in folder.iterdir() if p.is_file() and LICENCE.match(p.name))


def main():
    out, targets = Path(sys.argv[1]), sys.argv[2:]
    used = set()
    for target in targets:
        tree = cargo("tree", "--locked", *PROGRAMS, "--edges", "normal", "--prefix", "none",
                     "--format", "{p}", "--target", target)
        used |= set(re.findall(r"^(\S+) v(\S+)", tree, re.M))
    text = ["BoardCraft uses these libraries, each under its own licence."]
    packages = json.loads(cargo("metadata", "--format-version", "1", "--locked"))["packages"]
    for package in sorted(packages, key=lambda p: (p["name"], p["version"])):
        if (package["name"], package["version"]) not in used or not package["source"]:
            continue
        text.append(f"{LINE}{package['name']} {package['version']}: {package['license']}")
        text.append(package["repository"] or "")
        folder = Path(package["manifest_path"]).parent
        files = licences_in(folder)
        if not files and package["source"].startswith("git+"):
            # ArtCraft's libraries share the licences of their repository.
            files = licences_in(folder.parent.parent)
        for file in files:
            text.append(f"\n--- {file.name}\n")
            text.append(file.read_text(encoding="utf-8", errors="replace"))
    for language in ("en-gb", "en-us"):
        notice = ROOT / "assets/spelling" / language / "LICENCE-SCOWL.txt"
        text.append(f"{LINE}Spelling dictionary {language} (SCOWL)\n")
        text.append(notice.read_text(encoding="utf-8"))
    text.append(f"{LINE}Selawik, the letters of notes\n")
    text.append((ROOT / "assets/fonts/LICENSE-Selawik.txt").read_text(encoding="utf-8"))
    out.write_text("\n".join(text), encoding="utf-8", newline="\n")


main()
