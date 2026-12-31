# Bilingual retrieval quality

[Issue #4](https://github.com/waseemsaher/Mnemos/issues/4) tracks reproducible retrieval checks. The [test suite](../../crates/core/tests/retrieval_quality.rs) uses the public Vault APIs, SQLite FTS5 and fixed fictional histories. It runs in memory without a model, network request or real account.

## Reproduce

From the repository root, run the following command with the [development prerequisites](../DEVELOPMENT.md).

```sh
cargo test -p mnemos-core --test retrieval_quality --locked -- --nocapture
```

On a machine with dependencies already cached, Cargo also accepts `--offline` before the test separator. The program prints per-family counts and any first-place misses, including the expected result's rank if it appears in the top five.

## Results

The 0.2.0-alpha.1 development tree passed all seven tests on 2026-12-31 on x86-64 Omarchy Linux with Rust 1.101.0. Both columns for each audience use the same 28 queries.

| Query family | Example | Owner top 1 | Owner top 5 | Client top 1 | Client top 5 |
| --- | --- | ---: | ---: | ---: | ---: |
| Project name or alias | مَـدَار | 6/6 | 6/6 | 6/6 | 6/6 |
| Questions | ليه اختارنا SQLite في المشروع؟ | 7/7 | 7/7 | 7/7 | 7/7 |
| Technical identifiers | `route::write_gpx` | 5/5 | 5/5 | 5/5 | 5/5 |
| Exact facts | ٩٠ ثانية | 5/5 | 5/5 | 5/5 | 5/5 |
| Mixed language and spelling | WGS84 الاحداثيات | 5/5 | 5/5 | 5/5 | 5/5 |
| **Total** | | **28/28** | **28/28** | **28/28** | **28/28** |

### What counts as a hit

The fixture has two projects, Madar (training) and Rihla (walking routes). Eight imported transcripts hold 23 messages. Four typed notes bring the total to 27 indexed messages. The histories share terms such as SQLite and timer. Similar identifiers and older workflows provide competing matches.

Each row in `CASES` specifies the exact expected message before search. A query earns one top-1 hit if that message ranks first and one top-5 hit if it appears anywhere in up to five returned messages. Every returned item must resolve to its original project, conversation, message, title, source, role, timestamp and complete short excerpt. The suite repeats each request immediately and checks the full ordered result for equality.

Owner searches use `Vault::execute` with `shareable_only`. The six alias queries omit the owner project ID to test project selection. A whole-query alias targets that project's pinned state. Other queries select the project explicitly. Client searches use `Vault::execute_as` with separate expiring read grants for `mcp:coach` and `mcp:guide`. Each client must supply its own project ID. These calls exercise the permission boundary directly. See [MCP verification](../mcp/README.md#verification) for transport tests.

## Additional checks

- A match after 300 repetitions of vocalized Arabic must remain in the original-language excerpt and prepared context. The suite caught a character offset error when normalization removed diacritics.
- A complete identifier must outrank a partial match in a pinned summary. The initial client ranking placed `route::write_gpx` second behind the word “routes”. The corrected ranking returns the requested message first.
- For equally relevant notes, the older pin must win over a newer unpinned item. This covers recent and alias retrieval, client keywords, and both owner indexes after a sensitivity change. Excluding a pin must expose only eligible alternatives.
- Five detail levels, eight budgets and two audiences produce 80 valid context requests, including a one-token limit and the five presets. The suite verifies the UTF-8 byte estimate rounded up at three bytes per token, level limits, quotation boundaries, message IDs and source text. It also rejects invalid limits. No provider tokenizer or billing model is involved.
- Two equivalent excerpts with differences in Arabic spelling, diacritics and English case must collapse to one citation. Excluding that source lets the remaining eligible copy supply the excerpt.
- Owner management retains expired, outdated, inferred, suggested and sensitive material. Shareable search and context must exclude it. A separate test blocks a source and its derived note for one client while preserving owner access. Forgetting the only eligible record must remove the result and its citations.

## Limits

The expected answers and histories are a small, hand-written regression set. They were used to debug ranking and excerpt selection. The counts cannot predict accuracy for other users, dialects, paraphrases, languages, large archives or optional semantic models. Only one target message is judged per query. Other returned messages may also be useful. Keep this fixed baseline and add new query families separately when assessing broader quality. See the [performance benchmarks](../BENCHMARKS.md) for scale and latency.
