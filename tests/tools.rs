//! conformance_checklist against a synthetic fixture repo: every check
//! (truth table, llms.txt, status stamps, oracle lines, docs workflow)
//! exercised both ways (missing → fail, present → pass).

use serde_json::Value;
use mcp_kit_core::ToolCatalog;

use standards_mcp::catalog::StandardsCatalog;
use std::fs;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "standards-mcp-test-{}-{name}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("fixture dir");
    dir
}

fn checklist(root: &PathBuf, tier: &str) -> Value {
    let cat = StandardsCatalog::from_env();
    // direct ToolCatalog::call: the return is the tool's JSON value itself
    // (the content/envelope wrapping happens in the mcp-kit-core serve loop)
    cat.call(
        "conformance_checklist",
        &serde_json::json!({"path": root.to_string_lossy(), "tier": tier}),
    )
    .expect("tool ok")
}

#[test]
fn empty_repo_fails_everything() {
    let root = fixture("empty");
    let r = checklist(&root, "s");
    assert_eq!(r["conformant"], false);
    assert_eq!(
        r["missing_count"].as_u64().unwrap(), 3,
        "truth table + llms.txt + workflow missing; stamps check passes vacuously (reference behavior)"
    );
    fs::remove_dir_all(root).ok();
}

#[test]
fn fully_conformant_repo_passes() {
    let root = fixture("conformant");
    fs::write(
        root.join("AGENTS.md"),
        "# x\n\n## Where the truth lives\n\n| thing | file |\n|---|---|\n",
    )
    .unwrap();
    fs::write(root.join("llms.txt"), "# llms\n").unwrap();
    fs::write(root.join("SPEC.md"), "**Oracle:** tests/oracle.txt\n").unwrap();
    fs::create_dir_all(root.join(".github/workflows")).unwrap();
    fs::write(root.join(".github/workflows/docs.yml"), "uses: yml\n").unwrap();
    fs::write(root.join("good.md"), "Status: FROZEN 2026-12-15\n").unwrap();
    fs::write(root.join("moved.md"), "Status: SUPERSEDED by other.md\n").unwrap();

    let r = checklist(&root, "s");
    assert_eq!(
        r["conformant"], true,
        "conformance issues: {}",
        serde_json::to_string(&r["checks"]).unwrap()
    );
    fs::remove_dir_all(root).ok();
}

#[test]
fn bad_stamps_are_flagged() {
    let root = fixture("badstamps");
    fs::write(root.join("a.md"), "Status: FROZEN\n").unwrap(); // no ISO date
    fs::write(root.join("b.md"), "Status: SUPERSEDED\n").unwrap(); // no successor
    let r = checklist(&root, "k");
    let stamps = r["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["artifact"].as_str().unwrap().contains("status stamps"))
        .expect("stamps check");
    assert_eq!(stamps["ok"], false);
    // reference behavior: stamp_file holds only the LAST offending file
    assert!(stamps["how"].as_str().unwrap().contains("b.md"));
    fs::remove_dir_all(root).ok();
}

#[test]
fn spec_without_oracle_only_checked_at_tier_s() {
    let root = fixture("oracle");
    fs::write(root.join("SPEC.md"), "no oracle here\n").unwrap();
    fs::write(root.join("AGENTS.md"), "## Where the truth lives\n").unwrap();
    fs::write(root.join("llms.txt"), "x\n").unwrap();
    fs::write(root.join(".gityml"), "").unwrap();

    let k = checklist(&root, "k");
    let k_issues: Vec<&Value> = k["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| !c["ok"].as_bool().unwrap_or(true) && c["required"].as_bool() == Some(true))
        .collect();
    assert!(
        !k_issues.iter().any(|c| c["artifact"]
            .as_str()
            .unwrap()
            .contains("oracle")),
        "oracle check is tier-s only"
    );

    let s = checklist(&root, "s");
    assert!(
        s["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["artifact"].as_str().unwrap().contains("oracle")),
        "tier s must flag the missing oracle"
    );
    fs::remove_dir_all(root).ok();
}

#[test]
fn skipped_dirs_are_ignored() {
    let root = fixture("skips");
    fs::write(root.join("AGENTS.md"), "## Where the truth lives\n").unwrap();
    fs::write(root.join("llms.txt"), "x\n").unwrap();
    fs::create_dir_all(root.join(".git")).unwrap();
    fs::write(root.join(".git/bad.md"), "Status: FROZEN\n").unwrap();
    fs::create_dir_all(root.join("node_modules/x")).unwrap();
    fs::write(root.join("node_modules/x/bad.md"), "Status: FROZEN\n").unwrap();
    let r = checklist(&root, "k");
    let stamps = r["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["artifact"].as_str().unwrap().contains("status stamps"))
        .expect("stamps check");
    assert_eq!(stamps["ok"], true, "skipped dirs must not be scanned");
    fs::remove_dir_all(root).ok();
}
