# Performance measurements

## 0.3 automation development milestone

The real Unix service and encrypted-vault fixture measured 50 requests at about 7.18 ms median and 8.26 ms p95, with 18.4 MiB RSS. A two-second idle sample recorded 0% CPU. This small test is not representative of a large personal archive or sustained activity. An authorized fictional generation on the existing Ollama model took 10.03 seconds and reported 2.67 GiB peak VRAM. GPU identity could not be verified through the driver. No model download occurred. See [conditions and test boundaries](automation/VERIFICATION.md) and [aggregate measurements](benchmarks/automation-linux.json).


## Schema 6 with the revised privacy checks

The [raw results for the core in 8a15b5e](benchmarks/linux-8a15b5e.jsonl) include CPU time, input size and p50, p95 and p99 for each repeated query. This December 31, 2026 run used an AMD Ryzen 5 5625U with 12 logical CPUs, 15,324 MiB of RAM, the performance governor, x86-64 Omarchy Linux 7.3.6-17-omarchy, Rust 1.101.0 and the locked release build. Each synthetic process had a 512 MiB address-space limit. The benchmark creates a fresh encrypted database at each size. It excludes migration of an existing vault, rendering and model inference. Other development processes shared the host. Power settings differed from the earlier run, so timing differences cannot be attributed to code alone.

| Messages | Import s | Unlock ms | First query ms | Peak RSS MiB | Vault MiB |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 0.009 | 92.441 | 1.062 | 13.92 | 0.37 |
| 10,000 | 0.064 | 88.237 | 0.680 | 16.89 | 2.17 |
| 100,000 | 0.689 | 86.288 | 0.910 | 23.95 | 21.09 |
| 1,000,000 | 8.463 | 88.584 | 2.584 | 23.77 | 210.93 |

Times below are milliseconds at the 95th percentile of 100 warm operations per column. The sector term occurs in one out of every thousand messages. The common term occurs in every message. The client is a permission-limited core caller with a smaller result window. A rare query or a broad prefix with many different matches can behave differently.

| Messages | Unique | Sector | Common | Client common | Recent context |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 0.279 | 0.228 | 1.321 | 2.021 | 0.334 |
| 10,000 | 0.334 | 0.427 | 2.545 | 2.247 | 0.369 |
| 100,000 | 0.412 | 1.330 | 4.444 | 2.243 | 0.806 |
| 1,000,000 | 0.410 | 24.251 | 24.829 | 3.281 | 4.276 |

Run the following commands from a checkout of the measured revision on Linux. The process limit does not establish performance on physical 4 GB hardware.

```sh
cargo build --release --locked -p mnemos-core --example measure
(ulimit -v 524288 && python3 scripts/benchmark.py)
```

## Schema 5 and broad terms

Revision [7216411](benchmarks/linux-7216411.jsonl) ran the release benchmark on the same Ryzen 5 5625U Linux host under a 512 MiB address-space limit. The machine reported the powersave governor. Each cell for search and context is the 95th percentile of 100 warm operations in milliseconds. The JSONL link contains CPU times, sizes and all percentiles. The earlier [schema 5 baseline at c293b5e](benchmarks/linux-c293b5e.jsonl) used the same commands. Other activity including a renderer test overlapped portions of the small runs. No clock frequency was fixed or filesystem cache cleared.

| Messages | Import s | Unlock ms | First search ms | Peak RSS MiB | DB MiB |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 0.032 | 157.487 | 1.201 | 13.75 | 0.37 |
| 10,000 | 0.283 | 158.938 | 1.193 | 17.24 | 2.17 |
| 100,000 | 2.848 | 158.033 | 1.604 | 23.70 | 21.09 |
| 1,000,000 | 31.896 | 158.479 | 4.677 | 23.76 | 210.93 |

| Messages | Unique | 0.1% sector | Common | Client common | Recent context |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 0.469 | 0.413 | 2.183 | 3.456 | 0.868 |
| 10,000 | 0.567 | 0.769 | 3.800 | 3.612 | 0.971 |
| 100,000 | 0.756 | 2.050 | 7.181 | 4.689 | 1.481 |
| 1,000,000 | 0.858 | 39.731 | 48.083 | 4.878 | 7.663 |
| 1,000,000 before | 0.818 | 40.905 | 122.570 | 55.752 | 7.910 |

For a single ASCII search term of at least three characters, Mnemos now checks for longer matching tokens in the applicable FTS5 dictionaries in the same read transaction. It can then avoid expanding a prefix that only matches the exact term. The common term `SQLite` occurs in all one million messages and has no longer matching tokens in this fixture. The owner and client candidate windows and scoring rules stayed the same. Peak RSS in the earlier million-message run was 35.48 MiB. The unique-term result was slightly slower in this run. A prefix such as `way` matching many different words still takes the full prefix path. These figures establish neither a worst-case bound nor a hardware requirement.

To reproduce, use the build command and `ulimit` example below at each indicated revision. Keep the same power settings and report concurrent work.

In a [separate run at edd34a6](benchmarks/linux-edd34a6.jsonl) the host reported a performance energy preference. The million-message fixture took 17.214 s to import and the process peaked at 23.77 MiB. The 95th percentile for the common term was 35.516 ms for the owner and 3.566 ms for the restricted client. The restricted client's 99th percentile rose to 15.192 ms. System activity and power settings varied between runs, so use the paired measurements above to evaluate the search change.

## 0.2 preview with restricted ranking

Revision `8561aaa` ran on the Linux system described below with a **512 MiB address-space limit per process**. This is a resource limit on a development machine with 15,324 MiB of RAM. It does not simulate a full desktop running under physical memory pressure. The database uses schema 4. First search means the first query after a measured unlock. The kernel page cache was not cleared. [Full measurements including CPU times and import sizes](benchmarks/linux-8561aaa.jsonl).

| Messages | Import s | Unlock ms | First search ms | Peak RSS MiB | DB MiB |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 0.016 | 91.887 | 0.566 | 13.57 | 0.35 |
| 10,000 | 0.143 | 84.000 | 0.686 | 17.15 | 2.15 |
| 100,000 | 1.462 | 84.940 | 0.768 | 23.65 | 21.07 |
| 1,000,000 | 16.612 | 83.459 | 2.447 | 35.36 | 210.92 |

All cells below use **p50 / p95 / p99 in milliseconds**, with 100 measurements per query family per size.

| Messages | Unique | 0.1% sector | Common | Client common | Recent context |
| ---: | --- | --- | --- | --- | --- |
| 1,000 | 0.146 / 0.179 / 0.185 | 0.143 / 0.160 / 0.170 | 0.877 / 0.921 / 0.976 | 1.690 / 1.750 / 1.793 | 0.374 / 0.420 / 0.545 |
| 10,000 | 0.193 / 0.227 / 0.241 | 0.246 / 0.289 / 0.316 | 2.130 / 2.253 / 2.292 | 1.912 / 1.988 / 2.037 | 0.402 / 0.428 / 0.495 |
| 100,000 | 0.224 / 0.250 / 0.276 | 0.880 / 0.961 / 1.012 | 7.541 / 12.845 / 13.042 | 4.032 / 4.730 / 5.718 | 0.681 / 0.740 / 0.816 |
| 1,000,000 | 0.322 / 0.359 / 0.381 | 20.030 / 20.346 / 20.493 | 65.184 / 66.422 / 67.775 | 28.763 / 29.761 / 31.003 | 3.515 / 3.793 / 3.961 |

The common term occurs in every message. Client common measures the restricted core call for a browser client, including its policy check and ephemeral per-request ranking. Browser startup, messaging and rendering are excluded. This client uses a smaller candidate window than the owner's paginated search. Ranking uses up to 256 permitted results and a 4,096-character scoring prefix per message. These are different workloads. Recent context checks pins and claim status across the selected project. It grew from 0.345 ms p95 in the earlier million-message run to 3.793 ms with the newer schema and filters.

Reproduce this measurement on Linux with the same toolchain from a checkout of the recorded revision.

```sh
cargo build --release --locked -p mnemos-core --example measure
(ulimit -v 524288 && python3 scripts/benchmark.py)
```

See also the [MCP SDK latency test](mcp/README.md#verification) and [local runtime fixture](providers/README.md#development-and-verification). Neither benchmark exercises live model inference.

## Earlier encrypted vault benchmark, Linux

One development run of revision `0cd11b0` with an AMD Ryzen 5 5625U (12 logical CPUs), 15,324 MiB RAM, Omarchy Linux 7.3.6-17-omarchy x86-64, Rust 1.101.0 release profile, SQLCipher 4.21.0 and SQLite 3.54.1. Temporary files used the system temporary directory. Storage caching, CPU power settings and other applications affect these results. No GPU or model was used by the benchmark. [Raw per-size results](benchmarks/linux-0cd11b0.jsonl) include CPU time and all percentiles.

| Messages | JSONL → vault MiB | Import seconds | Unlock ms | RSS after reopen / peak MiB |
| ---: | ---: | ---: | ---: | ---: |
| 1,000 | 0.15 → 0.30 | 0.018 | 90.0 | 12.5 / 12.8 |
| 10,000 | 1.48 → 2.10 | 0.157 | 96.4 | 16.2 / 16.4 |
| 100,000 | 14.79 → 21.02 | 1.538 | 85.2 | 22.7 / 23.0 |
| 1,000,000 | 147.89 → 210.87 | 17.054 | 84.5 | 22.8 / 34.9 |

Warm operation latency in milliseconds. Each cell reports **p50 / p95 / p99** of 100 samples with 10 search results requested. The path includes local request processing and JSON result creation. It excludes the unlock, CLI process startup, UI rendering and time spent using a model.

| Messages | Unique waypoint | Sector (0.1% match) | SQLite (100% match) | Recent context |
| ---: | --- | --- | --- | --- |
| 1,000 | 0.143 / 0.228 / 0.638 | 0.130 / 0.174 / 0.200 | 0.884 / 1.100 / 1.533 | 0.303 / 0.443 / 0.579 |
| 10,000 | 0.186 / 0.247 / 0.272 | 0.228 / 0.269 / 0.278 | 2.309 / 3.538 / 3.803 | 0.277 / 0.293 / 0.369 |
| 100,000 | 0.208 / 0.247 / 0.268 | 0.862 / 1.064 / 1.560 | 7.894 / 9.260 / 10.026 | 0.280 / 0.334 / 0.418 |
| 1,000,000 | 0.297 / 0.351 / 0.423 | 21.025 / 22.320 / 22.953 | 66.686 / 69.117 / 70.685 | 0.278 / 0.345 / 0.444 |

### Reproduce

```sh
cargo build --release --locked -p mnemos-core --example measure
python3 scripts/benchmark.py
```

Each child creates an isolated temporary vault and a deterministic bilingual JSONL file. Each thread has 100 short messages. One transaction imports all records. The child closes the connection, reopens it, checks message count, measures the same query families in the same order and removes the files on normal exit. Search uses prefixes and BM25 in 2,048-match recency windows. The context request selects a 500-token budget with default detail and no keyword. The benchmark fails if a query misses. Peak RSS is Linux VmHWM. CPU totals include data generation, imports, queries and cleanup. For a shorter run append `1000 10000` to the Python command. The Rust example accepts a single size without Python.

These workloads met the 100 ms warm-search target in this run. They do not measure all data distributions, sustained interactive use, cold storage, worst-case imports or a physical 4 GB system. The 1M run took 26.9 seconds overall including 25.6 user CPU seconds and 1.2 system CPU seconds.

## Backup and browser checks

The [synthetic legacy migration](importers/README.md) used a 507,600,069-byte ZIP with 305 originals, two protected samples and 58 topic summaries. In one Linux release CLI trial, import took 5.379 s, duplicate import 1.362 s, verification 4.662 s, encrypted backup 10.517 s and fresh recovery 7.152 s including unlock. The database and snapshot each occupied 519,032,832 bytes. Peak child RSS was 29,812 KiB. Checks covered a bad checksum, retained protected bytes and independent restoration. No private archive was used.

See [browser methodology and results](extension/README.md) for the paired Chromium profiles and the idle native host. Closing the popup ends the host process. Native host RSS and whole-browser PSS are different measurements.

## Desktop startup

The [isolated Linux desktop test](benchmarks/desktop.md) measured the vault form appearing in 637 ms at p50 and 1,000.4 ms at p95 over 20 warm launches. The median idle app tree used 247.7 MiB PSS and 0.2% of one logical CPU. This includes WebKit helpers while the window is open. Physical low-memory hardware and startup on other desktop systems remain unverified.

For correctness alongside speed, see [the bilingual retrieval cases](benchmarks/retrieval.md).

## Setup repair scope

The custom-vault and optional shared-profile repair has functional fixture coverage. No new performance claim is made for it; the measurements above apply to their recorded revisions. The repair does not add models or an inference workload.
