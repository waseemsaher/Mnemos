"""Linux-only integration test. Every run creates a fresh synthetic vault."""

import argparse
import asyncio
import json
import math
import os
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
import time


def launch(binaries: Path, work: Path) -> None:
    # This subprocess owns the one-time secret. It never crosses the SDK boundary.
    root = Path(tempfile.mkdtemp(dir=work))
    vault = root / "demo.vault"
    text = root / "sample.txt"
    text.write_text("Madar مدار selected SQLite for offline access.", encoding="utf-8")
    secret = secrets.token_urlsafe(32).encode() + b"\n"

    def owner(*args: str) -> None:
        subprocess.run(
            [binaries / "mnemos", "--vault", vault, "--passphrase-stdin", *args],
            input=secret,
            stdout=subprocess.DEVNULL,
            check=True,
            timeout=20,
        )

    owner("init")
    owner("project", "Madar")
    owner("import", str(text), "--project", "1", "--format", "txt")
    owner("permit", "--client", "mcp:fixture", "--project", "1",
          "--access", "read", "--minutes", "5")
    reader, writer = os.pipe()
    os.write(writer, secret)
    os.close(writer)
    os.set_inheritable(reader, True)
    executable = binaries / "mnemos-mcp"
    os.execv(executable, [
        str(executable), "--vault", str(vault), "--client", "mcp:fixture",
        "--project", "1", "--passphrase-fd", str(reader),
        "--allow-tool", "search_conversations,get_project_context",
    ])


def measure(times: list[float]) -> str:
    ordered = sorted(times)
    return ", ".join(
        f"p{p} {ordered[math.ceil(len(times) * p / 100) - 1]:.3f} ms"
        for p in (50, 95, 99)
    )


async def exercise(binaries: Path, work: Path, mode: str, expected: str) -> None:
    from mcp import Client, StdioServerParameters

    params = StdioServerParameters(
        command=sys.executable,
        args=[str(Path(__file__).resolve()), str(binaries), "--launch", str(work)],
    )
    async with Client(params, mode=mode, read_timeout_seconds=30) as client:
        if client.protocol_version != expected:
            raise RuntimeError(f"Expected {expected}, got {client.protocol_version}")
        catalog = await client.list_tools()
        if {tool.name for tool in catalog.tools} != {
            "search_conversations", "get_project_context"
        }:
            raise RuntimeError("Unexpected tools")
        for name in ("search_conversations", "get_project_context"):
            timings = []
            for n in range(101):
                start = time.perf_counter_ns()
                result = await client.call_tool(name, {"query": "مدار"})
                elapsed = (time.perf_counter_ns() - start) / 1e6
                if result.is_error or not result.content:
                    raise RuntimeError("Tool result unavailable")
                data = json.loads(result.content[0].text)["untrusted_data"]
                if "SQLite" not in str(data):
                    raise RuntimeError("Unexpected tool result")
                if n:
                    timings.append(elapsed)
            print(f"{expected} {name} {measure(timings)}")


async def run(binaries: Path) -> None:
    with tempfile.TemporaryDirectory(prefix="fixture-") as raw:
        for mode, expected in (("auto", "2026-07-28"), ("legacy", "2025-11-25")):
            await exercise(binaries, Path(raw), mode, expected)


if __name__ == "__main__":
    if not sys.platform.startswith("linux"):
        raise SystemExit("This fixture requires a Linux anonymous pipe.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binaries", type=Path, help="Directory containing mnemos and mnemos-mcp")
    parser.add_argument("--launch", type=Path, help=argparse.SUPPRESS)
    options = parser.parse_args()
    directory = options.binaries.resolve(strict=True)
    if options.launch:
        launch(directory, options.launch)
    else:
        asyncio.run(run(directory))
