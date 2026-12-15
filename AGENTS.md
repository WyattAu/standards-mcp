# standards-mcp — AGENTS.md

Single-instance MCP server exposing the WyattAu estate gates to every
opencode session on this machine. Rust port of
`standards-dist/mcp/standards_mcp.py` (canonical python reference stays
in standards-dist for protocol parity).

## Scope and lanes (io-lanes)

- Native-only: needs threads + subprocess (wraps canonical scripts —
  SPEC-CORE SC-9: the scripts are canonical, this server only wraps them).
- No wasm leg. No HTTP stack: transport is a unix socket + pipe
  forwarder, so every opencode session keeps a stdio-shaped MCP while
  exactly ONE process owns the tools (the daemon).
- `mcp-kit-core` owns ALL JSON-RPC framing (serve_with per connection);
  this crate implements only `ToolCatalog` + the forwarder.

## Modes

- `standards-mcp daemon [--socket P]` — unix-socket accept loop, thread
  per connection, one shared catalog. Systemd user service in prod.
- `standards-mcp client [--socket P]` — stdin/stdout pipe forwarder;
  what opencode sessions spawn (microseconds, ~100 KB).
- `standards-mcp serve` — plain stdio MCP (debugging; parity with python).

## Data dependency

`STANDARDS_DIST` env (default `~/.local/share/standards-dist`) — the
canonical scripts (SC-9) live there: doc-lint.sh, spec-audit.py,
route.py. The server never reimplements a gate; it shells out.

## DONE for changes here

cargo test green, parity check vs the python reference
(tests/protocol.rs + scripts/parity.sh), lint clean, pushed.
