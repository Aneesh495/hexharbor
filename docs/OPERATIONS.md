# Operations and reproducibility

The server defaults to port 7311 on 127.0.0.1. Set `PORT` to change the
port. For friends on a different device, run a single instance behind an
HTTPS reverse proxy reachable by those players. Point `HARBOR_DATA` at a
private directory with write permission. Restart the same process using the
same directory. The data directory contains credentials as hashes and the
full authoritative private state. Keep it outside public static file roots.

Room codes identify rooms. Player and spectator invitations carry separate
random secrets in URL fragments. Opening a captain invitation claims an
available helm and gives that browser a seat credential. Losing its stored
credential requires a host to reopen the helm before it can be claimed
again. Use **Rotate invitations** to revoke unused invitations. Current
captain credentials remain valid. The local hotseat mode uses a confirmation
dialog before switching holds. It assumes the captains sharing a browser
trust the person controlling that device.

Back up a room directory by stopping its single writer and copying the
committed JSON files. Restoration requires a fresh directory with version 1
records. The startup loader rejects inconsistent records. A temporary file
from an interrupted write can be discarded during recovery. Backups are
private. Never publish a room record from a real match. The packaged
evidence contains synthetic and scripted test voyages with fixture names.

The Rust worker is built with Cargo and pinned registry dependencies.
Serde and its derive macros serialize messages, and serde_json parses and
writes JSON. Their transitive crate versions and registry checksums are in
[Cargo.lock](../Cargo.lock). Node and browser code uses standard APIs. The
TypeScript compiler is a build tool. The original chart uses canvas and
system font fallbacks. Graphviz is used only to render documentation diagrams.

Contributions should include a reproducible path through the core or room
entry point and expected failure behavior. Run `make test`, `make docs`,
and `git diff --check`. Changes to game rules require a compatible storage
migration or a new room format with an explicit upgrade path. Changes to
arena datasets or decision rules require a new protocol and run identifier.

```sh
make arena PROFILE=diagnostic RUN_ID=diagnostic-01
make arena PROFILE=full RUN_ID=arena-01
make verify EVIDENCE=evidence/arena-01 SOURCE=HEAD
```

The evidence verifier checks the precise executable bytes. To examine a
packaged historical run, use the included release binary on the supported
platform or obtain the exact recorded binary, and resolve the documented
source commit in the bundled Git history. Rebuilding with a different
toolchain can produce a different executable hash even when gameplay agrees.

## Graphical browser check

Install Playwright 1.56.1 and its Chromium runner, then run
`make browser-test`. The test starts a real HTTP listener, goes through the
desktop freight flow, verifies a hotseat handoff and browser reload, and
captures desktop and narrow mobile layouts from the running game. A runner
must permit process launch and a loopback listener.

```sh
npm install --no-save --no-package-lock playwright@1.56.1
npx playwright install chromium
make browser-test
```
