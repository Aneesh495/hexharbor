# Arena findings

Protocol 1 finished 20,000 games across five arms and four original scenarios.
Executable source commit `bee739acbe3d7c84cf43f03b3f87a80b8daf96db`.
Run `arena-original-v1` took 144 seconds and produced 4.75 MB of raw evidence.
The verifier replayed 20 frozen game transcripts and one six-seat HTTP room
transcript in the independent oracle, then matched the archived worker's
terminal projections.

| Mode | Games per arm | Immediate objective, heuristic radio on | Round-cap finishes | Heuristic designated-seat credit | Accepted trades, radio on |
| --- | ---: | ---: | ---: | ---: | ---: |
| Freight Run | 1,000 | 1,000 | 0 | 29.30% | 5,801 |
| Soundings | 1,000 | 812 | 188 | 25.53% | 0 |
| Beacon Relay | 1,000 | 600 | 400 | 47.93% | 0 |
| Tidal Regatta | 1,000 | 1,000 | 0 | 39.20% | 0 |

An immediate objective finish meets the entire individual target. A round-cap
finish ranks the completed voyage by objective progress and then points.
Soundings and Beacon Relay let rivals split the finite mission fixtures, and
their cap rates quantify how often that happened in this sample.

All three residual models updated their weights from their initial values.
Every model matched the radio-on heuristic's paired win credit in all four
modes. The point difference was 0.00 percentage points and its paired
cluster interval was [0.00, 0.00] in every comparison. The strength gate
failed. The observations establish a null result for this implemented
residual model under protocol 1. They leave open whether a search policy,
better features, or a different objective would improve action selection.

Radio-on Freight Run produced 5,801 accepted trades across 1,000 games,
and the designated seat went from 29.10% to 29.30% fractional win credit.
This is an ablation of whole-table heuristic radio. The other three modes
settled zero trades in these games. The evidence cannot establish an
improvement from learned negotiation. The worst measured decision across
all arms was about 61 milliseconds including system scheduling.

The separate negative controls each invoke the real verifier. It rejected
all nine controls. The rehashed controls changed a scenario key, a saved
score, a public hold, a settled-quote retry, completion claims, event text,
source identity, and a missing file. An ordinary integrity test changed
file bytes without updating the manifest.

The release includes the raw game rows, training checkpoints, command
exits, resource measurements, and recomputed summary. Use the archived
binary with the matching source commit to reproduce the verifier's results.
