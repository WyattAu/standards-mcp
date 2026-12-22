//! The estate-gates tool catalog: the five tools the python reference
//! (standards-dist/mcp/standards_mcp.py) exposes, wrapping the canonical
//! scripts per SPEC-CORE SC-9 (scripts are canonical; servers only wrap).
//!
//! Tool schemas are ported verbatim from the python TOOLS list so both
//! servers advertise identical surfaces (tests/protocol.rs checks this).

use crate::route;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;

pub const SERVER_NAME: &str = "wyattau-standards-mcp";

const TAIL: usize = 4000; // python: .strip()[-4000:]

pub struct StandardsCatalog {
    /// standards-dist root (canonical scripts + skills tree)
    pub dist: PathBuf,
}

impl StandardsCatalog {
    pub fn from_env() -> Self {
        let dist = std::env::var("STANDARDS_DIST")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                let home = std::env::var("HOME").unwrap_or_else(|_| "/root".into());
                PathBuf::from(home).join(".local/share/standards-dist")
            });
        Self { dist }
    }

    fn skills(&self) -> PathBuf {
        self.dist.join("skills")
    }

    fn spec_scripts(&self) -> PathBuf {
        self.skills().join("spec-standards").join("scripts")
    }

    /// python: sh(...) — merged output, tail-truncated like the reference.
    fn sh(&self, program: &str, args: &[&str], cwd: &PathBuf) -> std::io::Result<(i32, String)> {
        let out = Command::new(program).args(args).current_dir(cwd).output()?;
        let mut text = String::from_utf8_lossy(&out.stdout).to_string();
        text.push_str(&String::from_utf8_lossy(&out.stderr));
        Ok((out.status.code().unwrap_or(-1), text.trim().to_string()))
    }
}

fn tail(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let start = chars.len().saturating_sub(TAIL);
    chars[start..].iter().collect()
}

fn resolve(p: &str) -> PathBuf {
    // python Path(...).resolve(): expanduser is NOT applied there, but the
    // route tool uses expanduser; be strict like the reference.
    PathBuf::from(p)
}

pub fn expand(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/") {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(p)
}

/// The `tools/list` payload — schemas ported verbatim from the reference.
pub fn tools_schema() -> Value {
    json!({"tools": [
        {
            "name": "doc_lint",
            "description": "Run the WyattAu docs gate (doc-lint.sh) on a checkout at a tier. Blocking checks: em-dash rule, status stamps; tier-dependent: truth table, llms.txt, markdownlint, oracle lines. Returns the full gate output.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type": "string", "description": "Repo checkout path"},
                    "tier": {"type": "string", "enum": ["s", "k", "a", "d"], "description": "Docs tier (SPEC-CORE 8)"},
                },
                "required": ["path", "tier"],
            },
        },
        {
            "name": "spec_audit",
            "description": "Run spec-audit.py --repo on a checkout: truth table, oracle lines, llms.txt presence/placeholders/freshness. Returns the audit output and verdict.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type": "string"},
                    "tier": {"type": "string", "enum": ["s", "k", "a", "d"]},
                },
                "required": ["path", "tier"],
            },
        },
        {
            "name": "conformance_checklist",
            "description": "Return the concrete missing-artifact worklist for a repo to conform at a tier: truth table, llms.txt, status stamps, oracle line, docs workflow, registry block.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type": "string"},
                    "tier": {"type": "string", "enum": ["s", "k", "a", "d"]},
                },
                "required": ["path", "tier"],
            },
        },
        {
            "name": "estate_status",
            "description": "Validate a registry (estate.yml docs blocks): count repos with docs blocks, list tier/status/last_audit per repo. Requires the registry path.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "registry_path": {"type": "string"},
                },
                "required": ["registry_path"],
            },
        },
        {
            "name": "estate_graph",
            "description": "Query the estate meta-graph (github.com/WyattAu/estate-registries graph/estate.meta.graph.json): repo kind/CI/estate deps for one repo, filter repos by kind or CI, or overall counts. Use instead of re-deriving estate facts.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "repo": {"type": "string", "description": "repo name to look up"},
                    "kind": {"type": "string", "description": "filter repos by kind (crate/python/node/nix/docs/canon/other...)"},
                    "ci": {"type": "boolean", "description": "filter repos by CI presence"},
                },
            },
        },
        {
            "name": "standards_route",
            "description": "Route a task across the estate canons: delegate to each canon's router script where one exists (authoritative), fall back to keyword hints where the canon has no --task router.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "task": {"type": "string"},
                },
                "required": ["task"],
            },
        },
    ]})
}

impl StandardsCatalog {
    fn tool_doc_lint(&self, args: &Value) -> Result<Value, String> {
        let path = args
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or("missing arg: path")?;
        let tier = args
            .get("tier")
            .and_then(|v| v.as_str())
            .ok_or("missing arg: tier")?;
        let p = resolve(path);
        let script = self.spec_scripts().join("doc-lint.sh");
        let (code, out) = self
            .sh("bash", &[&script.to_string_lossy(), tier], &p)
            .map_err(|e| format!("io error: {e}"))?;
        Ok(json!({"exit": code, "output": tail(&out)}))
    }

    fn tool_spec_audit(&self, args: &Value) -> Result<Value, String> {
        let path = args
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or("missing arg: path")?;
        let tier = args
            .get("tier")
            .and_then(|v| v.as_str())
            .ok_or("missing arg: tier")?;
        let p = resolve(path);
        let script = self.spec_scripts().join("spec-audit.py");
        let (code, out) = self
            .sh(
                "python3",
                &[&script.to_string_lossy(), "--repo", ".", "--tier", tier],
                &p,
            )
            .map_err(|e| format!("io error: {e}"))?;
        Ok(json!({"exit": code, "output": tail(&out)}))
    }

    fn tool_conformance_checklist(&self, args: &Value) -> Result<Value, String> {
        let path = args
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or("missing arg: path")?;
        let tier = args
            .get("tier")
            .and_then(|v| v.as_str())
            .ok_or("missing arg: tier")?;
        let root = resolve(path);
        let mut checks: Vec<Value> = Vec::new();

        // truth table (SC-1)
        let mut contract = root.join("AGENTS.md");
        if !contract.exists() {
            contract = root.join("README.md");
        }
        let tt_ok = contract.exists()
            && std::fs::read_to_string(&contract)
                .map(|t| t.contains("## Where the truth lives"))
                .unwrap_or(false);
        checks.push(json!({
            "artifact": "truth table (SC-1)",
            "required": tier == "s" || tier == "a",
            "ok": tt_ok,
            "how": "Add the '## Where the truth lives' table to AGENTS.md (templates/TRUTH-TABLE.md)"
        }));

        // llms.txt (SC-10)
        let llms = root.join("llms.txt");
        checks.push(json!({
            "artifact": "llms.txt projection (SC-10)",
            "required": tier == "s" || tier == "a",
            "ok": llms.exists(),
            "how": "Write llms.txt: title, one-paragraph summary, links to normative files"
        }));

        // status stamps (SC-5)
        let mut stamps_ok = true;
        let mut stamp_file = String::new();
        for f in walk_md(&root) {
            if let Ok(body) = std::fs::read_to_string(&f) {
                for line in body.lines() {
                    if line.contains("Status:") && line.contains("FROZEN") && !has_iso_date(line) {
                        stamps_ok = false;
                        stamp_file = f.display().to_string();
                    }
                    if line.contains("Status:")
                        && line.contains("SUPERSEDED")
                        && !line.contains(" by ")
                    {
                        stamps_ok = false;
                        stamp_file = f.display().to_string();
                    }
                }
            }
        }
        checks.push(json!({
            "artifact": "status stamps well-formed (SC-5)",
            "required": true,
            "ok": stamps_ok,
            "how": format!("Add ISO date to FROZEN / successor to SUPERSEDED ({})", if stamp_file.is_empty() { "none found".into() } else { stamp_file })
        }));

        // oracle lines (SC-6, tier s only)
        if tier == "s" {
            for f in walk_spec_files(&root) {
                if let Ok(body) = std::fs::read_to_string(&f) {
                    if !body.contains("Oracle:") && !body.contains("No-oracle") {
                        checks.push(json!({
                            "artifact": format!("oracle line in {} (SC-6)", f.file_name().unwrap_or_default().to_string_lossy()),
                            "required": true,
                            "ok": false,
                            "how": "Add '**Oracle:** <path>' or 'No-oracle: <reason>'"
                        }));
                    }
                }
            }
        }

        // docs workflow (SC-9)
        let wf = root.join(".github").join("workflows").join("docs.yml");
        checks.push(json!({
            "artifact": "shared docs workflow (SC-9)",
            "required": true,
            "ok": wf.exists(),
            "how": "Add .github/workflows/docs.yml calling WyattAu/spec-standards/.github/workflows/docs.yml@main"
        }));

        let missing: Vec<&Value> = checks
            .iter()
            .filter(|c| {
                c["required"].as_bool().unwrap_or(false) && !c["ok"].as_bool().unwrap_or(false)
            })
            .collect();
        Ok(json!({
            "tier": tier,
            "conformant": missing.is_empty(),
            "checks": checks,
            "missing_count": missing.len(),
        }))
    }

    fn tool_estate_status(&self, args: &Value) -> Result<Value, String> {
        let reg = args
            .get("registry_path")
            .and_then(|v| v.as_str())
            .ok_or("missing arg: registry_path")?;
        let text = std::fs::read_to_string(resolve(reg)).map_err(|e| format!("read error: {e}"))?;
        let data: Value = serde_yaml::from_str(&text).map_err(|e| format!("yaml error: {e}"))?;
        let repos = data.get("repos").cloned().unwrap_or(Value::Null);
        let mut rows: Vec<Value> = Vec::new();
        let mut total = 0usize;
        if let Some(map) = repos.as_object() {
            for (name, entry) in map {
                total += 1;
                if let Some(docs) = entry.get("docs") {
                    rows.push(json!({
                        "repo": name,
                        "tier": docs.get("tier"),
                        "status": docs.get("status"),
                        "last_audit": docs.get("last_audit"),
                    }));
                }
            }
        }
        rows.sort_by(|a, b| {
            a["repo"]
                .as_str()
                .unwrap_or("")
                .cmp(b["repo"].as_str().unwrap_or(""))
        });
        Ok(json!({
            "repos_with_blocks": rows.len(),
            "total_repos": total,
            "blocks": rows,
        }))
    }

    fn tool_standards_route(&self, args: &Value) -> Result<Value, String> {
        let task = args
            .get("task")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("");
        if task.is_empty() {
            return Ok(json!({"error": "task required"}));
        }
        Ok(route::run(task, &self.dist))
    }

    fn tool_estate_graph(&self, args: &Value) -> Result<Value, String> {
        let path = std::env::var("ESTATE_GRAPH")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| {
                let home = std::env::var("HOME").unwrap_or_default();
                std::path::PathBuf::from(home).join(
                    "dev/src/github.com/WyattAu/estate-registries/graph/estate.meta.graph.json",
                )
            });
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("graph not found at {}: {e}", path.display()))?;
        let graph: Value =
            serde_json::from_str(&text).map_err(|e| format!("graph parse error: {e}"))?;
        let data = graph.get("data").cloned().unwrap_or(Value::Null);
        let repos = data.get("repos").cloned().unwrap_or(json!({}));

        if let Some(name) = args.get("repo").and_then(|v| v.as_str()) {
            return match repos.get(name) {
                Some(entry) => Ok(json!({"repo": name, "entry": entry})),
                None => Ok(json!({"repo": name, "error": "not in the estate graph"})),
            };
        }

        let kind = args.get("kind").and_then(|v| v.as_str());
        let ci = args.get("ci").and_then(|v| v.as_bool());
        if kind.is_some() || ci.is_some() {
            let mut names: Vec<&str> = repos
                .as_object()
                .map(|m| {
                    m.iter()
                        .filter(|(_, e)| {
                            kind.map_or(true, |k| e.get("kind").and_then(|v| v.as_str()) == Some(k))
                                && ci.map_or(true, |c| {
                                    e.get("ci").and_then(|v| v.as_bool()) == Some(c)
                                })
                        })
                        .map(|(n, _)| n.as_str())
                        .collect()
                })
                .unwrap_or_default();
            names.sort_unstable();
            return Ok(json!({"kind": kind, "ci": ci, "count": names.len(), "repos": names}));
        }

        Ok(json!({"counts": data.get("counts"), "total_repos": repos.as_object().map(|m| m.len())}))
    }
}

// mcp-kit-core: the server implements exactly this trait.
impl mcp_kit_core::ToolCatalog for StandardsCatalog {
    fn name(&self) -> &str {
        SERVER_NAME
    }
    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }
    fn tools(&self) -> Value {
        tools_schema()
    }
    fn call(&self, tool: &str, args: &Value) -> Result<Value, String> {
        match tool {
            "doc_lint" => self.tool_doc_lint(args),
            "spec_audit" => self.tool_spec_audit(args),
            "conformance_checklist" => self.tool_conformance_checklist(args),
            "estate_status" => self.tool_estate_status(args),
            "standards_route" => self.tool_standards_route(args),
            "estate_graph" => self.tool_estate_graph(args),
            other => Err(format!("unknown tool {other}")),
        }
    }
}

fn has_iso_date(line: &str) -> bool {
    // python re.search(r"\d{4}-\d{2}-\d{2}", line): any 10-char window of
    // digits + dashes with dashes at the right offsets, not preceded by an
    // alphanumeric character.
    let b = line.as_bytes();
    b.windows(10).enumerate().any(|(i, w)| {
        w.iter().all(|c| c.is_ascii_digit() || *c == b'-')
            && w[4] == b'-'
            && w[7] == b'-'
            && line[..i]
                .chars()
                .last()
                .is_none_or(|c| !c.is_ascii_alphanumeric())
    })
}

fn skip_parts(p: &std::path::Path) -> bool {
    p.components().any(|c| {
        let s = c.as_os_str().to_string_lossy();
        s == ".git" || s == "node_modules" || s == "vendor" || s == "dist"
    })
}

/// all *.md under root, skipping .git/node_modules/vendor/dist (python rglob semantics)
fn walk_md(root: &std::path::Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    walk_files(root, &mut |f| {
        if f.extension().is_some_and(|e| e == "md") && !skip_parts(f) {
            out.push(f.to_path_buf());
        }
    });
    out
}

/// SPEC*.md files, same skips
fn walk_spec_files(root: &std::path::Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    walk_files(root, &mut |f| {
        let name = f
            .file_name()
            .map_or_else(|| "".into(), |e| e.to_string_lossy().to_string());
        if name.starts_with("SPEC") && f.extension().is_some_and(|e| e == "md") && !skip_parts(f) {
            out.push(f.to_path_buf());
        }
    });
    out
}

fn walk_files(dir: &std::path::Path, f: &mut dyn FnMut(&std::path::Path)) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        let mut paths: Vec<std::path::PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for p in paths {
            if p.is_symlink() {
                continue;
            }
            if p.is_dir() {
                walk_files(&p, f);
            } else {
                f(&p);
            }
        }
    }
}
