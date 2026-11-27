# Build status

Hex Harbor contains four original rules profiles for two to six captains.
The source, room service, browser, route heuristic, radio policy, and
small trainable value model are included.

| Area | Status | Evidence |
| --- | --- | --- |
| Original rules, map topology and cargo conservation | Passed scoped checks | `make test`, `make rules-audit` |
| Projection, private radio and replay | Passed scoped checks | `tests/rules.rs`, `tests/rooms.test.mjs` |
| Six-seat counteroffer, server restart, retry and host transfer | Passed HTTP integration | `make room-test` uses the Node HTTP parser and an in-process transport |
| Single-file browser edition | Engine parity passed | `make portable-test` matched 1,221 accepted commands in four complete six-seat matches |
| Live browser playthrough and small-screen playtest | Blocked on this host | TCP listen returned EPERM. Headless Chrome exited before starting |
| Learned policy | Strength gate failed | 20,000 games, three initializations, and no win improvement in any mode. [Findings](FINDINGS.md) |
| Independent full information-set search and learned bargaining | Unverified | Shipped bots use legal masked route scoring and fixed bilateral utility |
| Hosted source and local history | Publication blocked | The GitHub repository was created. Its branch still has the starter README after GitHub integration writes and web uploads failed. The release package carries the original local Git history |
| Full release acceptance | Open | The independent arena, browser, and publication gates have separate requirements |

The included scenarios use Hex Harbor's own rules, visuals, and maps.
