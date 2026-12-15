//! standards-mcp — single-instance MCP server for the WyattAu estate gates.
//!
//! Modes:
//!   daemon  unix-socket accept loop, thread per connection, ONE shared
//!           catalog (the single instance every opencode session shares).
//!   client  stdin/stdout pipe forwarder — what opencode sessions spawn
//!           (microsecond startup, ~100 KB; replaces the python
//!           interpreter per session).
//!   serve   plain stdio MCP via mcp-kit-core (debug/parity mode).
//!
//! All JSON-RPC framing lives in mcp-kit-core (serve_with per
//! connection); this binary only picks transports.

use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::Arc;

use standards_mcp::catalog;

fn default_socket() -> PathBuf {
    if let Ok(rt) = std::env::var("XDG_RUNTIME_DIR") {
        return PathBuf::from(rt).join("standards-mcp.sock");
    }
    let uid = unsafe { libc_uid() };
    PathBuf::from(format!("/run/user/{uid}/standards-mcp.sock"))
}

// std-only uid read (no libc dep): /proc/self/status
fn libc_uid() -> u32 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("Uid:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1000);
        }
    }
    1000
}

fn catalog() -> Arc<catalog::StandardsCatalog> {
    let dist = std::env::var("STANDARDS_DIST")
        .map(PathBuf::from)
        .unwrap_or_else(|_| catalog::StandardsCatalog::from_env().dist);
    Arc::new(catalog::StandardsCatalog { dist })
}

fn handle_conn(stream: UnixStream, cat: Arc<catalog::StandardsCatalog>) {
    let mut reader = std::io::BufReader::new(stream.try_clone().expect("clone read side"));
    let mut writer = stream;
    let _ = mcp_kit_core::serve_with(
        cat.as_ref(),
        &mut reader,
        &mut writer,
    );
}

fn daemon(socket: &PathBuf) -> i32 {
    let _ = std::fs::remove_file(socket); // stale socket from a dead daemon
    let listener = UnixListener::bind(socket).unwrap_or_else(|e| {
        eprintln!("standards-mcp: cannot bind {}: {e}", socket.display());
        std::process::exit(1);
    });
    eprintln!(
        "standards-mcp daemon listening on {} (one shared catalog)",
        socket.display()
    );
    let cat = catalog();
    for stream in listener.incoming() {
        match stream {
            Ok(s) => {
                let cat = Arc::clone(&cat);
                std::thread::spawn(move || handle_conn(s, cat));
            }
            Err(e) => eprintln!("accept error: {e}"),
        }
    }
    0
}

fn client(socket: &PathBuf) -> i32 {
    use std::io::{Read, Write};
    let sock = UnixStream::connect(socket).unwrap_or_else(|e| {
        eprintln!(
            "standards-mcp: cannot connect {}: {e} — is the daemon running? (systemctl --user start standards-mcp)",
            socket.display()
        );
        std::process::exit(1);
    });
    let mut sock_r = sock.try_clone().expect("clone");
    let mut sock_w = sock;

    let to_server = std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        loop {
            match std::io::stdin().read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if sock_w.write_all(&buf[..n]).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        let _ = sock_w.shutdown(std::net::Shutdown::Write);
    });

    let mut out = std::io::stdout();
    let mut buf = [0u8; 8192];
    loop {
        match sock_r.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if out.write_all(&buf[..n]).is_err() {
                    break;
                }
                let _ = out.flush();
            }
            Err(_) => break,
        }
    }
    let _ = to_server.join();
    0
}

fn usage() -> i32 {
    eprintln!(
        "usage: standards-mcp <daemon|client|serve> [--socket PATH]\n\n\
         daemon  unix-socket server (single instance; systemd user service)\n\
         client  stdin/stdout MCP forwarder (what opencode sessions spawn)\n\
         serve   plain stdio MCP (debugging; parity with the python reference)"
    );
    2
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap_or_else(|| "daemon".into());
    let mut socket = default_socket();
    let mut rest = args.collect::<Vec<_>>();
    let mut i = 0;
    while i < rest.len() {
        if rest[i] == "--socket" {
            if let Some(p) = rest.get(i + 1) {
                socket = PathBuf::from(p);
            }
            rest.drain(i..=i + 1.min(rest.len() - 1));
        } else {
            i += 1;
        }
    }
    let _ = rest;

    let code = match mode.as_str() {
        "daemon" => daemon(&socket),
        "client" => client(&socket),
        "serve" => {
            let cat = catalog();
            mcp_kit_core::serve(cat.as_ref())
        }
        _ => usage(),
    };
    std::process::exit(code);
}
