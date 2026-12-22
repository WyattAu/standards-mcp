//! estate_graph against a synthetic meta-graph fixture (ESTATE_GRAPH env).

use mcp_kit_core::ToolCatalog;
use standards_mcp::catalog::StandardsCatalog;

fn fixture() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("estate-graph-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("graph.json");
    std::fs::write(
        &f,
        r#"{"data":{"counts":{"crate":2,"python":1},
        "repos":{"a-crate":{"ci":true,"kind":"crate","estate_deps":["b"]},
                 "b-crate":{"ci":false,"kind":"crate"},
                 "c-py":{"ci":true,"kind":"python"}}}}"#,
    )
    .unwrap();
    f
}

fn call(args: serde_json::Value) -> serde_json::Value {
    let cat = StandardsCatalog::from_env();
    cat.call("estate_graph", &args).expect("tool ok")
}

#[test]
fn looks_up_one_repo() {
    std::env::set_var("ESTATE_GRAPH", fixture());
    let r = call(serde_json::json!({"repo": "a-crate"}));
    assert_eq!(r["entry"]["kind"], "crate");
    assert_eq!(r["entry"]["ci"], true);
    assert_eq!(r["entry"]["estate_deps"], serde_json::json!(["b"]));
}

#[test]
fn unknown_repo_is_reported_not_an_error() {
    std::env::set_var("ESTATE_GRAPH", fixture());
    let r = call(serde_json::json!({"repo": "nope"}));
    assert_eq!(r["error"], "not in the estate graph");
}

#[test]
fn filters_by_kind_and_ci() {
    std::env::set_var("ESTATE_GRAPH", fixture());
    let r = call(serde_json::json!({"kind": "crate"}));
    assert_eq!(r["count"], 2);
    assert_eq!(r["repos"], serde_json::json!(["a-crate", "b-crate"]));
    let r = call(serde_json::json!({"kind": "crate", "ci": true}));
    assert_eq!(r["repos"], serde_json::json!(["a-crate"]));
}

#[test]
fn no_args_returns_counts() {
    std::env::set_var("ESTATE_GRAPH", fixture());
    let r = call(serde_json::json!({}));
    assert_eq!(r["total_repos"], 3);
    assert_eq!(r["counts"]["crate"], 2);
}

#[test]
fn missing_graph_is_a_clear_error() {
    std::env::set_var("ESTATE_GRAPH", "/nonexistent/graph.json");
    let cat = StandardsCatalog::from_env();
    let err = cat
        .call("estate_graph", &serde_json::json!({}))
        .unwrap_err();
    assert!(err.contains("graph not found"), "{err}");
}
