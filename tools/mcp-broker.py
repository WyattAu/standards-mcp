#!/usr/bin/env python3
"""mcp-broker: one MCP server process, many stdio clients.

Each opencode session spawns its own copy of every configured MCP server
(~20M each x 21 servers x N sessions). The broker collapses that: one
server process, a unix socket, and a thin stdio shim per session.

Usage:
    mcp-broker.py --socket /run/user/1000/mcp-memory.sock -- <server cmd...>
    mcp-broker.py --client --socket /run/user/1000/mcp-memory.sock   # shim

Protocol handling:
  - initialize is answered by the broker (serverInfo/capabilities cached
    from one startup handshake);
  - everything else is forwarded with globally-unique ids, replies are
    routed back to the originating client with its original id restored;
  - server notifications are broadcast to every connected client.
Tool calls are serialized on the server (MCP stdio is one pipe pair).
"""
import argparse
import json
import os
import socket
import subprocess
import sys
import threading


class Broker:
    def __init__(self, argv):
        self.proc = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                    stderr=sys.stderr, text=True, bufsize=1)
        self.lock = threading.Lock()          # write side
        self.route = {}                       # global id -> (conn, original id)
        self.conns = set()
        self.next_id = 1000
        self.router_lock = threading.Lock()
        self.init_result = None
        self.server_ready = threading.Event()

    # --- server side ---
    def server_reader(self):
        for line in self.proc.stdout:
            try:
                msg = json.loads(line)
            except json.JSONDecodeError:
                continue
            mid = msg.get("id")
            if mid is not None and isinstance(mid, int):
                with self.router_lock:
                    entry = self.route.pop(mid, None)
                if entry:
                    conn, orig = entry
                    msg["id"] = orig
                    self.send(conn, msg)
                continue
            # notification -> broadcast
            for c in list(self.conns):
                self.send(c, msg)

    def request(self, msg, timeout_payload=None):
        with self.lock:
            self.proc.stdin.write(json.dumps(msg) + "\n")
            self.proc.stdin.flush()

    # --- client side ---
    @staticmethod
    def send(conn, msg):
        try:
            with conn_write_lock:
                conn.sendall((json.dumps(msg) + "\n").encode())
        except OSError:
            pass

    def client_loop(self, conn):
        with self.router_lock:
            self.conns.add(conn)
        buf = b""
        try:
            while True:
                chunk = conn.recv(65536)
                if not chunk:
                    break
                buf += chunk
                while b"\n" in buf:
                    line, buf = buf.split(b"\n", 1)
                    if not line.strip():
                        continue
                    try:
                        msg = json.loads(line)
                    except json.JSONDecodeError:
                        self.send(conn, {"jsonrpc": "2.0", "id": None,
                                         "error": {"code": -32700, "message": "parse error"}})
                        continue
                    self.handle(msg, conn)
        finally:
            with self.router_lock:
                self.conns.discard(conn)
                for gid in [g for g, (c, _) in self.route.items() if c is conn]:
                    del self.route[gid]
            conn.close()

    def handle(self, msg, conn):
        method = msg.get("method", "")
        mid = msg.get("id")
        if method == "initialize":
            self.send(conn, {"jsonrpc": "2.0", "id": mid, "result": self.init_result})
            return
        if method.startswith("notifications/"):
            return  # per-connection lifecycle noise; server has its own
        if mid is None:  # client notification meant for the server
            return
        with self.router_lock:
            gid = self.next_id
            self.next_id += 1
            self.route[gid] = (conn, mid)
        fwd = dict(msg)
        fwd["id"] = gid
        with self.lock:
            self.proc.stdin.write(json.dumps(fwd) + "\n")
            self.proc.stdin.flush()

    def handshake(self):
        """One initialize against the server; cache what clients need."""
        req = {"jsonrpc": "2.0", "id": 1, "method": "initialize",
               "params": {"protocolVersion": "2025-06-18", "capabilities": {},
                          "clientInfo": {"name": "mcp-broker", "version": "0.1"}}}
        with self.lock:
            self.proc.stdin.write(json.dumps(req) + "\n")
            self.proc.stdin.flush()
        for line in self.proc.stdout:
            try:
                msg = json.loads(line)
            except json.JSONDecodeError:
                continue
            if msg.get("id") == 1 and "result" in msg:
                self.init_result = msg["result"]
                break
        note = {"jsonrpc": "2.0", "method": "notifications/initialized"}
        with self.lock:
            self.proc.stdin.write(json.dumps(note) + "\n")
            self.proc.stdin.flush()


conn_write_lock = threading.Lock()


def run_server(sock_path, argv):
    b = Broker(argv)
    b.handshake()
    if os.path.exists(sock_path):
        os.unlink(sock_path)
    srv = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    srv.bind(sock_path)
    os.chmod(sock_path, 0o600)
    srv.listen(64)
    threading.Thread(target=b.server_reader, daemon=True).start()
    print(f"mcp-broker: {argv[0]} serving on {sock_path}", file=sys.stderr, flush=True)
    while True:
        conn, _ = srv.accept()
        threading.Thread(target=b.client_loop, args=(conn,), daemon=True).start()


def run_client(sock_path):
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    s.connect(sock_path)

    def to_socket():
        for line in sys.stdin.buffer:
            s.sendall(line)
        try:
            s.shutdown(socket.SHUT_WR)
        except OSError:
            pass

    threading.Thread(target=to_socket, daemon=True).start()
    out = sys.stdout.buffer
    while True:
        chunk = s.recv(65536)
        if not chunk:
            break
        out.write(chunk)
        out.flush()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--socket", required=True)
    ap.add_argument("--client", action="store_true")
    ap.add_argument("server", nargs=argparse.REMAINDER)
    a = ap.parse_args()
    if a.client:
        run_client(a.socket)
        return
    srv = a.server[1:] if a.server and a.server[0] == "--" else a.server
    if not srv:
        ap.error("server command required after --")
    run_server(a.socket, srv)


if __name__ == "__main__":
    main()
