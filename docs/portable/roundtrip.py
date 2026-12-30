#!/usr/bin/env python3
"""Exercise the installed CLI in a disposable directory using synthetic data."""

import argparse
import hashlib
import json
import secrets
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path


def check(cli, folder):
    password = (secrets.token_urlsafe(32) + "\n").encode()
    vault = "active.vault"

    def run(*arguments, expect_error=False):
        result = subprocess.run(
            [cli, "--vault", vault, "--passphrase-stdin", *arguments],
            input=password,
            cwd=folder,
            capture_output=True,
            timeout=120,
        )
        if expect_error:
            if result.returncode == 0:
                raise RuntimeError("Unexpected success")
            return None
        if result.returncode:
            raise RuntimeError(result.stderr.decode(errors="replace"))
        return json.loads(result.stdout)

    def require(test, reason):
        if not test:
            raise RuntimeError(reason)

    generator = Path(__file__).resolve().parent.parent / "importers" / "synthetic_migration.py"
    subprocess.run(
        [sys.executable, generator, "--write", folder / "fixture.zip", "--size-mib", "3"],
        check=True,
    )
    run("init")
    project = str(run("project", "Madar", "--alias", "مدار")["id"])
    run("import", "fixture.zip", "--project", project, "--format", "legacy")
    chosen = folder / "chosen"
    chosen.mkdir()
    (chosen / "sample.txt").write_text("Independent local original", encoding="utf-8")
    run("import", "chosen/sample.txt", "--project", project, "--format", "file")
    note = folder / "decision.txt"
    note.write_text("Private draft", encoding="utf-8")
    origin = str(run("search", "محلي")[0]["conversation"])
    memory = run("remember", "decision.txt", "--project", project, "--kind", "decision",
                 "--source-conversation", origin)
    note.write_text("Keep the search index local.", encoding="utf-8")
    run("revise", str(memory["id"]), "decision.txt", "--version", "1", "--kind",
        "decision", "--status", "decided", "--shareable")
    run("portable", "no-consent.zip", expect_error=True)
    require(not (folder / "no-consent.zip").exists(), "Consent missing")
    reports = {}
    for kind in ("full", "lightweight", "context"):
        path = f"{kind}.zip"
        run("portable", path, "--kind", kind, "--plaintext", "--project", project)
        reports[kind] = run("verify-portable", path)
        with zipfile.ZipFile(folder / path) as archive:
            require(archive.testzip() is None, "Independent ZIP verification failed")
            meta = json.loads(archive.read("Mnemos-Backup/manifest.json"))
            for member in meta["members"]:
                body = archive.read("Mnemos-Backup/" + member["path"])
                require(hashlib.sha256(body).hexdigest() == member["sha256"], "Wrong checksum")
                require(b"FictionalOpaqueSample" not in body, "Leaked protected sample")
                if not member["path"].startswith("Memories/"):
                    require(b"Private draft" not in body, "Leaked revision")
    require(reports["full"]["memories"] == 1, "Missing memory metadata")
    require(reports["full"]["files"] == 306, "Original count mismatch")
    require(reports["full"]["omitted"] == 3, "Opaque count mismatch")
    require(reports["context"]["conversations"] == 0, "Unexpected raw transcript")

    parts = run("split-portable", "full.zip", "--directory", "parts", "--part-mib", "1", "--plaintext")
    require(parts["parts"] > 1, "Expected multiple volumes")
    run("join-portable", "joined.zip", "--directory", "parts", "--plaintext")
    require((folder / "joined.zip").read_bytes() == (folder / "full.zip").read_bytes(), "Join failed")

    (folder / "later.txt").write_text("LaterRevision", encoding="utf-8")
    run("import", "later.txt", "--project", project)
    run("incremental", "changes.zip", "--base", "full.zip", "--plaintext")
    reports["incremental"] = run("verify-incremental", "changes.zip", "--base", "full.zip")
    require(reports["incremental"]["reused"] > 0, "No base reuse")
    vault = "delta.vault"
    run("init")
    run("import-incremental", "changes.zip", "--base", "joined.zip")
    require(run("search", "LaterRevision"), "New data missing")
    require(run("search", "محلي"), "Base data missing")
    require(run("verify")["ok"], "Incremental merge failed integrity")
    imported = run("memories")[0]
    require(imported["sensitive"] and imported["version"] == 2, "Unreviewed memory exposed")
    old = run("memory", str(imported["id"]), "--history")[0]
    require(old["sensitive"] and old["content"] == "Private draft", "Lost revision history")

    vault = "recovery.vault"
    run("init")
    run("import-portable", "lightweight.zip")
    require(run("stats")["files"] == 0, "Unexpected attachment payload")
    restored = run("reconstruct", "lightweight.zip", "--directory", "chosen")
    require(restored["matched"] == 1, "Unexpected directory matches")
    run("import-portable", "joined.zip")
    require(run("stats")["files"] == 306, "Missing attachments")
    require(run("verify")["ok"], "Round-trip integrity failed")
    print(json.dumps(reports, indent=2))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        check(args.cli.resolve(strict=True), Path(tmp))


if __name__ == "__main__":
    main()
