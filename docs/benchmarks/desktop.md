# Linux desktop startup and idle use

The [benchmark](../../scripts/desktop-benchmark.py) runs the packaged frontend in the actual Tauri executable. It measures the first-run vault form in default Lightweight mode. It never enters a passphrase or opens an existing vault.

## Reproduce

Use a Linux x86-64 system with unprivileged user namespaces, Bubblewrap, Sway, a session D-Bus daemon, `grim`, Tesseract with English language data and Python 3.10 or later. Build the [release executable](../desktop/README.md#build-and-run) with the embedded frontend. From the repository root, run this command as a regular user.

```sh
python3 -I -B scripts/desktop-benchmark.py apps/desktop/src-tauri/target/release/mnemos-desktop
```

An alternate executable must resolve to a regular executable file inside this checkout. Try `--trials 3 --idle-trials 1 --idle-seconds 2` for a short check. The default run uses 20 measured launches and five 10-second idle windows. The process prints one aggregate JSON result after all launches succeed. No screenshots, passphrases, home paths or individual launch logs are written to the checkout.

Each launch runs in a new Bubblewrap sandbox. The runner mounts the selected executable and its own script read-only, together with system programs, libraries, shared resources and font configuration. It creates a private home, XDG directories, machine ID, D-Bus session, PID namespace, network namespace, device tree and headless Sway socket. No host home, display, keyring, network interface or GPU device is passed through. Sway uses the headless backend with Pixman, Xwayland disabled and a single 1270 × 842 output. GTK uses Wayland and software rendering. The script stops if it cannot establish isolation or recognize the form.

## Results on the reference machine

The measured release executable came from revision `8561aaa`. Its SHA-256 digest was `a752206ad38a6d8c55104b1e10c8f2ff1cc8dd86c164b761202c8cb3292b090a`. The 2026-12-31 run used an AMD Ryzen 5 5625U, 12 logical CPUs, 15,324 MiB RAM, Omarchy Linux 7.3.6-17-omarchy on x86-64, Rust 1.101.0, GTK 3.24.52, WebKitGTK 2.54.3, Sway 1.12, Bubblewrap 0.13.1, D-Bus 1.16.4, grim 1.5.0, Tesseract 5.5.5 and Python 3.14.10.

| Time from launch | p50 ms | p95 ms | p99 ms |
| --- | ---: | ---: | ---: |
| First mapped window | 302.113 | 470.669 | 470.805 |
| First visible vault form | 636.704 | 1000.414 | 1006.270 |

The form appeared in about 637 ms at p50. The measured p95 and p99 were slightly above one second. These samples do not establish a sub-second startup guarantee.

| Idle measure | Minimum | Median | Maximum |
| --- | ---: | ---: | ---: |
| Processes in the app tree | 3 | 3 | 3 |
| Desktop parent PSS (MiB) | 105.268 | 129.891 | 132.379 |
| Complete app tree PSS (MiB) | 189.562 | 247.655 | 253.552 |
| Summed app tree RSS (MiB) | 400.742 | 401.194 | 401.744 |
| App tree CPU (% of one logical CPU) | 0.1 | 0.2 | 0.3 |

## Measurement boundaries

**Startup** starts immediately before creating the desktop process, after the private compositor is ready. One excluded calibration launch primes the host page cache. The runner waits for a stable form and uses Tesseract to locate the words “Create your vault” and “Confirm passphrase” in a cropped compositor frame. Only the bounding boxes and a digest of their synthetic pixels pass to timed workers.

For each measured launch, the runner checks Sway's window tree for a visible node owned by the exact application PID. It waits 15 ms between unsuccessful queries. It then captures the middle 510 × 760 pixels with `grim`, waiting 10 ms between unsuccessful comparisons. Visible form time ends at completion of the first capture whose glyph pixels exactly match calibration. OCR is outside the timed trials. No frame is accepted merely because a window exists.

Both timestamps are approximate upper bounds. They include polling, subprocess overhead, compositor scheduling and capture time. The visual check does not establish input responsiveness or measure passphrase verification, dashboard load, a populated account, cold boot, GPU acceleration or a physical 4 GB machine. Changing fonts or the form copy can invalidate the template. Percentiles use nearest ranks. With 20 trials, p99 is the slowest sample.

**Idle** begins two seconds after the form is visible on the first five timed launches. Each 10-second interval includes 11 memory snapshots one second apart. The script reads `/proc` only inside the private PID namespace, follows the desktop’s children through every thread and verifies the WebKit web-content and network helpers. It rejects changes to the sampled PID and process start-time set. Sway, D-Bus, capture tools and the Python runner are excluded. Transient helpers entirely between samples can escape accounting.

Memory uses `smaps_rollup` in MiB. Proportional set size (PSS) divides shared pages among their mappings. Summed resident set size (RSS) can count shared pages repeatedly. The table summarizes the per-launch mean snapshots across five launches. CPU uses the tree's change in user plus system ticks divided by elapsed monotonic time, with 100% representing one logical CPU. The reference kernel reports 100 ticks per second. Small changes near zero are sensitive to tick granularity and other workloads.

These figures cover the open desktop while waiting at its first-run form. The project's background service targets apply to different processes. The script never starts a model, browser extension or standalone MCP process.
