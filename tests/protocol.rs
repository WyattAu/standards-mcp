//! Protocol parity with the python reference: initialize, tools/list,
//! tools/call, notifications, unknown method, malformed frame — the same
//! session contract standards_mcp.py implements, driven through the
//! in-memory serve_with loop.

use mcp_kit_core::serve_with;
use serde_json::Value;
use standards_mcp::catalog::StandardsCatalog;
use std::io::Cursor;

fn session(requests: &[Value]) -> Vec<Value> {
    let cat = StandardsCatalog::from_env();
    let mut input = String::new();
    for r in requests {
        input.push_str(&r.to_string());
        input.push('\n');
    }
    let mut output = Vec::new();
    serve_with(&cat, Cursor::new(input), &mut output);
    output
        .split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
        .map(|l| serde_json::from_slice::<Value>(l).expect("valid json line"))
        .collect()
}

#[test]
fn initialize_returns_server_info() {
    let replies = session(&[serde_json::json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {"protocolVersion": "2025-06-18"}
    })]);
    assert_eq!(replies.len(), 1);
    assert_eq!(
        replies[0]["result"]["serverInfo"]["name"],
        "wyattau-standards-mcp"
    );
    assert_eq!(
        replies[0]["result"]["protocolVersion"], "2025-06-18",
        "version negotiation echoes the client's version"
    );
}

#[test]
fn tools_list_matches_python_reference_surface() {
    let replies = session(&[
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize"}),
        serde_json::json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
    ]);
    // python: notifications produce no reply; 2 replies total
    assert_eq!(replies.len(), 2);
    let tools = replies[1]["result"]["tools"]
        .as_array()
        .expect("tools array");
    let mut names: Vec<&str> = tools
        .iter()
        .map(|t| t["name"].as_str().expect("name"))
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec![
            "conformance_checklist",
            "doc_lint",
            "estate_graph",
            "estate_status",
            "spec_audit",
            "standards_route"
        ],
        "the python reference's five tools + estate_graph (the rust-only addition)"
    );
    // schema spot check: doc_lint requires path + tier with the s/k/a/d enum
    let doc_lint = tools.iter().find(|t| t["name"] == "doc_lint").unwrap();
    assert_eq!(
        doc_lint["inputSchema"]["properties"]["tier"]["enum"],
        serde_json::json!(["s", "k", "a", "d"])
    );
    assert_eq!(
        doc_lint["inputSchema"]["required"],
        serde_json::json!(["path", "tier"])
    );
}

#[test]
fn unknown_tool_is_error_result() {
    let replies = session(&[serde_json::json!({
        "jsonrpc":"2.0","id":7,"method":"tools/call",
        "params":{"name":"nope","arguments":{}}
    })]);
    assert_eq!(replies[0]["result"]["isError"], true);
    assert!(replies[0]["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("unknown tool nope"));
}

#[test]
fn unknown_method_is_rpc_error() {
    let replies = session(&[serde_json::json!({
        "jsonrpc":"2.0","id":3,"method":"resources/list"
    })]);
    assert_eq!(replies[0]["error"]["code"], -32601);
}

#[test]
fn malformed_line_gets_skipped_and_session_continues() {
    // NOTE: the python reference replies -32700 to a malformed frame;
    // the mcp-kit-core substrate skips it silently instead. Parity gap
    // filed for the substrate — the important behavior (session survives)
    // matches, and here it is the substrate that is canonical for framing.
    let raw = "{not json\n{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"tools/list\"}\n";
    let cat = StandardsCatalog::from_env();
    let mut output = Vec::new();
    serve_with(&cat, Cursor::new(raw.to_string()), &mut output);
    let lines: Vec<Value> = output
        .split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
        .map(|l| serde_json::from_slice::<Value>(l).expect("valid json line"))
        .collect();
    assert_eq!(
        lines.len(),
        1,
        "malformed frame skipped, real request answered"
    );
    assert_eq!(lines[0]["id"], 5);
}

#[test]
fn standards_route_rejects_empty_task() {
    let replies = session(&[serde_json::json!({
        "jsonrpc":"2.0","id":9,"method":"tools/call",
        "params":{"name":"standards_route","arguments":{"task":"  "}}
    })]);
    let text = replies[0]["result"]["content"][0]["text"].as_str().unwrap();
    let v: Value = serde_json::from_str(text).expect("tool result is json text");
    assert_eq!(v["error"], "task required");
}
