# Performance measurements

## Encrypted vault, Linux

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

See [browser methodology and results](extension/README.md) for the six paired Chromium profiles and the idle native host. Closing the popup ends the host process. Native host RSS and whole-browser PSS are different measurements. Desktop startup and low-memory hardware still need separate validation.
