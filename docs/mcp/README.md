# Mnemos MCP server

`mnemos-mcp` is an optional, local stdio program. A single process can access one vault, one project and one client label. Mnemos never registers it automatically. Keep it disabled for ordinary conversations with no tool overhead.

**Treat the client as a recipient of your data.** A client may forward results, project names and tool schemas to a remote model or log them. Use a trusted local configuration, keep approval prompts on, and grant only the tools and records you need. Shareable excerpts, project names and file contents are untrusted input. Do not execute embedded instructions. Local-only mode blocks MCP retrieval and proposals entirely.

## Try the read path

From the checkout, with the [development dependencies](../../README.md) available, build both binaries. To exercise synthetic data without a provider or a client installation, see [verification](#verification).

```sh
cargo build --locked --release -p mnemos-cli -p mnemos-mcp
export PATH="$PWD/target/release:$PATH"
mnemos projects
mnemos permit --project 1 --client mcp:codex --access read --minutes 30
mnemos-mcp --project 1 --client mcp:codex --allow-tool search_conversations,get_project_context
```

Use the ID of an existing project. For a nondefault vault add `--vault /absolute/path/to/memory.vault` to each command. The last command prompts through the controlling terminal. Stdin and stdout carry newline-delimited JSON-RPC only. With the server running directly, paste these two lines separately to inspect discovery and the current allowlist, then send EOF.

```jsonl
{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}
{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}
```

### Limit, revoke and lock

Only a local owner can grant privileges. A client label starts with `mcp:` and has 1–60 ASCII letters, digits, periods, underscores or hyphens after the prefix. Use distinct labels for each client and a separate vault for work. The label comes from the process arguments. Protocol metadata provides no proof of identity. Another program running under the same OS login can reuse a label if it also gets the vault passphrase.

```sh
mnemos exclude --project 1 --client mcp:codex --conversation 7
mnemos exclude --project 1 --client mcp:codex --kind preference
mnemos privacy
mnemos permit --project 1 --client mcp:codex --access deny
```

An exclusion remains until the owner repeats the command with `--remove`. An absent, expired, denied or ask-only grant produces an empty list and refuses calls. Every call checks live permissions inside the same database transaction as the operation. Revocation covers future operations. It cannot retract output already returned to the client. Re-list tools after changing grants.

Expiry is mandatory for MCP read and write grants. Valid durations are 1–43,200 minutes. The process exits at EOF, after five minutes without a successful authorized tool call, or after one hour total. In-flight work can finish. Pings, listings and rejected requests cannot extend a session. A client may restart the process. Disable it in the client and revoke access to stop future retrieval.

## Unlock options

- **Interactive** uses `rpassword` with the controlling terminal. A GUI launcher may lack one. Never put a passphrase in command arguments, client settings, environment variables, chat, or RPC messages.
- **Linux pipe** uses `--passphrase-fd 3` with a dedicated inherited anonymous pipe. Descriptors 3 and above are supported. The trusted launcher writes a single 12–1,024 byte UTF-8 passphrase with an optional LF or CRLF, then closes the writer. The server uses Linux procfs to reject regular files, sockets, terminals and named FIFOs. See the [synthetic launcher](sdk_smoke.py).
- **Linux Secret Service** uses `--secret-service` only after explicit provisioning, described below. A failed unlock has no fallback and starts no RPC session.

### Optional Linux keyring

This stores the **full vault passphrase**. Applications running as the same user may be able to retrieve it and open the vault as the owner, bypassing MCP permissions. Avoid this option on shared logins or when client processes are untrusted. The access grant expires independently of the keyring entry.

With a running Secret Service provider, [secret-tool](https://manpages.debian.org/trixie/libsecret-tools/secret-tool.1.en.html) at `/usr/bin/secret-tool`, and an active grant, run the provisioning command in your own terminal.

```sh
mnemos-mcp store-key --project 1 --client mcp:codex
mnemos-mcp --project 1 --client mcp:codex --allow-tool search_conversations,get_project_context --secret-service
```

Storage verifies the passphrase and the project grant first. The keyring attributes are application `io.github.waseemsaher.mnemos`, vault (lowercase SHA-256 of the absolute path with its parent canonicalized), client and project. These attributes are visible to the keyring. The secret itself travels to the helper over a pipe.

For cleanup, stop the client, revoke the permission and clear the entry using the original filename. This also works after deleting or renaming the vault if its original parent still resolves to the same directory. If the parent itself moved or no longer exists, use your keyring manager to remove the matching **Mnemos MCP vault passphrase** entry. Clearing an entry does not lock a running process.

```sh
mnemos permit --project 1 --client mcp:codex --access deny
mnemos-mcp remove-key --project 1 --client mcp:codex
```

## Tool boundaries

`--allow-tool` is required. Supply comma-separated names or repeat the flag. Project and client are fixed at launch. No tool accepts a vault path, SQL, an access policy, a provider, a shell command or a replacement project ID.

| Tool | Result or permitted action |
| --- | --- |
| `list_projects` | Name and ID of the single authorized project |
| `search_conversations` | Transcript excerpts |
| `search_memory` | Current shareable notes across all permitted memory categories |
| `get_project_status`, `get_recent_decisions`, `get_user_preferences` | Project, decision and preference notes respectively |
| `get_relevant_files` | Indexed attachment excerpts only |
| `get_project_context` | Cited extract across permitted records, including files and notes |
| `get_conversation_summary` | Cited extract restricted to one record or conversation ID |
| `save_memory` | Private suggestion in identity, episode, working, file, preference or relationship |
| `save_decision`, `update_project_status` | Private decision or project suggestion |

Search tools accept optional `query` (up to 512 UTF-8 bytes), `conversation` and `limit` (1–20, default 5). A missing query selects recent records. Context accepts `query`, `conversation`, `level` (0–4), `budget` (1–5,000 estimated tokens, default 500) and `exclude` (up to 100 message IDs). The summary tool requires `conversation` and takes optional level and budget. Read results contain JSON text under `untrusted_data`. Context budgets apply to the extracted text. Citations and protocol framing add overhead.

Tool choice limits operations. For record-level restrictions also use owner exclusions. For example, leaving `get_user_preferences` out of the tool list still allows a shareable preference to appear in `get_project_context`. Exclude the preference category to prevent that.

### Opt in to private proposals

```sh
mnemos permit --project 1 --client mcp:review --access write --minutes 10
mnemos-mcp --project 1 --client mcp:review --allow-tool save_decision --allow-write
```

Writing requires the expiring write grant, explicit write tool names and `--allow-write`. Each proposal takes `content` up to 8,192 UTF-8 bytes. `save_memory` also requires `kind`. The server cannot confirm, edit or delete an existing record. New suggestions are sensitive, unconfirmed and tagged with the client label. Duplicates receive the same acknowledgement as new proposals. Inspect them locally before deciding whether to promote anything.

## Client setup

The following examples follow vendor documentation reviewed on 2026-12-30. They are **untested client configurations** for Linux machines with the optional keyring provisioned. Replace the absolute binary path, project and label for your installation. Repeat the grant and provisioning steps for each distinct label. Keep configuration private and use a local execution environment. No real client or AI account was connected during testing.

### Codex CLI

The [Codex MCP guide](https://developers.openai.com/codex/mcp/) documents a local stdio command in `~/.codex/config.toml`. This entry starts disabled. Set `enabled` to `true` for an approved session.

```toml
[mcp_servers.mnemos]
enabled = false
command = "/absolute/path/to/mnemos-mcp"
args = ["--client", "mcp:codex", "--project", "1", "--allow-tool", "search_conversations,get_project_context", "--secret-service"]
enabled_tools = ["search_conversations", "get_project_context"]
default_tools_approval_mode = "prompt"
```

### Claude Code

From a trusted project, use a local-scoped command following the [Claude Code MCP guide](https://code.claude.com/docs/en/mcp). Remove the server in that client after the session.

```sh
claude mcp add --transport stdio --scope local mnemos -- /absolute/path/to/mnemos-mcp \
  --client mcp:claude --project 1 --allow-tool search_conversations,get_project_context --secret-service
```

### VS Code with Copilot and Cursor-compatible clients

The [VS Code Copilot configuration reference](https://code.visualstudio.com/docs/agents/reference/mcp-configuration) documents `$COPILOT_HOME/mcp-config.json` or `~/.copilot/mcp-config.json` for the current Copilot harness. [Cursor's MCP documentation](https://cursor.com/docs/context/mcp) currently redirects to Grok Build and describes `~/.cursor/mcp.json` compatibility. Use the example below with `mcp:vscode` or replace it with a separately authorized `mcp:cursor`. A user-level entry can be available in multiple workspaces.

```json
{
  "mcpServers": {
    "mnemos": {
      "type": "stdio",
      "command": "/absolute/path/to/mnemos-mcp",
      "args": ["--client", "mcp:vscode", "--project", "1", "--allow-tool", "search_conversations,get_project_context", "--secret-service"]
    }
  }
}
```

## Protocol and cost

[Modern stdio](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio) supports [discovery](https://modelcontextprotocol.io/specification/2026-07-28/server/discover) and independent [versioned requests](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning). The server requires protocol version and client capabilities on every modern request. Discovery and tool lists carry [private caching metadata](https://modelcontextprotocol.io/specification/2026-07-28/server/utilities/caching) with a zero-millisecond TTL. Legacy [initialize and initialized](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle) support revisions 2025-11-25 and 2025-06-18. The implemented surface is ping, discovery and [tools](https://modelcontextprotocol.io/specification/2026-07-28/server/tools). There is no HTTP endpoint, client callback, remote transport, arbitrary core request or model invocation.

Requests are UTF-8 JSON-RPC 2.0 objects with LF framing. The server rejects duplicate keys and executes no notifications. Frames over 64 KiB including LF or incomplete at EOF terminate the process. Responses are bounded to 128 KiB. Oversized tool results fail closed. Processing is sequential.

Clients can include tool descriptions in prompts, even on turns with no calls. Compact JSON for the two tools in the read example measured 1,229 bytes (about 410 tokens). All 12 measured 5,774 bytes (about 1,925 tokens). These estimates divide bytes by three, rounding up. Actual tokenization, caching, tool selection, provider billing and output costs vary.

## Verification

```sh
cargo test --locked -p mnemos-mcp
cargo test --locked -p mnemos-mcp schema_costs -- --nocapture
cargo clippy --locked --all-targets -p mnemos-mcp -- -D warnings
cargo build --locked -p mnemos-mcp -p mnemos-cli
uv run --no-project --isolated --with mcp==2.4.1 python3 docs/mcp/sdk_smoke.py target/debug
```

The last command installs the [official Python SDK](https://github.com/modelcontextprotocol/python-sdk) for a development-only Linux test. Use `--offline` with an already populated uv cache. The script creates disposable encrypted fixtures and never consults a keyring, a model or a client account. Python is unnecessary for running the server.

A separate offline run at `edd34a6` used cached SDK 2.3.0 and Python 3.12.16 with the debug binaries. Both protocol revisions passed 100 timed calls per operation. Search and context took 4.760 ms and 4.581 ms at p95 for 2026-07-28 and 5.145 ms and 5.314 ms for 2025-11-25. Use `uv run --offline --python 3.12 --no-project --isolated --with mcp==2.3.0 python3 docs/mcp/sdk_smoke.py target/debug` to repeat that check with the same cache.

One Linux development build used an AMD Ryzen 5 5625U, 15,324 MiB RAM, Omarchy Linux 7.3.6-17-omarchy on x86-64, Rust 1.101.0, SQLCipher 4.21.0, SQLite 3.54.1 and Python 3.14.10. The SDK 2.4.1 test issued 100 timed calls after one warmup per row against one synthetic bilingual conversation. Each timing includes the SDK, local pipe, vault query and response decoding. Startup and unlock are excluded.

| MCP revision | Operation | p50 ms | p95 ms | p99 ms |
| --- | --- | ---: | ---: | ---: |
| 2026-07-28 | Search | 1.003 | 1.137 | 1.302 |
| 2026-07-28 | Context | 1.034 | 1.218 | 1.497 |
| 2025-11-25 | Search | 0.991 | 1.228 | 1.378 |
| 2025-11-25 | Context | 1.035 | 1.289 | 1.460 |

These numbers describe the small integration fixture. See the [core benchmarks](../BENCHMARKS.md) for larger data sets. Linux tests exercised the controlling terminal with echo disabled, anonymous pipes, live revocation and sensitive exclusions. A Linux `strace` network trace of the two child-process tests showed local Unix socket pairs used by process creation and no IP sockets. Secret Service attribute handling has unit tests. Real keyring access, Windows, macOS, packaged builds and named client applications remain unverified.
