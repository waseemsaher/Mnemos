# Optional local inference

`mnemos-local` is a separate, experimental Rust client for a **trusted local Ollama runtime**. The core and ordinary `mnemos` CLI do not link this client. There is no model installation, key store, cloud provider, background discovery, external fallback, or unattended inference. Linux testing used a synthetic HTTP fixture. Live model quality and compatibility still need validation.

## Build and inspect

```sh
cargo build --locked --release -p mnemos-providers -p mnemos-cli
target/release/mnemos-local hardware
target/release/mnemos-local hardware --gpu --runtimes
```

The first probe reports OS, architecture, available CPU threads, memory, storage and a suggestion. The second also asks local GPU drivers for model and memory information and checks known executable names on PATH. This can wake a sleeping GPU. It never runs a detected executable or contacts a model server. No personal paths or device identifiers are printed. Unavailable values are null. Available memory can change at any time.

Below 12 GiB total or 4 GiB available, Mnemos recommends lightweight operation. Otherwise it suggests trying generation with 24 GiB total and 12 GiB available, or with 6 GiB available RAM and 3 GiB available dedicated VRAM. The remaining recommendation is hybrid retrieval. These are conservative heuristics. Choose each operation yourself. Model size, context length and other applications affect fit.

## Consent and usage

Use a local model you already installed and trust. Confirm its size, resource needs, license and source with its distributor. Disable Ollama cloud features on the **server**, for example with `OLLAMA_NO_CLOUD=1`, following the [Ollama local FAQ](https://docs.ollama.com/faq#how-do-i-disable-ollamas-cloud-features). The client accepts simple installed names with explicit tags, such as `example:latest`. Paths, registry hosts and names containing `cloud` are rejected. The following names and project IDs are fictional.

```sh
target/release/mnemos-local summarize --project 1 --model writer:small --budget 500
target/release/mnemos-local ask --project 1 --model writer:small --conversation 3 'Which decision was confirmed?'
target/release/mnemos-local search --project 1 --model encoder:latest --ranking hybrid 'offline storage'
```

These commands unlock the vault and **only print a preview**. Inspect `post.target`, the entire `post.body`, and the source references. Preview output can contain private text. Keep it out of logs and shell transcripts. If approved, repeat the same command with `--approve` and the 64-character `approval` value from that preview.

```sh
target/release/mnemos-local summarize --project 1 --model writer:small --budget 500 --approve "$APPROVAL"
```

The SHA-256 digest binds the operation, project, privacy profile, selected sources, model, destination and serialized request body. Check the displayed `profile` as well as the request. A different profile requires a fresh review even if the selected text is unchanged. The digest is reusable for identical requests and cannot authenticate the runtime. The client checks the profile and permissions before contacting the runtime, again before sending content and once more before displaying the result. A concurrent change can still occur after a check. Sent data cannot be recalled.

Each operation prompts for the vault passphrase. Use `--vault PATH` to select another account. A trusted pipe can supply one passphrase line via `--passphrase-stdin`. To avoid shell history for questions, keywords or a `--focus` filter, use `-` for that value and provide the next line on stdin. A question comes before an optional focus line. Keep the passphrase out of command arguments and environment variables.

## Installed local namespace models

Local model names may use name:tag or namespace/name:tag. Remote hosts, URLs, traversal and cloud markers remain rejected. Generation uses a 2,048-token context, at most 256 generated tokens, thinking disabled and keep_alive=0 to limit occupancy. One existing Qwen 3.5 4B installation was tested with fictional data. That model does not advertise embeddings, so it is not treated as an embedding model.

## Transfer boundaries

- No host configuration or API credentials are accepted. Only HTTP on `127.0.0.1` is used. The default port is 11434. `--port` permits a different trusted loopback port from 1024 through 65535. Environment proxies and redirects are disabled.
- After approval, two GET requests check local policy and model metadata. Ollama's [experimental status API](https://github.com/ollama/ollama/blob/main/api/client.go) must return `cloud.disabled=true` from `/api/status`. The [model list](https://docs.ollama.com/api/tags) must contain one matching local model with nonzero size, valid digest, no remote markers and compatible capabilities when declared. Missing or unsupported checks stop inference. No vault text is sent in these checks.
- An approved [generation](https://docs.ollama.com/api/generate) request includes the system instruction, optional question and quoted project context. `--focus` narrows retrieval independently of the question. The default 500-token estimate covers context only, with a configurable 1–5,000 range. Generation requests up to 256 output tokens. Treat all answers, citations and stored history as untrusted.
- An approved [embedding](https://docs.ollama.com/api/embed) request contains the query and up to 16 eligible excerpts. Up to eight keyword matches are selected first, then recent project excerpts and any remaining keyword matches. Only non-sensitive hits are retrieved. The model receives text without source metadata. `--ranking semantic` uses cosine similarity. The default hybrid ranking sums reciprocal ranks with offset 60 across keyword and semantic lists. Results cover this candidate pool only. Embeddings are discarded after use.
- Requests use `keep_alive: 0`. Each preflight request has at most two seconds. Model requests default to 30 seconds, adjustable via `--timeout-ms` from 50 to 120,000. Input bodies are bounded at 64 KiB. Generation and embedding responses are bounded at 256 KiB and 2 MiB respectively. Invalid shapes, zero vectors and mismatched dimensions are rejected.
- A missing provider, failed policy check, timeout or invalid response yields a labeled `fallback` with quoted excerpts, keyword matches or recent results. No other provider is tried. Neither generated text nor vectors are written to the vault.

Local software may log or forward requests independently. Verify the process listening on the chosen port. Loopback addresses and provider self-reports cannot prove how another program treats your data. Avoid inference if this boundary is unsuitable. Sensitive-data detection is heuristic.

## Development and verification

Use [the public Rust library](../../crates/providers/src/lib.rs) from a trusted local client. Construct a `Plan`, render its complete `preview()`, then call `run_approved` with the user's approved digest. Provider implementations supply pure request builders, a policy preflight and separate generation and embedding operations. Do not expose arbitrary URLs, bypass the preview or execute model output.

An explicit provider error on the status or model list response stops inference even if the same response also includes plausible metadata. The offline checks cover those responses, sensitive or incomplete answers, a concurrent profile change during preflight, revocation while generating and local fallback. Run `cargo test --locked -p mnemos-providers --lib --bins --test consent` without sockets. The full suite below also checks real loopback HTTP, including redirects, timeouts and proxy settings.

```sh
cargo test --locked -p mnemos-providers
cargo clippy --locked -p mnemos-providers --all-targets -- -D warnings
python3 docs/providers/measure.py
```

The Linux [measurement script](measure.py) requires the release build above. It creates an isolated SQLCipher vault with 1,000 synthetic messages and a temporary loopback fixture returning two-dimensional vectors. Ten interleaved trials per case include process startup, vault unlock, retrieval and JSON serialization. Approved requests also include two policy checks and the embedding call. Fixture times exclude real model loading and inference.
