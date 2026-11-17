# Execution paths and evidence

## First freight delivery

Start Freight Run and select **Load cargo** at the first port. Inspect
neighboring hexes and find a destination whose import matches the crate.
Click highlighted water to sail, ending the turn when necessary. When the
ship reaches the importing port, **Deliver cargo** consumes the crate and
adds two points. The path joins the [chart events](../web/app.ts),
[room revisions](../server/index.mjs), and [native market rules](../src/rules.rs).
Use `make simulate` to produce complete native voyages on fixed seeds.

## Sound a fog bank

Create Soundings. Sail adjacent to a question-mark hex with two points
remaining, then select the hex. The reveal changes the board and the captain's
score in one transition. The [observation tests](../tests/rules.rs) compare
spectator and seat views and separately perturb hidden state to check
projection invariance.

## Reconnect during a negotiation

A captain offers cargo, the recipient counters, and the original sender
accepts the new quote. The [HTTP integration](../tests/rooms.test.mjs)
opens a fresh room service instance after the counter and reconnects with the
existing bearer. Two simultaneous copies of the acceptance produce one
settlement and one idempotent response. A second valid-looking quote fails
because its cargo was already spent. Run `make room-test`.

## Inspect a finished voyage

The same integration lets a human-scripted captain and five bot seats reach a
valid finish. It requests frame zero and the final frame through the normal
replay endpoint. Frame zero still contains ten hidden cells. The
[independent oracle](../tools/oracle.py) reconstructs map layout and
movement, scores and trades. The [verifier](../tools/verify.py) also sends
public replay requests to the archived native executable.

## Claims and checks

| Claim | Check or raw artifact |
| --- | --- |
| Every original mode starts with 2 to 6 captains | `make rules-audit`, `docs/rules.json` |
| Resource and score changes replay independently | `traces.ndjson`, `room.json`, `make verify` |
| Private inventory and early fog are excluded | `tests/rules.rs`, `tests/rooms.test.mjs`, `room.json` |
| Accepted quotes survive reconnect and cannot be applied twice | `room.json`, `tests/rooms.test.mjs` |
| Learned parameters change and the native engine uses the model | `model-*.json`, `COMMANDS.jsonl`, `learned-*.ndjson` |
| Exact provenance comes from source and executable hashes | `SOURCE_INPUTS.json`, `ENVIRONMENT.json` |
