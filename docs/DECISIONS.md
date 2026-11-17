# Architecture decisions

## 1. Hex-level movement

The ship itself moves on the cell graph. A turn budget and tide costs create
route choices directly. Edge construction would add ownership state without
improving the sailing and delivery loop.

## 2. Shared harbor, separate objectives

Every mode reuses port, ship and radio primitives. Each has its own
transitions and terminal predicate. Allowing arbitrary mixing would require
an explicit scoring and supply contract for every combination.

## 3. Finite reserve

A finite reserve makes cargo hoarding and simultaneous acceptance observable
in an invariant. Inexhaustible port stock would eliminate the need to route
goods back through the harbor and weaken cargo accounting tests.

## 4. One authoritative transition function

Order handlers return a candidate game after all checks. This keeps invalid
moves from changing the input. In-place undo would reduce copying and require
rollback logic across stock, visibility, scores, and trade history.

## 5. Native worker boundary

Rust has sole responsibility for rules. Node can restart a stateless worker
without moving room ownership. An in-process native extension would reduce
serialization overhead and couple deployment to platform-specific Node ABI
packaging.

## 6. Explicit field projection

The seat view enumerates permissible fields. That makes later private fields
opt-in and lets the oracle verify the public schema. Dynamic redaction would
require every new field author to recognize all exposure paths.

## 7. Independent fog randomness

Fog terrain uses a separate random stream. Reconstructing the visible map's
seed therefore gives no fog seed. A single publicly inferable seed would
make hidden tiles recoverable before a surveying order.

## 8. Optimistic quotes

Offers record intent without reserving cargo. Accept checks both current holds
in one serial transition. This supports simultaneous counteroffers and
requires the UI to handle a valid quote becoming unfundable.

## 9. Revision-bound, idempotent commands

Clients send the observed revision and an order ID. Exact retries return the
current seat view. Rebasing an obsolete action would let a network retry give
orders in a changed position.

## 10. Snapshot plus command prefix

A small atomic room file contains both current state and accepted commands.
Restart requires a single read, and an earlier public view can be rebuilt
from the prefix. A database would be more appropriate for multiple writers
or indefinite retention.

## 11. Directed route costs in the baseline

The bot computes shortest paths from known cells and pays terrain cost upon
entry. Straight-line distance would send ships through islands and underrate
the cost of reefs. Directed costs allow paths to have different outward and
return prices.

## 12. Small residual model before search expansion

The learned layer ranks actions already admitted by the engine. It can be
compared against the same route scorer and budget without confounding model
scale and rule correctness. A deeper information-set policy requires new
belief inference, training labels, and a separate evaluation plan.
