#!/usr/bin/env python3
"""Run a trusted, freshly built Linux package in a disposable home."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import struct
import subprocess
import tempfile


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def fingerprint(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def verify_files(package):
    # Compare the inventory to the entire tree before running anything.
    expected = {}
    for line in (package / "SHA256SUMS").read_text().splitlines():
        digest, name = line.split("  ", 1)
        name = name.removeprefix("./")
        require(name not in expected, "duplicate package entry")
        expected[name] = digest
    actual = {}
    for path in package.rglob("*"):
        require(not path.is_symlink(), "unexpected package link")
        if not path.is_dir() and path != package / "SHA256SUMS":
            require(path.is_file(), "unexpected package entry")
            actual[path.relative_to(package).as_posix()] = fingerprint(path)
    require(actual == expected, "package contents do not match the inventory")
    for guide in package.rglob("*.md"):
        for href in re.findall(r"\]\(([^\s)]+)\)", guide.read_text(encoding="utf-8")):
            if href.startswith(("https://", "http://", "mailto:", "#")):
                continue
            target = (guide.parent / href.split("#", 1)[0]).resolve()
            require(target.is_relative_to(package) and target.is_file(),
                    f"missing offline link in {guide.name}")
    return len(expected)


def verify(package, home, install):
    data = home / "Data"
    env = {
        "HOME": str(home),
        "PATH": "/usr/bin:/bin",
        "XDG_DATA_HOME": str(data),
        "XDG_CONFIG_HOME": str(home / "config"),
        "XDG_CACHE_HOME": str(home / "cache"),
        "LANG": "C.UTF-8",
    }
    phrase = secrets.token_hex(20)
    key = (phrase + "\n").encode()
    vault = data / "Mnemos/memory.vault"
    snapshot = home / "test.snapshot"
    recovery = home / "fresh.vault"
    unrelated = home / "journal"
    unrelated.write_text("Fictional unrelated file.\n")
    binaries = home / ".local/bin" if install else package / "bin"

    def run(*args, stdin=b"", pass_fds=(), failure=False):
        completed = subprocess.run(
            args, cwd=home, env=env, input=stdin, capture_output=True,
            timeout=30, pass_fds=pass_fds,
        )
        require(phrase.encode() not in completed.stdout + completed.stderr,
                "passphrase appeared in output")
        if (completed.returncode != 0) != failure:
            label = Path(args[0]).name
            if label in ("install.sh", "uninstall.sh"):
                # Only these two scripts receive an empty input in the test home.
                detail = completed.stderr.decode(errors="replace").strip()[:500]
                raise RuntimeError(f"{label} exited with {completed.returncode}. {detail}")
            raise RuntimeError(f"unexpected result running {label}, exit {completed.returncode}")
        return completed.stdout

    def cli(*args):
        return json.loads(run(binaries / "mnemos", "--passphrase-stdin", *args, stdin=key))

    if install:
        run(package / "install.sh", "--desktop-entry")
        require(not vault.exists(), "installer created a vault")
        require((data / "applications/io.github.waseemsaher.mnemos.desktop").is_file(),
                "missing application launcher")
    for name in ("mnemos", "mnemos-local", "mnemos-native", "mnemos-mcp", "mnemos-desktop", "mnemos-service", "mnemos-service-client"):
        binary = binaries / name
        require(os.access(binary, os.X_OK), f"missing executable {name}")
        require(fingerprint(binary) == fingerprint(package / "bin" / name), "changed executable")
        dependencies = run("ldd", binary)
        require(b"not found" not in dependencies, f"missing shared library for {name}")

    require(cli("init")["projects"] == 0, "expected an empty vault")
    require(vault.is_file() and vault.stat().st_mode & 0o077 == 0, "vault is not private")
    cli("project", "Madar")
    sample = package / "examples/madar.json"
    require(cli("import", "--project", "1", sample)["imported"] == 2, "wrong import count")
    require(cli("import", "--project", "1", sample)["duplicates"] == 2, "duplicates not detected")
    require(cli("search", "SQLite")[0]["title"] == "Offline design", "English search")
    require(cli("search", "الخريطة")[0]["title"] == "تجربة الخريطة", "Arabic search")

    notes = package / "examples/field-notes.txt"
    load = ["import", "--project", "1", "--format", "transcript", notes]
    require(cli(*load)["imported"] == 1, "timestamped chat import")
    require(cli(*load)["duplicates"] == 1, "duplicate timestamped chat")
    require(cli("search", "contour")[0]["title"] == "field-notes", "owner search")
    require(not cli("search", "omitted"), "transcript header was indexed")
    request = ["context", "--project", "1", "--destination", "sample-2"]
    draft = cli(*request)
    require("contour" not in draft["text"], "sensitive chat in context")
    require(len(draft["sources"]) == 3 and draft["estimated_tokens"] <= 500, "unexpected draft")
    require(cli(*request, "--confirm-shared", draft["review"])["confirmed"], "confirmation")
    require(cli(*request, "--retained")["text"] == "", "repeated excerpts")
    require(cli(*request)["text"] == draft["text"], "fresh handoff missing text")

    ids = json.loads((package / "extension/identifiers.json").read_text())
    messages = [
        {"op": "hello"},
        {"op": "unlock", "mode": "review", "passphrase": phrase},
        {"op": "search", "project": 1, "query": "SQLite"},
    ]
    frames = [json.dumps(message).encode() for message in messages]
    data_out = run(binaries / "mnemos-native", f"chrome-extension://{ids['chromiumId']}/",
                   stdin=b"".join(struct.pack("=I", len(frame)) + frame for frame in frames))
    replies = []
    while data_out:
        length, = struct.unpack("=I", data_out[:4])
        require(0 < length <= len(data_out) - 4, "invalid Native Messaging frame")
        replies.append(json.loads(data_out[4:4 + length])["data"])
        data_out = data_out[4 + length:]
    require(len(replies) == 3 and replies[0]["protocol"] == 2, "native protocol")
    require(replies[2][0]["title"] == "Offline design", "native search")

    # No approval argument. This builds an exact local preview without a model.
    plan = json.loads(run(binaries / "mnemos-local", "summarize", "--project", "1",
                          "--model", "demo:local", "--passphrase-stdin", stdin=key))
    require(plan["status"] == "preview" and plan["network_requests"] == 0, "local preview")
    require("SQLite" in plan["post"]["body"]["prompt"], "missing preview input")

    cli("permit", "--project", "1", "--client", "mcp:fixture", "--access", "read", "--minutes", "5")
    message = {"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {"_meta": {
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
    }}}
    reader, writer = os.pipe()
    try:
        with os.fdopen(writer, "wb") as pipe:
            pipe.write(key)
        response = run(binaries / "mnemos-mcp", "--project", "1", "--client", "mcp:fixture",
                       "--allow-tool", "search_conversations", "--passphrase-fd", str(reader),
                       pass_fds=(reader,), stdin=(json.dumps(message) + "\n").encode())
    finally:
        os.close(reader)
    tools = json.loads(response)["result"]["tools"]
    require([tool["name"] for tool in tools] == ["search_conversations"], "MCP allowlist")

    cli("backup", snapshot)
    before = fingerprint(snapshot)
    run(binaries / "mnemos", "--passphrase-stdin", "--vault", recovery, "restore", snapshot,
        stdin=b"wrong synthetic passphrase\n", failure=True)
    require(not recovery.exists(), "failed recovery published a file")
    restored = cli("--vault", recovery, "restore", snapshot)
    require(restored["messages"] == 5, "recovery count")
    require(cli("--vault", recovery, "verify")["ok"], "restored vault verification")
    require(cli("--vault", recovery, *request, "--retained")["text"] == draft["text"],
            "recovery assumed the destination still had earlier excerpts")
    policy = cli("--vault", recovery, "privacy")
    require(not any(p["client"].startswith("mcp:") and p["access"] in ("read", "write")
                    for p in policy["permissions"]), "recovery reactivated an MCP grant")
    require(fingerprint(snapshot) == before, "snapshot changed")
    if install:
        keep = {p: fingerprint(p) for p in (vault, recovery, snapshot, unrelated)}
        run(binaries.joinpath("mnemos").resolve().parents[1] / "uninstall.sh")
        for path, digest in keep.items():
            require(fingerprint(path) == digest, "removal changed data")
        require(not any(binaries.iterdir()), "removal left commands")
        require(not any((data / "applications").iterdir()), "removal left a launcher")
        run(package / "install.sh", "--cli-only")
        require(cli("verify")["ok"], "reinstalled CLI could not open the original vault")
        run(package / "uninstall.sh")
        require(fingerprint(snapshot) == before, "second removal changed the snapshot")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path, help="Trusted extracted package directory")
    parser.add_argument("--install", action="store_true", help="Also exercise both installers and removal")
    args = parser.parse_args()
    package = args.package.resolve(strict=True)
    checked = verify_files(package)
    with tempfile.TemporaryDirectory(prefix="mnemos package ", dir="/tmp") as directory:
        verify(package, Path(directory), args.install)
    print(f"Verified {checked} files, CLI, native host, local preview, MCP and fresh recovery.")
    if args.install:
        print("Verified installation, removal, CLI-only reinstall and data preservation.")


if __name__ == "__main__":
    main()
