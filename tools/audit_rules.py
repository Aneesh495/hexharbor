#!/usr/bin/env python3
"""Reconcile the authored rules registry with native mode initialization."""
import json
from pathlib import Path
import subprocess

from oracle import MODES, initial, require

registry = json.loads(Path("docs/rules.json").read_text())
require(registry["rules"] == 1 and registry["player_counts"] == [2, 3, 4, 5, 6], "invalid rules registry")
require(set(registry["profiles"]) == set(MODES) and not registry["compose_modes"], "mode composition registry differs")
requests = [(mode, seats, {"op": "new", "mode": mode, "seed": 104000 + index * 13 + seats,
                            "names": [f"Captain {seat}" for seat in range(seats)]})
            for index, mode in enumerate(MODES) for seats in registry["player_counts"]]
requests.append((None, None, {"op": "new", "mode": "soundings+regatta", "seed": 73, "names": ["A", "B"]}))
result = subprocess.run(["target/release/hex-harbor", "worker"],
                        input="".join(json.dumps(request) + "\n" for _, _, request in requests), text=True,
                        capture_output=True, check=True, timeout=20)
responses = [json.loads(line) for line in result.stdout.splitlines()]
require(len(responses) == len(requests), "incorrect number of native mode responses")
for (mode, seats, _), response in zip(requests, responses):
    if mode is None:
        require(not response["ok"], "engine accepted a scenario combination")
        continue
    require(response["ok"], f"unsupported mode and seat axis: {mode}/{seats}")
    state = initial(response["value"])
    profile = registry["profiles"][mode]
    require(len(state["players"]) == seats and profile["limit"] == MODES[mode][2]
            and sum(tile["fog"] for tile in state["tiles"]) == profile["fog"]
            and sum(tile["marker"] is not None for tile in state["tiles"]) == profile["markers"],
            f"matrix does not match initialized mode and playing area: {mode}/{seats}")
print("20 original mode and player-count combinations agree with the independent registry. Composition was rejected.")
