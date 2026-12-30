"""Linux CLI overhead on fictional data and a loopback fixture. No model needed."""

import json
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from resource import RUSAGE_CHILDREN, getrusage
from statistics import median
import subprocess
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parents[2]
BIN = ROOT / "target" / "release"
MODEL = "fixture:local"


class Fixture(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def reply(self, body):
        data = json.dumps(body).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        if self.path == "/api/status":
            self.reply({"cloud": {"disabled": True}})
        elif self.path == "/api/tags":
            self.reply({"models": [{"name": MODEL, "size": 1, "digest": "a" * 64}]})
        else:
            self.send_error(404)

    def do_POST(self):
        size = int(self.headers.get("Content-Length", 0))
        if self.path != "/api/embed" or not 1 <= size <= 65536:
            self.send_error(400)
            return
        items = json.loads(self.rfile.read(size))["input"]
        self.reply({"model": MODEL, "embeddings": [[1.0, 0.0] for _ in items]})


def measure(home, port):
    def run(*args):
        return json.loads(subprocess.check_output(
            [BIN / args[0], args[1], "--passphrase-stdin", "--vault", home / "test.vault", *args[2:]],
            input=b"fictional-orange-garden\n",
            timeout=10,
        ))

    run("mnemos", "init")
    run("mnemos", "project", "Orbit")
    fixture = home / "fixture.json"
    fixture.write_text(json.dumps([{
        "title": "Test map",
        "messages": [{"role": "user", "content": f"SQLite checkpoint {i} مدار"} for i in range(1000)]
    }]), encoding="utf-8")
    run("mnemos", "import", "--project", "1", fixture)
    assert run("mnemos", "stats")["messages"] == 1000
    query = ["search", "--project", "1", "SQLite"]
    preview = ["mnemos-local", *query, "--model", MODEL, "--port", str(port)]
    approved = [*preview, "--approve", run(*preview)["approval"]]
    samples = {"core": [], "preview": [], "fixture": []}
    for _ in range(10):
        for label, args in [
            ("core", ["mnemos", *query, "--shareable-only", "--limit", "5"]),
            ("preview", preview),
            ("fixture", approved),
        ]:
            start = time.perf_counter()
            report = run(*args)
            samples[label].append((time.perf_counter() - start) * 1000)
            if label == "fixture":
                assert report["status"] == "local_ai" and len(report["results"]) == 5
    print(json.dumps({
        "median_ms": {k: round(median(v), 2) for k, v in samples.items()},
        "max_child_rss_kib": getrusage(RUSAGE_CHILDREN).ru_maxrss
    }, indent=2))


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory, HTTPServer(("127.0.0.1", 0), Fixture) as server:
        worker = threading.Thread(target=server.serve_forever, daemon=True)
        worker.start()
        try:
            measure(Path(directory), server.server_port)
        finally:
            server.shutdown()
            worker.join()
