# standards-mcp

Single-instance MCP server for the WyattAu estate gates: doc-lint,
spec-audit, conformance checklists, estate registry status, canon
routing, estate meta-graph queries (the rust-only addition; the python
reference exposes the first five). Rust port of the canonical python reference
(`standards-dist/mcp/standards_mcp.py` — kept for protocol parity).

## Why

One opencode session = one python MCP process. Eight sessions = eight
interpreters holding the same read-only tool surface. This crate makes
the gate surface a single daemon on a unix socket; sessions spawn a
microsecond pipe forwarder instead of an interpreter.

## Modes

| mode | what | who spawns it |
|---|---|---|
| `daemon` | unix-socket server, thread per connection, one shared catalog | systemd user service `standards-mcp` |
| `client` | stdin/stdout MCP forwarder to the daemon socket | every opencode session (`mcp.servers.standards`) |
| `serve` | plain stdio MCP | debugging + parity vs the python reference |

## Run

```sh
cargo build --release
target/release/standards-mcp daemon            # binds $XDG_RUNTIME_DIR/standards-mcp.sock
target/release/standards-mcp client < requests.ndjson
systemctl --user enable --now standards-mcp    # after installing the unit
```

`STANDARDS_DIST` overrides the canonical-scripts root (default
`~/.local/share/standards-dist`).

## Estate substrate

`mcp-kit-core` (path dep, sibling checkout convention) owns all
JSON-RPC framing and the `ToolCatalog` trait — this crate implements
the catalog and picks transports. No HTTP stack, no wasm leg
(io-lanes: native-only — threads + subprocess wraps of the canonical
gate scripts, SPEC-CORE SC-9: scripts are canonical, servers wrap).

## Tests

`cargo test` — protocol parity with the python reference
(tests/protocol.rs) and conformance_checklist behavior against
synthetic fixture repos (tests/tools.rs).
