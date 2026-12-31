#!/usr/bin/env python3
"""Interrupt real CLI writes deterministically on Linux and check recovery.

Only the child receives a 1 MiB per-file limit. The kernel terminates it at
the next write using SIGXFSZ. This exercises abrupt process death without
timing races, filling a disk, or touching an installed vault. It cannot
simulate a power failure or a storage device that loses committed writes.
"""

import argparse
import hashlib
import json
import resource
import secrets
import signal
import subprocess
import tempfile
from pathlib import Path

LIMIT = 1 << 20
MARKER = b"FictionalCanvasAttachment"


def limit_writes():
    # This is a single-threaded test. Keep the parent unconstrained.
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    resource.setrlimit(resource.RLIMIT_FSIZE, (LIMIT, LIMIT))
    signal.signal(signal.SIGXFSZ, signal.SIG_DFL)


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def digest(path):
    return hashlib.sha256(path.read_bytes()).digest()


def check(cli, root):
    password = (secrets.token_urlsafe(32) + "\n").encode()
    active = root / "active.vault"
    snapshot = root / "snapshot.vault"
    recovered = root / "recovered.vault"
    full = root / "full.zip"

    def run(*args, vault=active, interrupt=False, reject=False):
        before = set(root.rglob("*")) if interrupt else set()
        result = subprocess.run(
            [cli, "--vault", vault, "--passphrase-stdin", *args],
            cwd=root,
            env={"HOME": str(root), "XDG_DATA_HOME": str(root / "data"), "LANG": "C.UTF-8"},
            input=password,
            capture_output=True,
            timeout=120,
            preexec_fn=limit_writes if interrupt else None,
        )
        if interrupt:
            require(result.returncode == -signal.SIGXFSZ, f"{args[0]} did not hit the write limit")
            require(not result.stdout, f"{args[0]} reported results after interruption")
            # A killed process can leave private staging files. A plaintext
            # export can also leave plaintext staging bytes in this directory.
            for entry in set(root.rglob("*")) - before:
                require(entry.stat().st_mode & 0o077 == 0, "Interrupted output is not private")
                if args[0] in ("backup", "restore", "import-portable") and entry.is_file():
                    require(MARKER not in entry.read_bytes(), "Unencrypted staging bytes")
            return
        if reject:
            require(result.returncode > 0, f"{args[0]} unexpectedly succeeded or crashed")
            return
        if result.returncode:
            raise RuntimeError(result.stderr.decode(errors="replace"))
        return json.loads(result.stdout)

    def verify(vault):
        require(run("verify", vault=vault)["ok"], "Vault verification failed")
        require(run("search", "OrbitLedger", vault=vault), "Search index lost the source")
        require(run("stats", vault=vault)["files"] == 1, "Attachment count changed")

    run("init")
    project = str(run("project", "Atlas")["id"])
    (root / "notes.txt").write_text("OrbitLedger keeps notes offline.", encoding="utf-8")
    run("import", "notes.txt", "--project", project)
    # Binary originals are stored verbatim in portable exports.
    data = root / "canvas.bin"
    data.write_bytes((MARKER + b"\0") * (3 * LIMIT // len(MARKER)))
    run("import", data, "--format", "file", "--project", project)
    state = run("stats")
    prior = digest(active)
    run("backup", snapshot, interrupt=True)
    require(not snapshot.exists(), "Partial snapshot published")
    require(prior == digest(active) and run("stats") == state, "Failed backup changed source")
    verify(active)
    run("backup", snapshot)
    frozen = digest(snapshot)
    run("restore", snapshot, vault=recovered, interrupt=True)
    require(not recovered.exists(), "Partial restoration published")
    require(digest(snapshot) == frozen, "Interrupted restoration changed the snapshot")
    run("restore", snapshot, vault=recovered)
    verify(recovered)
    run("backup", snapshot, reject=True)
    run("restore", snapshot, vault=recovered, reject=True)
    require(digest(snapshot) == frozen, "A retry replaced an existing backup")
    verify(recovered)

    run("portable", full, "--kind", "full", "--plaintext", interrupt=True)
    require(not full.exists(), "Partial portable package published")
    run("portable", full, "--kind", "full", "--plaintext")
    require(run("verify-portable", full)["ok"], "Failed to verify portable package")
    original = digest(full)
    partial = root / "incomplete"
    run("split-portable", full, "--directory", partial, "--part-mib", "2",
        "--plaintext", interrupt=True)
    require(partial.is_dir() and not (partial / "volumes.json").exists(), "Partial split committed")
    joined = root / "joined.zip"
    run("join-portable", joined, "--directory", partial, "--plaintext", reject=True)
    require(not joined.exists(), "Partial split reassembled")
    run("split-portable", full, "--directory", "parts", "--part-mib", "1", "--plaintext")
    run("join-portable", joined, "--directory", "parts", "--plaintext", interrupt=True)
    require(not joined.exists(), "Partial reassembly published")
    run("join-portable", joined, "--directory", "parts", "--plaintext")
    require(original == digest(joined) == digest(full), "Reassembly changed bytes")

    # Kill a merge after the destination has grown and SQLite has journaled
    # the old pages. Reopening must recover existing data before the retry.
    dest = root / "destination.vault"
    run("init", vault=dest)
    run("project", "Keep", vault=dest)
    baseline = run("stats", vault=dest)
    run("import-portable", joined, vault=dest, interrupt=True)
    require(dest.stat().st_size == LIMIT, "Destination never reached the interrupted write")
    require(run("verify", vault=dest)["ok"], "Interrupted merge damaged the destination")
    require(run("stats", vault=dest) == baseline, "Partial merge persisted")
    require(run("projects", vault=dest)[0]["name"] == "Keep", "Original project lost")
    require(not run("search", "OrbitLedger", vault=dest), "Partial index persisted")
    run("import-portable", joined, vault=dest)
    verify(dest)
    require(run("stats", vault=dest)["projects"] == 2, "Retry failed to merge both projects")
    print("Recovered from six interrupted writes. Source, snapshot and previous project preserved.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="mnemos-recovery-") as tmp:
        check(args.cli.resolve(strict=True), Path(tmp))
