# PATTERN_ADOPTION: standards-mcp

Rust port of the estate-gates MCP server, built on the mcp-kit-core
kit-server substrate (single daemon, multi-session clients).
Declared 2026-12-15 against pattern-standards references/catalog.md.

| Pattern | Status | Evidence |
|---|---|---|
| T13 | adopted | src/catalog.rs (ToolCatalog impl on StandardsCatalog — pure core surface), src/main.rs (transports only) |
| P72 | adopted | mcp-kit-core serve_with (one isError envelope, one unknown-method code — inherited from the substrate) |
| T1 | partial | tool args stay untyped serde_json::Value past the catalog boundary (5 read-only tools; schema drift caught by tests/protocol.rs against the python reference) |
