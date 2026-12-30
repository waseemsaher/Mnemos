#!/usr/bin/env python3
"""Generate a synthetic migration ZIP or validate a CLI build with disposable data."""

import argparse
import csv
import hashlib
import io
import json
import random
import secrets
import subprocess
import tempfile
import time
import zipfile
from pathlib import Path


def add(out, name, data):
    entry = zipfile.ZipInfo(name, (2024, 1, 1, 0, 0, 0))
    if len(data) < 4096:
        entry.compress_type = zipfile.ZIP_DEFLATED
    out.writestr(entry, data)


def nested(name, data):
    stream = io.BytesIO()
    with zipfile.ZipFile(stream, "w") as out:
        add(out, name, data)
    return stream.getvalue()


def blank_pdf():
    buf = io.BytesIO(b"")
    buf.write(b"%PDF-1.4\n")
    offsets = []
    for number, body in enumerate(
        (
            b"/Type /Catalog /Pages 2 0 R",
            b"/Type /Pages /Kids [3 0 R] /Count 1",
            b"/Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << >>",
        ),
        start=1,
    ):
        offsets.append(buf.tell())
        buf.write(b"%d 0 obj\n<< %s >>\nendobj\n" % (number, body))
    xref = buf.tell()
    buf.write(b"xref\n0 4\n0000000000 65535 f \n")
    for pos in offsets:
        buf.write(b"%010d 00000 n \n" % pos)
    buf.write(b"trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n%d\n" % xref)
    buf.write(b"%%EOF\n")
    return buf.getvalue()


def originals(mib):
    yield "Originals/notes.html", b"<p>Use local search for project Madar.</p>"
    yield "Originals/outline.pdf", blank_pdf()
    yield "Originals/src/main.rs", b"fn main() {}"
    yield "Originals/demo.apk", nested("README.txt", b"Inert package-shaped ZIP")
    yield "Originals/documents.zip", nested("notes.txt", b"NestedNotes")
    yield "Private/signing-a.jks.enc", b"FictionalOpaqueSampleA"
    yield "Private/signing-b.enc", b"FictionalOpaqueSampleB"

    rng = random.Random(2024)
    chunk, remainder = divmod(mib << 20, 298)
    for i in range(298):
        count = chunk + int(i < remainder)
        data = rng.randbytes(count) if count else f"sample{i:03d}".encode()
        yield f"Originals/fixtures/sample-{i:03d}.bin", data


def generate(path, mib, corrupt=False):
    inventory = io.StringIO(newline="")
    table = csv.writer(inventory)
    table.writerow(["Relative Path", "Size (Bytes)", "SHA-256", "Protected"])
    with zipfile.ZipFile(path, "x") as out:
        add(out, "START-HERE.md", b"# Synthetic migration sample\n")
        add(out, "All-Context.md", b"This archive contains synthetic examples.\n")
        for i in range(58):
            text = f"# Topic {i:02d}\nMadar uses SQLite for offline search. بحث محلي\n"
            add(out, f"Context/topic-{i:02d}.md", text.encode())
        for name, data in originals(mib):
            sha = hashlib.sha256(data).hexdigest()
            if corrupt and name == "Private/signing-b.enc":
                sha = "0" * 64
            table.writerow([name, len(data), sha, name.startswith("Private/")])
            add(out, name, data)
        add(out, "Inventory.csv", inventory.getvalue().encode("utf-8-sig"))


def check(cli, work, mib):
    passwd = (secrets.token_urlsafe(32) + "\n").encode()
    timings = {}

    def run(*args, vault="active.vault", measure=None, ok=True):
        start = time.perf_counter()
        result = subprocess.run(
            [cli, "--vault", work / vault, "--passphrase-stdin", *args],
            input=passwd,
            capture_output=True,
            timeout=1200,
        )
        if measure:
            timings[measure] = round(time.perf_counter() - start, 3)
        if not ok:
            if result.returncode == 0:
                raise RuntimeError("Corrupted input was accepted")
            return None
        if result.returncode:
            raise RuntimeError(result.stderr.decode(errors="replace"))
        return json.loads(result.stdout)

    def require(test, message):
        if not test:
            raise RuntimeError(message)

    fixture = work / "fixture.zip"
    invalid = work / "invalid.zip"
    snapshot = work / "snapshot.vault"
    generate(fixture, mib)
    generate(invalid, 0, corrupt=True)
    run("init")
    project = str(run("project", "Madar")["id"])
    opts = ["--project", project, "--format", "legacy"]
    run("import", invalid, *opts, ok=False)
    empty = run("stats")
    require(empty["files"] == empty["conversations"] == 0, "Partial import")
    result = run("import", fixture, *opts, measure="import")
    require(result["files"] == 308 and result["imported"] == 58, "Unexpected count")
    duplicates = run("import", fixture, *opts, measure="repeat_import")
    require(duplicates["duplicates"] == 366, "Missing duplicate detection")
    stats = run("stats")
    require(bool(run("search", "محلي")), "Arabic lookup failed")
    require(not run("search", "FictionalOpaque"), "Private text was indexed")
    require(not run("search", "NestedNotes"), "Nested ZIP was indexed")
    require(run("verify", measure="verify")["ok"], "Integrity check failed")
    run("backup", snapshot, measure="backup")
    restored = run("restore", snapshot, vault="restored.vault", measure="restore")
    for field in ("files", "conversations", "messages", "projects"):
        require(stats[field] == restored[field], "Restored counts differ")
    require(run("verify", vault="restored.vault")["ok"], "Restored integrity failed")
    files = []
    while len(files) < restored["files"]:
        page = run(
            "files", "--offset", str(len(files)), "--limit", "100", vault="restored.vault"
        )
        require(page, "Empty page")
        files.extend(page)
    private = [f for f in files if f["name"].startswith("Private/")]
    require(len(private) == 2, "Missing protected files")
    for entry in private:
        require(entry["protected"] and not entry["indexed"], "Unprotected private file")
        output = work / f'opaque-{entry["id"]}.txt'
        run("extract", str(entry["id"]), output, "--plaintext", vault="restored.vault")
        with zipfile.ZipFile(fixture) as source:
            require(output.read_bytes() == source.read(entry["name"]), "Bytes changed")

    report = {
        "archive_bytes": fixture.stat().st_size,
        "vault_bytes": (work / "active.vault").stat().st_size,
        "backup_bytes": snapshot.stat().st_size,
        "files": stats["files"],
        "messages": stats["messages"],
        "wall_seconds": timings,
    }
    try:
        import resource
        import sys

        if sys.platform == "linux":
            report["peak_child_rss_kib"] = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    except ImportError:
        pass
    print(json.dumps(report, indent=2))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--write", type=Path, help="Create a new synthetic ZIP")
    mode.add_argument("--test", type=Path, help="Run against a local CLI executable")
    parser.add_argument("--work-dir", type=Path, help="Parent for temporary test files")
    parser.add_argument("--size-mib", type=int, default=0, help="0–1024 MiB of binary data")
    args = parser.parse_args()
    if not 0 <= args.size_mib <= 1024:
        parser.error("Choose a size between 0 and 1024 MiB")
    if args.write:
        generate(args.write, args.size_mib)
    else:
        with tempfile.TemporaryDirectory(dir=args.work_dir) as temp:
            check(args.test.resolve(strict=True), Path(temp), args.size_mib)


if __name__ == "__main__":
    main()
