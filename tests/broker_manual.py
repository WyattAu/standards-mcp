#!/usr/bin/env python3
"""Broker test: one standards-mcp serve process, three concurrent clients,
each gets ITS OWN replies with original ids restored."""
import json
import os
import socket
import subprocess
import sys
import threading
import time

BROKER = "/tmp/opencode/mcp-broker.py"
SOCK = "/tmp/opencode/broker-test.sock"
SERVER = ["/fast/bin/standards-mcp", "serve"]


def client(task):
    p = subprocess.Popen([sys.executable, BROKER, "--client", "--socket", SOCK],
                         stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    reqs = [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize",
         "params": {"protocolVersion": "2025-06-18", "capabilities": {},
                    "clientInfo": {"name": f"t{task}", "version": "1"}}},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
        {"jsonrpc": "2.0", "id": 3, "method": "tools/call",
         "params": {"name": "standards_route", "arguments": {"task": task}}},
    ]
    for r in reqs:
        p.stdin.write(json.dumps(r) + "\n")
    p.stdin.flush()
    got = {}
    deadline = time.time() + 60
    while len(got) < 3 and time.time() < deadline:
        line = p.stdout.readline()
        if not line:
            break
        m = json.loads(line)
        if "id" in m:
            got[m["id"]] = m
    p.kill()
    return got


def check(name, got, task):
    ok = all(i in got for i in (1, 2, 3))
    tools = got.get(2, {}).get("result", {}).get("tools", [])
    text = got.get(3, {}).get("result", {}).get("content", [{}])[0].get("text", "")
    echoed = task in text
    print(f"{name}: replies={sorted(got)} tools={len(tools)} task_echo={echoed} "
          f"-> {'PASS' if ok and len(tools) == 5 and echoed else 'FAIL'}")
    return ok and len(tools) == 5 and echoed


def main():
    srv = subprocess.Popen([sys.executable, BROKER, "--socket", SOCK, "--"] + SERVER,
                           stderr=subprocess.DEVNULL)
    for _ in range(100):
        if os.path.exists(SOCK):
            break
        time.sleep(0.1)
    time.sleep(0.5)
    results = {}

    def run(i, task):
        results[i] = check(f"client{i}", client(task), task)

    ts = [threading.Thread(target=run, args=(i, f"pattern design task {i}")) for i in range(3)]
    for t in ts:
        t.start()
    for t in ts:
        t.join()
    srv.kill()
    if os.path.exists(SOCK):
        os.unlink(SOCK)
    print("BROKER TEST:", "PASS" if all(results.values()) else "FAIL")


if __name__ == "__main__":
    main()
