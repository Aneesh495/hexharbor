# Build status

Hex Harbor contains four original rules profiles for two to six captains.
The source, room service, browser, route heuristic, radio policy, and
small trainable value model are included.

| Area | Status | Evidence |
| --- | --- | --- |
| Original rules, map topology and cargo conservation | Passed scoped checks | `make test`, `make rules-audit` |
| Projection, private radio and replay | Passed scoped checks | `tests/rules.rs`, `tests/rooms.test.mjs` |
| Six-seat counteroffer, server restart, retry and host transfer | Passed HTTP integration | `make room-test` uses the Node HTTP parser and an in-process transport |
| Live browser playthrough and small-screen playtest | Blocked on this host | TCP listen returned EPERM. Headless Chrome exited before starting |
| Learned policy | Strength gate failed | 20,000 games, three initializations, and no win improvement in any mode. [Findings](FINDINGS.md) |
| Independent full information-set search and learned bargaining | Unverified | Shipped bots use legal masked route scoring and fixed bilateral utility |
| GitHub publication and remote parity | Blocked on this host | GitHub host lookup failed and authenticated CLI access could not be confirmed |
| Full release acceptance | Open | The independent arena, browser, and publication gates have separate requirements |

The included scenarios use Hex Harbor's own rules, visuals, and maps.
