#!/usr/bin/python3 -I
"""Linux desktop timing with a private, software-only compositor for every launch."""

import argparse
import csv
import hashlib
import io
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import sys
import time

HERE = Path(__file__).resolve()
INSIDE = Path("/bench/runner.py")
APP = "/bench/mnemos-desktop"
RUNTIME = Path("/run/fixture")
NULL = subprocess.DEVNULL
ENV = {
    "PATH": "/usr/bin:/bin",
    "LANG": "C.UTF-8",
    "HOME": "/home/fixture",
    "USER": "fixture",
    "LOGNAME": "fixture",
    "XDG_CONFIG_HOME": "/home/fixture/config",
    "XDG_DATA_HOME": "/home/fixture/data",
    "XDG_CACHE_HOME": "/home/fixture/cache",
    "XDG_RUNTIME_DIR": str(RUNTIME),
    "GIO_USE_VFS": "local",
    "GSETTINGS_BACKEND": "memory",
    "GTK_USE_PORTAL": "0",
    "NO_AT_BRIDGE": "1",
    "WLR_BACKENDS": "headless",
    "WLR_HEADLESS_OUTPUTS": "1",
    "WLR_RENDERER": "pixman",
    "GDK_BACKEND": "wayland",
    "LIBGL_ALWAYS_SOFTWARE": "1",
    "WEBKIT_DISABLE_DMABUF_RENDERER": "1",
    "OMP_THREAD_LIMIT": "1",
}


class CheckFailed(Exception):
    """Only fixed, non-sensitive messages may leave the isolated worker."""


def require(condition, reason):
    if not condition:
        raise CheckFailed(reason)


def sandbox(binary, reference, idle_seconds):
    # Deliberately no host display sockets, bus, devices, /home, /etc, /sys or
    # writable host mounts. The two bind mounts below expose just the test inputs.
    args = [
        "/usr/bin/bwrap", "--unshare-all", "--die-with-parent", "--new-session",
        "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp",
        "--tmpfs", "/run", "--tmpfs", "/home", "--tmpfs", "/var",
        "--tmpfs", "/etc", "--ro-bind", "/etc/fonts", "/etc/fonts",
        "--ro-bind", "/usr/bin", "/usr/bin", "--ro-bind", "/usr/lib", "/usr/lib",
        "--ro-bind", "/usr/share", "/usr/share",
        "--symlink", "usr/bin", "/bin", "--symlink", "usr/lib", "/lib",
        "--symlink", "usr/lib64", "/lib64", "--symlink", "lib", "/usr/lib64",
        "--ro-bind", str(HERE), str(INSIDE), "--ro-bind", str(binary), APP,
        "--chdir", "/tmp", "--clearenv",
    ]
    for key, value in ENV.items():
        args += ["--setenv", key, value]
    args += ["--", "/usr/bin/python3", "-I", "-B", str(INSIDE), "setup"]
    try:
        run = subprocess.run(
            args, env={"PATH": ENV["PATH"]}, capture_output=True, timeout=45 + idle_seconds,
            input=json.dumps([reference, idle_seconds]).encode(),
        )
    except OSError:
        raise CheckFailed("Bubblewrap is unavailable") from None
    except subprocess.TimeoutExpired:
        raise CheckFailed("isolated worker timed out") from None
    try:
        result = json.loads(run.stdout)
    except ValueError:
        raise CheckFailed("could not run the private Bubblewrap worker") from None
    if "error" in result:
        raise CheckFailed(result["error"])
    require(run.returncode == 0, "isolated worker failed")
    return result


def setup():
    # All paths below are in the short-lived namespace.
    require(not any(Path(path).exists() for path in ["/dev/dri", "/etc/passwd", RUNTIME]),
            "unsafe device, user or socket setup")
    os.umask(0o077)
    uid, gid = os.getuid(), os.getgid()
    for folder in ["HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_RUNTIME_DIR"]:
        Path(ENV[folder]).mkdir(mode=0o700)
    Path("/etc/passwd").write_text(f"fixture:x:{uid}:{gid}:Fixture:/home/fixture:/bin/false\n")
    Path("/etc/group").write_text(f"fixture:x:{gid}:\n")
    Path("/etc/machine-id").write_text(os.urandom(16).hex() + "\n")
    Path("/etc/nsswitch.conf").write_text("passwd: files\ngroup: files\nhosts: files\n")
    Path("/tmp/bus.conf").write_text("""
        <busconfig>
          <type>session</type>
          <listen>unix:tmpdir=/tmp</listen>
          <auth>EXTERNAL</auth>
          <policy context="default">
            <allow send_destination="*"/>
            <allow receive_sender="*"/>
            <allow own="*"/>
          </policy>
        </busconfig>
    """)
    Path("/tmp/sway.conf").write_text(
        "default_border none\ndefault_floating_border none\n"
        "xwayland disable\noutput HEADLESS-1 mode 1270x842\n"
    )
    os.execv("/usr/bin/dbus-run-session", [
        "dbus-run-session", "--config-file=/tmp/bus.conf", "--",
        "/usr/bin/python3", "-I", "-B", str(INSIDE), "worker",
    ])


def tree():
    state = subprocess.run(
        ["swaymsg", "-t", "get_tree", "-r"], capture_output=True, timeout=2,
    )
    return json.loads(state.stdout) if state.returncode == 0 else {}


def connect(compositor):
    deadline = time.monotonic() + 8
    while time.monotonic() < deadline:
        require(compositor.poll() is None, "private Sway startup failed")
        wayland = next(RUNTIME.glob("wayland-[0-9]"), None)
        ipc = next(RUNTIME.glob("sway-ipc.*.sock"), None)
        if wayland and ipc and wayland.is_socket() and ipc.is_socket():
            os.environ.update(WAYLAND_DISPLAY=wayland.name, SWAYSOCK=str(ipc))
            if tree().get("type") == "root":
                return
        time.sleep(0.025)
    raise CheckFailed("private Sway IPC unavailable")


def mapped(node, pid):
    if node.get("pid") == pid and node.get("visible"):
        return True
    children = node.get("nodes", []) + node.get("floating_nodes", [])
    return any(mapped(child, pid) for child in children)


def capture():
    # The middle of the single 1270 x 842 headless output contains the form.
    data = subprocess.run(
        ["grim", "-g", "380,40 510x760", "-t", "ppm", "-"],
        capture_output=True, timeout=3, check=True,
    ).stdout
    captured = time.monotonic_ns()
    require(data.startswith(b"P6\n510 760\n255\n"), "unexpected capture geometry")
    return data, captured


def fingerprint(ppm, boxes):
    image = memoryview(ppm)[len(b"P6\n510 760\n255\n"):]
    require(len(image) == 510 * 760 * 3, "incomplete compositor frame")
    digest = hashlib.sha256()
    for x, y, w, h in boxes:
        require(0 <= x < x + w <= 510 and 0 <= y < y + h <= 760, "invalid OCR box")
        for row in range(y, y + h):
            start = (row * 510 + x) * 3
            digest.update(image[start:start + w * 3])
    return digest.hexdigest()


def calibrate(ppm):
    # Find the glyphs once before timing. No OCR runs during a measured launch.
    for mode in ["6", "11"]:
        ocr = subprocess.run(
            ["tesseract", "stdin", "stdout", "-l", "eng", "--psm", mode, "tsv"],
            input=ppm, capture_output=True, timeout=10, check=True,
        )
        words = []
        coords = []
        for row in csv.DictReader(io.StringIO(ocr.stdout.decode()), delimiter="\t"):
            if row["level"] == "5" and row["text"]:
                words.append(row["text"].strip(".:").lower())
                coords.append([int(row[k]) for k in ["left", "top", "width", "height"]])
        boxes = []
        for phrase in [["create", "your", "vault"], ["confirm", "passphrase"]]:
            i = next((i for i in range(len(words)) if words[i:i + len(phrase)] == phrase), None)
            if i is None:
                break
            boxes.extend(coords[i:i + len(phrase)])
        else:
            return {"boxes": boxes, "fingerprint": fingerprint(ppm, boxes)}
    raise CheckFailed("OCR could not verify the first-run vault form")


def trial(reference, idle_seconds):
    with subprocess.Popen(["sway", "-c", "/tmp/sway.conf"], stdin=NULL, stdout=NULL, stderr=NULL) as wm:
        try:
            connect(wm)
            start = time.monotonic_ns()
            app = subprocess.Popen([APP], stdin=NULL, stdout=NULL, stderr=NULL)
            try:
                deadline = start + 12_000_000_000
                while not mapped(tree(), app.pid):
                    require(app.poll() is None, "desktop exited before mapping")
                    require(time.monotonic_ns() < deadline, "no mapped Mnemos window")
                    time.sleep(0.015)
                first = time.monotonic_ns()
                if reference is None:
                    time.sleep(1.5)
                    return calibrate(capture()[0])
                while True:
                    require(app.poll() is None, "desktop exited during paint")
                    require(time.monotonic_ns() < deadline, "vault form did not match calibration")
                    frame, seen = capture()
                    if fingerprint(frame, reference["boxes"]) == reference["fingerprint"]:
                        break
                    time.sleep(0.010)
                result = {"mapped": (first - start) / 1e6, "visible": (seen - start) / 1e6}
                if idle_seconds:
                    result.update(idle(app, idle_seconds))
                return result
            finally:
                app.terminate()
                app.wait(timeout=4)
        finally:
            wm.terminate()


def worker():
    # Internal entry points are available only at the private mount location.
    try:
        if sys.argv[1:] == ["setup"]:
            setup()
        require(sys.argv[1:] == ["worker"], "unrecognized worker stage")
        result = trial(*json.load(sys.stdin))
    except CheckFailed as error:
        result = {"error": str(error)}
    except Exception as error:
        result = {"error": "worker " + type(error).__name__}
    print(json.dumps(result), flush=True)

def process_tree(app):
    """Follow only this desktop's descendants, including children of GTK worker threads."""
    queue = [app.pid]
    members = {}
    while queue:
        pid = queue.pop()
        if pid in members:
            continue
        proc = Path("/proc") / str(pid)
        stat = (proc / "stat").read_text().rsplit(")", 1)[1].split()
        require(stat[0] != "Z", "a desktop process exited during sampling")
        name = (proc / "comm").read_text().strip()
        memory = {}
        for line in (proc / "smaps_rollup").read_text().splitlines():
            key, _, value = line.partition(":")
            if key in {"Rss", "Pss"}:
                memory[key] = int(value.split()[0])
        require(len(memory) == 2, "incomplete process accounting")
        # /proc/PID/stat fields 14, 15 and 22. The first field here is state (3).
        members[pid] = {
            "identity": (stat[19], name),
            "ticks": int(stat[11]) + int(stat[12]),
            "pss": memory["Pss"] / 1024,
            "rss": memory["Rss"] / 1024,
        }
        for children in (proc / "task").glob("*/children"):
            try:
                queue.extend(int(child) for child in children.read_text().split())
            except FileNotFoundError:
                # A short-lived thread ended between listing and reading.
                pass
    names = [p["identity"][1] for p in members.values()]
    for role in ["WebKitWeb", "WebKitNetwork"]:
        require(any(role in name for name in names), "missing " + role + " process")
    return members


def idle(app, seconds):
    time.sleep(2)
    samples = []
    begin = time.monotonic()
    for i in range(seconds + 1):
        if i:
            time.sleep(max(0, begin + i - time.monotonic()))
        require(app.poll() is None, "desktop exited while idle")
        members = process_tree(app)
        identity = {pid: p["identity"] for pid, p in members.items()}
        if not samples:
            initial = identity
        require(initial == identity, "process tree changed during idle measurement")
        samples.append({
            "time": time.monotonic(),
            "ticks": sum(p["ticks"] for p in members.values()),
            "app_pss": members[app.pid]["pss"],
            "tree_pss": sum(p["pss"] for p in members.values()),
            "tree_rss": sum(p["rss"] for p in members.values()),
        })
    first, last = samples[0], samples[-1]
    cpu = (last["ticks"] - first["ticks"]) / os.sysconf("SC_CLK_TCK")
    result = {
        "process_count": len(initial),
        "cpu_one_core_pct": cpu / (last["time"] - first["time"]) * 100,
    }
    for metric in ["app_pss", "tree_pss", "tree_rss"]:
        result[metric + "_mib"] = statistics.fmean(s[metric] for s in samples)
    return result


def aggregate(runs, args):
    def summary(key):
        values = sorted(r[key] for r in runs if key in r)
        return {
            "min": round(values[0], 3),
            "median": round(statistics.median(values), 3),
            "max": round(values[-1], 3),
        }

    def timing(key):
        values = sorted(r[key] for r in runs)
        return {f"p{p}": round(values[math.ceil(p * len(values) / 100) - 1], 3)
                for p in (50, 95, 99)}

    return {
        "calibration_runs_excluded": 1,
        "startup_trials": args.trials,
        "mapped_ms": timing("mapped"),
        "visible_vault_form_ms": timing("visible"),
        "idle_trials": args.idle_trials,
        "settle_seconds": 2,
        "idle_seconds_per_trial": args.idle_seconds,
        "idle": {key: summary(key) for key in [
            "process_count", "app_pss_mib", "tree_pss_mib", "tree_rss_mib", "cpu_one_core_pct",
        ]},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, help="A release executable within this checkout")
    parser.add_argument("--trials", type=int, default=20)
    parser.add_argument("--idle-trials", type=int, default=5)
    parser.add_argument("--idle-seconds", type=int, default=10)
    args = parser.parse_args()
    binary = args.binary.resolve()
    require(binary.is_relative_to(HERE.parents[1]) and binary.is_file() and os.access(binary, os.X_OK),
            "choose an executable from this project")
    require(3 <= args.trials <= 100 and 1 <= args.idle_trials <= args.trials and 1 <= args.idle_seconds <= 60,
            "use 3–100 launches, at least one idle trial and 1–60 idle seconds")
    reference = sandbox(binary, None, 0)
    runs = [sandbox(binary, reference, args.idle_seconds if i < args.idle_trials else 0)
            for i in range(args.trials)]
    print(json.dumps(aggregate(runs, args), indent=2))


if __name__ == "__main__":
    if HERE == INSIDE:
        worker()
    else:
        try:
            main()
        except CheckFailed as failure:
            sys.exit(f"Desktop benchmark stopped. {failure}.")
