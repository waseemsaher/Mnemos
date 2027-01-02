"""Stage local user guides with working links in the extracted Linux archive."""

import os
from pathlib import Path
import re
import shutil
import sys


ROOT = Path(__file__).resolve().parents[2]
LINK = re.compile(r"\[([^\]\n]+)\]\(([^\s)]+)\)")


def stage(package):
    # Only copy documentation from a trusted source checkout. Keep scripts and
    # source references in the separate source archive.
    sources = {
        Path("START-HERE.md"): Path("scripts/linux/START-HERE.md"),
        Path("INSTALL.md"): Path("docs/installation/linux.md"),
    }
    for name in ("README.md", "PRIVACY.md", "SECURITY.md", "CHANGELOG.md", "LICENSE"):
        sources[Path(name)] = Path(name)
    for file in (ROOT / "docs").rglob("*"):
        if file.suffix in {".md", ".json", ".jsonl", ".png", ".svg", ".gif", ".txt"} and file.is_file():
            relative = file.relative_to(ROOT)
            sources[relative] = relative

    for target, source in sources.items():
        path = package / target
        path.parent.mkdir(parents=True, exist_ok=True)
        if source.suffix != ".md":
            shutil.copyfile(ROOT / source, path)
            continue

        def relocate(match):
            label, href = match.groups()
            if href.startswith(("https://", "http://", "mailto:", "#")):
                return match.group()
            name, anchor, section = href.partition("#")
            original = (ROOT / source.parent / name).resolve(strict=True).relative_to(ROOT)
            if original not in sources and not (package / original).is_file():
                return f"{label} (source archive, `{original}`)"
            link = os.path.relpath(original, target.parent)
            return f"[{label}]({link}{anchor}{section})"

        content = (ROOT / source).read_text(encoding="utf-8")
        path.write_text(LINK.sub(relocate, content), encoding="utf-8")


if __name__ == "__main__":
    stage(Path(sys.argv[1]).resolve(strict=True))
