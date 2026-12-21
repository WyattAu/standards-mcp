//! Transport round-trip: daemon on a unix socket + client pipe forwarder.
//! Proves the single-instance path end to end (spawned binaries, real socket),
//! not just the in-memory serve loop that tests/protocol.rs covers.

use std::io::{BufRead, Write};
use std::process::{Command, Stdio};

fn bin(name: &str) -> &'static str {
    match name {
        "standards-mcp" => env!("CARGO_BIN_EXE_standards-mcp"),
        _ => unreachable!(),
    }
}

#[test]
fn daemon_and_client_roundtrip() {
    let dir = std::env::temp_dir().join(format!("standards-mcp-transport-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let sock = dir.join("t.sock");

    let mut daemon = Command::new(bin("standards-mcp"))
        .args(["daemon", "--socket", sock.to_str().unwrap()])
        .stderr(Stdio::null())
        .spawn()
        .expect("daemon spawns");

    // wait for the socket (daemon binds before accepting)
    for _ in 0..50 {
        if sock.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(sock.exists(), "daemon bound the socket");

    let mut client = Command::new(bin("standards-mcp"))
        .args(["client", "--socket", sock.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("client spawns");

    let mut stdin = client.stdin.take().unwrap();
    writeln!(stdin, r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"2025-06-18"}}}}"#).unwrap();
    writeln!(stdin, r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list"}}"#).unwrap();
    stdin.flush().unwrap();
    drop(stdin); // half-close: server replies then sees EOF

    let out = client.wait_with_output().expect("client exits");
    let lines: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(lines.len(), 2, "one reply per request through the socket");
    let init: serde_json::Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(
        init["result"]["serverInfo"]["name"],
        "wyattau-standards-mcp"
    );
    let tools: serde_json::Value = serde_json::from_str(&lines[1]).unwrap();
    assert_eq!(
        tools["result"]["tools"].as_array().unwrap().len(),
        5,
        "five tools served by the single daemon"
    );

    let _ = daemon.kill();
    let _ = daemon.wait();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn client_without_daemon_fails_closed() {
    let dir = std::env::temp_dir().join(format!("standards-mcp-nodaemon-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let sock = dir.join("absent.sock");
    let out = Command::new(bin("standards-mcp"))
        .args(["client", "--socket", sock.to_str().unwrap()])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .expect("client runs");
    assert_eq!(
        out.status.code(),
        Some(1),
        "no daemon -> exit 1, never a hang"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
