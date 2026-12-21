//! Canon routing: ported from tool_standards_route in the python reference
//! (standards-dist/mcp/standards_mcp.py). The ROUTE_TABLE, stemmer, and
//! delegation order are identical; deterministic computation stays a
//! script (skill-forge doctrine) — the router delegates to each canon's
//! route.py where one exists.

use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;

pub struct RouteEntry {
    pub canon: &'static str,
    pub roots: &'static [&'static str],
    pub script: Option<&'static str>,
    pub base_args: Option<&'static [&'static str]>,
    pub hints: &'static [&'static str],
}

pub static ROUTE_TABLE: &[RouteEntry] = &[
    RouteEntry {
        canon: "pattern-standards",
        roots: &["~/dev/src/github.com/WyattAu/pattern-standards"],
        script: Some("scripts/route.py"),
        base_args: Some(&["--task"]),
        hints: &[
            "pattern",
            "design",
            "architecture",
            "pagination",
            "idempotency",
            "cache",
            "deadline",
            "circuit",
            "webhook",
            "backfill",
            "experiment",
            "margin",
            "skew",
        ],
    },
    RouteEntry {
        canon: "seo-standards",
        roots: &["~/dev/src/github.com/WyattAu/seo-standards"],
        script: Some("scripts/route.py"),
        base_args: Some(&["--task"]),
        hints: &[
            "seo",
            "search",
            "ranking",
            "sitemap",
            "crawl",
            "serp",
            "structured data",
            "index",
        ],
    },
    RouteEntry {
        canon: "spec-standards",
        roots: &[
            "~/dev/src/spec-standards",
            "~/dev/src/github.com/WyattAu/spec-standards",
        ],
        script: None,
        base_args: None,
        hints: &[
            "spec",
            "docs tier",
            "truth table",
            "doc lint",
            "llms.txt",
            "oracle",
            "status stamp",
        ],
    },
    RouteEntry {
        canon: "engineering-standards",
        roots: &["~/dev/src/github.com/WyattAu/engineering-standards"],
        script: None,
        base_args: None,
        hints: &[
            "ci tier",
            "coverage",
            "loom",
            "miri",
            "crate layer",
            "release gate",
        ],
    },
    RouteEntry {
        canon: "standards",
        roots: &["~/dev/src/standards"],
        script: None,
        base_args: None,
        hints: &["prose", "voice", "em dash", "writing", "register"],
    },
];

fn stem(w: &str) -> String {
    for suf in ["ing", "ion", "ies", "ed", "es", "s"] {
        if w.len() > suf.len() + 2 && w.ends_with(suf) {
            return w[..w.len() - suf.len()].to_string();
        }
    }
    w.to_string()
}

fn words(task: &str) -> std::collections::HashSet<String> {
    task.to_lowercase()
        .split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit())
        .filter(|w| !w.is_empty())
        .map(stem)
        .collect()
}

fn keyword_hit(words: &std::collections::HashSet<String>, hints: &[&str]) -> bool {
    let h: std::collections::HashSet<String> = hints.iter().map(|h| stem(h)).collect();
    words.intersection(&h).next().is_some()
}

/// python sh(..., timeout=30): poll-wait, kill past 30s (std-only).
fn sh_timeout(program: &str, args: &[&str], cwd: &PathBuf, timeout_secs: u64) -> (i32, String) {
    let mut child = match Command::new(program)
        .args(args)
        .current_dir(cwd)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return (-1, format!("spawn error: {e}")),
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(timeout_secs);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut out = child
                    .stdout
                    .take()
                    .map(|mut s| {
                        use std::io::Read;
                        let mut b = String::new();
                        let _ = s.read_to_string(&mut b);
                        b
                    })
                    .unwrap_or_default();
                let err = child
                    .stderr
                    .take()
                    .map(|mut s| {
                        use std::io::Read;
                        let mut b = String::new();
                        let _ = s.read_to_string(&mut b);
                        b
                    })
                    .unwrap_or_default();
                out.push_str(&err);
                return (status.code().unwrap_or(-1), out.trim().to_string());
            }
            Ok(None) => {
                if std::time::Instant::now() > deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return (-1, String::new());
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Err(_) => return (-1, String::new()),
        }
    }
}

pub fn expand(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/") {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(p)
}

fn tail(s: &str, n: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    let start = chars.len().saturating_sub(n);
    chars[start..].iter().collect()
}

pub fn run(task: &str, _dist: &PathBuf) -> Value {
    let words = words(task);
    let mut routes: Vec<Value> = Vec::new();
    for entry in ROUTE_TABLE {
        let kw_hit = keyword_hit(&words, entry.hints);
        let mut out_line: Option<(&str, String)> = None;
        if let Some(script) = entry.script {
            for root in entry.roots {
                let rp = expand(root);
                let sp = rp.join(script);
                if !sp.is_file() {
                    continue;
                }
                let sp_str = sp.to_string_lossy().to_string();
                let mut argv: Vec<&str> = vec![sp_str.as_str()];
                if let Some(base) = entry.base_args {
                    argv.extend_from_slice(base);
                    argv.push(task);
                }
                let (code, out) = sh_timeout("python3", &argv, &rp, 30);
                if code == 0 && !out.is_empty() {
                    out_line = Some(("canon-router", tail(&out, 1500)));
                    break;
                }
                if code == 1 && kw_hit && !out.is_empty() {
                    out_line = Some(("canon-router-ambiguous", tail(&out, 800)));
                }
            }
        }
        if let Some((source, output)) = out_line {
            routes.push(json!({
                "canon": entry.canon,
                "source": source,
                "script": format!("{}/{}", entry.canon, entry.script.unwrap_or("")),
                "output": output,
            }));
        } else if kw_hit {
            let hint = match entry.script {
                Some(s) => format!("{}/{}", entry.canon, s),
                None => format!("{} (fact router: pass the repo path)", entry.canon),
            };
            routes.push(json!({ "canon": entry.canon, "source": "keyword hint", "run": hint }));
        }
    }
    json!({
        "task": task,
        "routes": routes,
        "note": "canon-router outputs are authoritative; keyword hints mean the canon has no task router for this question",
    })
}
