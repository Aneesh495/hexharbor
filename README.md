# Hex Harbor

An original turn-based strategy game about working the tides. Load cargo at one
port and deliver it to the next, survey hidden reefs, provision a beacon, or
race around numbered buoys. Play with bots or share a room with up to six
captains. Each turn gives you four action points. A high tide makes reefs
easier to cross, and the radio lets captains negotiate cargo swaps.

```sh
make build
make game-demo
```

Open [the local harbor](http://127.0.0.1:7311). The browser starts a three-seat
Freight Run with you at the helm. Select **Load cargo**, inspect ports for
demand, and sail by selecting a highlighted hex. **New voyage** configures
mode, human seats, bots, clocks, and room visibility. **Room** provides
invitations and moderation. At the end, choose **Watch replay** and scrub to an
earlier turn.

Build tools are Rust 1.88 or later, Node.js 24, TypeScript 5.9 or later, Python
3.11 or later, and Make. Cargo dependencies are pinned in
[Cargo.lock](Cargo.lock). Use `make build OFFLINE=--offline` with a populated
Cargo cache. The [recovery runbook](docs/OPERATIONS.md) covers settings, browser
credentials, and safe network exposure.

```sh
make test
make rules-audit
make simulate
make docs
```

The independent oracle covers 20 seeded mode and table-size pairs. The
six-seat HTTP integration test covers authorization, private observations,
trade settlement, restart, retries, host succession, and replay. See
[build status](docs/BUILD_STATUS.md) for unverified browser and deployment
evidence, and the [arena protocol](docs/EXPERIMENT_PLAN.md) for how the opponents
were evaluated.

- [Single-file browser edition](preview/README.md)
- [Rules and modes](docs/SPECIFICATION.md)
- [Architecture and diagrams](docs/ARCHITECTURE.md)
- [Arena findings](docs/FINDINGS.md)
- [Implementation decisions](docs/DECISIONS.md)
- [Walkthroughs and evidence map](docs/WALKTHROUGHS.md)
- [Operations, contributions, and dependency provenance](docs/OPERATIONS.md)
