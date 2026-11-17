# Architecture

The [Rust graph](../src/board.rs) owns stable tile IDs and tide costs. The
[transition engine](../src/rules.rs) checks role, phase, costs, stock, cargo
conservation, and victory conditions before returning a new game value. The
[observation layer](../src/observe.rs) converts games into separate public and
seat-facing representations. The [policy](../src/policy.rs) consumes the
same seat observation used by the browser. It never needs an authoritative
cargo vector or a fog seed.

The [Node room service](../server/index.mjs) takes typed HTTP orders and binds
seat identity to a bearer credential. Each room has a serial lane for
commands, bot orders, clock expiration, and role changes. It calls a native
worker over line-delimited JSON. The [store](../server/store.mjs) syncs the
private snapshot and journal before returning the new revision. The browser
polls each seat projection every 750 milliseconds when its tab is visible.
The [TypeScript chart](../web/board.ts) uses a canvas for drawing and native
buttons for keyboard and screen-reader interaction.

## Contracts

- Tiles, seats, markets and goods use zero-based IDs. Displayed buoy markers
  are one-based. Costs and conservation are integers.
- Turn clocks are optional Unix epoch milliseconds in room metadata. They
  schedule an ordinary anchor command. Rules evaluation itself takes no time
  input.
- Room records use format 1. Replay uses genesis and the accepted seat/action
  prefix; order IDs and room moderation have no effect on game rule revisions.
- New rooms generate an independent eight-byte fog key and a public-map seed.
  The service returns a salted SHA-256 commitment. Salt and keys stay in
  protected room records. The public protocol exposes no disclosure endpoint.
- Node's worker queue caps at 128 pending operations. Requests time out after
  four seconds at the worker. A failed worker is disposed and a subsequent
  request can launch a new one. The worker itself holds no room state.
- A room record is capped at 3 MB with 4,096 accepted rule transitions and
  192 retained request IDs. Room operations compare an ID fingerprint before
  checking the revision. Retries inside the retention window cannot
  apply twice. A retry outside the window has a stale action revision.
- The room service is single-process. The filesystem lock contract is one
  writer per data directory. Multi-process storage and host failover need a
  different commit protocol.

## Diagrams

| Topic | Editable source | Export |
| --- | --- | --- |
| System context | [DOT](diagrams/system.dot) | [SVG](diagrams/system.svg) |
| Components | [DOT](diagrams/components.dot) | [SVG](diagrams/components.svg) |
| Hidden state ownership | [DOT](diagrams/ownership.dot) | [SVG](diagrams/ownership.svg) |
| Accepted command | [DOT](diagrams/move.dot) | [SVG](diagrams/move.svg) |
| Concurrency | [DOT](diagrams/locking.dot) | [SVG](diagrams/locking.svg) |
| Phase composition | [DOT](diagrams/turn.dot) | [SVG](diagrams/turn.svg) |
| Persistence and recovery | [DOT](diagrams/recovery.dot) | [SVG](diagrams/recovery.svg) |
| Graph distances | [DOT](diagrams/geometry.dot) | [SVG](diagrams/geometry.svg) |
| Trade lifecycle | [DOT](diagrams/radio.dot) | [SVG](diagrams/radio.svg) |
| Evidence lineage | [DOT](diagrams/arena.dot) | [SVG](diagrams/arena.svg) |
| Deployment topology | [DOT](diagrams/deploy.dot) | [SVG](diagrams/deploy.svg) |
| Independent checks | [DOT](diagrams/verification.dot) | [SVG](diagrams/verification.svg) |
