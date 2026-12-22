# TUI replaces a healthy background serve instead of attaching to it

**Version:** opencode 2.6.7 (Linux x86_64, systemd user session)
**Impact:** every session drops whenever another TUI is launched under load.

## Summary

When `opencode serve` runs as a supervised service (systemd user unit), a TUI
launched afterwards treats it as missing and replaces it: the running serve is
SIGKILLed and a new one is spawned from the terminal. All connected sessions
lose their event streams (`ECONNRESET`) at once.

## Evidence (log excerpts, 2026-12-22 09:39-09:40 UTC)

Five TUIs started within one minute; each logged:

```
WARN "Background service is unresponsive; recovery cannot preserve persistent terminals"
INFO "background service starting" reason=missing previousVersion=undefined
```

then the supervised serve (in its own cgroup) exited with `status=9/KILL`, and
five clients logged `event stream disconnected ... ECONNRESET`.

## Investigation notes

- The TUI-started serve registers `~/.local/state/opencode/service.json`
  `{id, version, url, pid, password}`; a serve started by systemd does not
  write that file, hence `reason=missing previousVersion=undefined`.
- `GET /api/health` on the running serve requires the API key, so a client
  cannot even probe an anonymous serve.
- Workaround in place: an `ExecStartPost` that writes the registration file
  with the unit serve's pid/url/version/password, so TUIs find it.

## Expected behavior

A TUI should attach to any live, version-compatible serve on the local
endpoint (or clearly refuse), and should never SIGKILL a healthy server
whose only sin is missing a registration file. Ideally `opencode serve`
registers itself on start regardless of how it was launched, and the TUI
distinguishes "no service" from "unregistered service".

## Reproduction

1. `systemctl --user start opencode-serve` (unit running `opencode serve --service`)
2. Launch a TUI in a terminal while the machine is under load
3. Observe: unit's serve killed; new serve spawned from the terminal; all
   sessions reset
