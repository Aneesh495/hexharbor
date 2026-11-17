# Rules version 1

The map contains 37 pointy-top hexes with six ports. Axial coordinates are
integers. Two cells share an edge when the sum of the absolute cube-coordinate
differences is two. Ships can share water and port hexes. Islands are
impassable. Normal water, ports, beacons and buoys cost one action point to
enter. Reefs cost two on odd rounds and three on even rounds. Fog blocks
sailing until a neighboring captain surveys it.

Each captain begins at a distinct port with an empty hold. Seat order is fixed.
The tide alternates after all seats finish. A turn has four points, and the
captain may anchor early. Each hold fits five crates in any mix of timber,
glass and oil. A port exports one type and imports a different type. Load or
deliver one crate per point spent. The supply holds 18 units of each type
across all ports, reserves, and ships. Cargo delivered or used to light a
beacon returns to reserve. Each port can receive one crate from reserve at
the start of a round, up to three in stock, in port order.

| Mode | Unique action | Scoring | Immediate finish | Round limit |
| --- | --- | --- | --- | ---: |
| Freight Run | Deliver at a port importing that good | Two points and one progress per delivered crate | Six deliveries | 15 |
| Soundings | Spend two points to survey adjacent fog | Three points and one progress per survey. One point per delivery | At least three surveys and 12 points | 15 |
| Beacon Relay | Spend two points and one glass and oil at an unlit beacon | Four points and one progress per beacon. One point per delivery | At least two beacons and 12 points | 18 |
| Tidal Regatta | Spend one point at your next numbered buoy | Three points and one progress per buoy. One point per delivery | All four buoys visited in order | 15 |

At the round limit, compare objective progress first and score second.
Identical standings share first place. This permits valid round-limit outcomes
when players split the finite beacons or fog among themselves. The
[machine-readable registry](rules.json) covers two through six seats per mode.
Every room selects one mode.

## Radio

Any quote includes the active captain and one other seat. A proposal can give
or request one to three crates on each side, in disjoint good types. Quote
creation checks the sender's hold. It leaves cargo available for other
orders. Accepting rechecks both holds, their capacities, listed recipient,
and current turn under the same room lock. A counter closes its parent and
gets a new ID. Eight can be open and 16 can be issued per turn. End of turn
and immediate victory close every remaining quote.

## Public and private data

Positions, port stocks, deliveries, score and cargo counts are public.
A captain sees their own cargo and radio traffic addressed to or from their
seat. Public movement and stock changes permit players to make inferences
about cargo. Spectators receive no private quotes or cargo vectors. Fogged
terrain is absent from public and player snapshots until revealed. Completed
replays show the public projection from the selected revision.

Game rules and maps are authored for Hex Harbor. The six ports, four voyage
profiles, ships, icons, and chart styling are part of this project.
