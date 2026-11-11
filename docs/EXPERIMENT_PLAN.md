# Arena protocol 1

The arena evaluates the original game's four rules profiles. The primary unit
is a map seed with the same mode, table size, and candidate seat across arms.
The rules table size rotates from two through six. Terminal ties earn fractional
win credit. Outcomes at the rules-defined round limit are valid completions and
are reported separately from wins by reaching the full objective.

| Arm | Policy | Radio | Games |
| --- | --- | --- | ---: |
| no-radio | Route heuristic in every seat | Off | 4,000 |
| heuristic | Route heuristic in every seat | On | 4,000 |
| learned-11 | One learned residual model, heuristic elsewhere | On | 4,000 |
| learned-29 | One learned residual model, heuristic elsewhere | On | 4,000 |
| learned-47 | One learned residual model, heuristic elsewhere | On | 4,000 |

The evaluation uses seeds 104000 through 107999. The map's start offset is seed
modulo six. Game index modulo four selects the mode. Every group of four
advances the seat count. The candidate seat advances by mode and after each
20-game table-size cycle. Training runs for 120 games per initialization on
separate seed ranges beginning at training seed times 100003. Training uses a
bounded update to a 15-feature residual model. Model runs share the same legal
mask and path scorer as the heuristic. Radio policy is fixed across the three
learned arms. This design measures the residual ranking and a separate
whole-table radio ablation. It cannot attribute a result to learned bargaining.

The planned practical strength margin is +2 percentage points of candidate win
credit in every mode for every trained initialization. Report paired mean
differences with 95% cluster intervals grouped by 20 consecutive seeds, and
disaggregate by mode and table size. The gate requires every point estimate to
reach the practical margin and every lower interval endpoint to exceed zero.
The zero-effect comparison uses the radio-on all-heuristic arm. Report
successful trades, terminal scores, objective completion, the maximum measured
decision time, and missing or illegal decisions. Fail the engineering gate if
any game exhausts the transition budget, crashes, or fails independent replay
on the trace set.

The local campaign is capped at three native arena workers, 4,096 transitions
per game, 128 MB of evidence, 10 minutes per arena command, and 5 GB of total
attributable project storage. A single-worker 400-game pilot completed in
5.79 seconds on the development Mac. The evidence verifier replays every game
in a separate 20-game trace panel with one trace per mode and table-size pair.
The primary arena retains all scalar per-game outcomes. The diagnostic profile
uses 40 games per arm and 12 training games per initialization. A diagnostic
result cannot satisfy the full arena gate.

Protocol 1 was frozen before the arena run. Even a completed arena leaves
browser observations, real network deployment, and broader search and
negotiation experiments open.
