#!/usr/bin/env python3
"""Check source identity, independent replay, raw outcome coverage, and statistics."""
import argparse
from collections import defaultdict
import hashlib
import json
import math
from pathlib import Path
import statistics
import subprocess
import sys

from oracle import MODES, SemanticError, check_trace, require


def json_read(path):
    require(path.is_file() and path.stat().st_size < 12_000_000, "missing or oversized artifact " + path.name)
    return json.loads(path.read_text(), parse_constant=lambda value: reject_constant(value))


def reject_constant(value):
    raise SemanticError("nonfinite number: " + value)


def rows(path):
    require(path.is_file() and 0 < path.stat().st_size < 12_000_000, "missing or oversized records " + path.name)
    with path.open() as stream:
        for number, line in enumerate(stream, 1):
            try:
                yield json.loads(line, parse_constant=reject_constant)
            except ValueError as error:
                raise SemanticError(f"invalid record {path.name}:{number}: {error}") from error


def digest(path):
    with path.open("rb") as data:
        return hashlib.file_digest(data, "sha256").hexdigest()


def git(*arguments):
    return subprocess.check_output(["git", *arguments], stderr=subprocess.PIPE)


def trust(bundle, engine, expected):
    manifest = json_read(bundle / "MANIFEST.json")
    require(set(manifest) == {path.name for path in bundle.iterdir()} - {"MANIFEST.json"}, "manifest coverage differs from directory")
    for name, signature in manifest.items():
        path = bundle / name
        require(path.is_file() and not path.is_symlink() and path.stat().st_size < 12_000_000, "invalid artifact " + name)
        require(digest(path) == signature, "artifact hash mismatch: " + name)
    claimed = json_read(bundle / "SOURCE_INPUTS.json")
    commit = git("rev-parse", expected + "^{commit}").decode().strip()
    require(commit == claimed["commit"], "source commit differs from the trusted checkout")
    files = git("ls-tree", "-r", "--name-only", "-z", commit).decode().rstrip("\0").split("\0")
    require(set(files) == set(claimed["files"]), "source manifest does not cover the trusted tree")
    for file, signature in claimed["files"].items():
        require(hashlib.sha256(git("show", commit + ":" + file)).hexdigest() == signature, "verified source hash differs: " + file)
    require(engine.is_file() and digest(engine) == claimed["engine_sha256"], "native executable identity differs")
    return commit


def check_commands(bundle):
    commands = list(rows(bundle / "COMMANDS.jsonl"))
    labels = {"heuristic", "no-radio", "traces", "room", "learned-11", "learned-29", "learned-47",
              "train-11", "train-29", "train-47"}
    require({command["label"] for command in commands} == labels and len(commands) == len(labels)
            and all(command["exit"] == 0 and command["timeout"] is False and 0 < command["seconds"] < 605
                    for command in commands), "required execution is missing, failed or timed out")
    for seed in [11, 29, 47]:
        model = json_read(bundle / f"model-{seed}.json")
        require(model["format"] == 1 and model["seed"] == seed and 0 < model["updates"] <= model["examples"]
                and len(model["weights"]) == 15 and all(math.isfinite(value) and abs(value) <= 8 for value in model["weights"])
                and max(abs(value) for value in model["weights"]) > 0.04, "invalid or unchanged trained parameters")
    for name in ("DATASETS", "RESOURCE", "ENVIRONMENT"):
        json_read(bundle / (name + ".json"))


def traces(bundle, engine):
    games = list(rows(bundle / "traces.ndjson"))
    require(len(games) == 20, "trace panel does not cover 20 games")
    for index, trace in enumerate(games):
        state, outcome = check_trace(trace), trace["outcome"]
        require((state["mode"], len(state["players"]), state["seed"]) ==
                (list(MODES)[index % 4], 2 + index // 4, 104000 + index), "trace panel identity differs from its frozen selection")
        require(outcome["winners"] == state["winners"] and outcome["actions"] == len(trace["journal"])
                and outcome["scores"] == [player["score"] for player in state["players"]]
                and outcome["progress"] == [player["progress"] for player in state["players"]], "trace outcome disagrees with replay")
    room = json_read(bundle / "room.json")
    state = check_trace(room["trace"])
    checks = room["route_checks"]
    require(len(checks) > 30 and all(check["expected"] == check["actual"] for check in checks)
            and {403, 409, 422}.issubset({check["actual"] for check in checks}), "required room routes were not exercised")
    require(len(state["players"]) == 6 and any(trade["disposition"] == "accepted" for trade in state["trade_history"])
            and sum(tile["surveyed_by"] is not None for tile in state["tiles"]) > 0, "mixed-room evidence lacks a settled trade or a survey")
    games.append(room["trace"])
    probes = [{"op": "replay", "genesis": trace["genesis"], "journal": trace["journal"],
               "at": len(trace["journal"])} for trace in games]
    result = subprocess.run([engine.resolve(), "worker"], input="".join(json.dumps(probe) + "\n" for probe in probes),
                            capture_output=True, text=True, timeout=40, check=True)
    work = result.stdout.splitlines()
    require(len(work) == len(games), "native replay returned the wrong number of probes")
    for response, trace in zip(work, games):
        decoded = json.loads(response)
        require(decoded["ok"] and decoded.get("value") == trace["public"], "bound native replay differs from its public frame")
    return len(games)


def validate_arm(path, planned, name):
    result = []
    learned = name.startswith("learned")
    for index, data in enumerate(rows(path)):
        mode = list(MODES)[index % 4]
        seats = 2 + (index // 4) % 5
        seat = (index // 20 + index % 4) % seats
        progress_target, score_target, season = MODES[mode]
        require(data["format"] == 1 and data["mode"] == mode and data["seed"] == 104000 + index and data["seats"] == seats
                and data["candidate"] == (seat if learned else None), "arena record shifts the frozen comparison identities")
        require(type(data["actions"]) is int and 1 <= data["actions"] <= 4096
                and 1 <= data["rounds"] <= season and 0 <= data["max_decision_us"] <= 4_000_000
                and 0 <= data["trades"] <= data["actions"], "arena row violates bounds")
        require(name != "no-radio" or data["trades"] == 0, "no-radio arm completed a trade")
        scores, progress = data["scores"], data["progress"]
        require(len(scores) == len(progress) == seats and all(type(value) is int and 0 <= value <= 100 for value in scores + progress),
                "arena score dimension or range is invalid")
        qualifying = [index for index, values in enumerate(zip(progress, scores))
                      if values[0] >= progress_target and values[1] >= score_target]
        if mode == "freight":
            require(all(score == 2 * step for score, step in zip(scores, progress)), "freight scores do not derive from deliveries")
        if mode == "regatta":
            require(all(score >= 3 * step and step <= 4 for score, step in zip(scores, progress)), "regatta scores do not derive from buoy standings")
        qualified = bool(qualifying)
        require(qualified == data["objective_reached"], "arena objective flag disagrees with the standings")
        if not qualified:
            require(data["rounds"] == season, "arena claims a completed game before its round cap or objective")
            ranks = list(zip(progress, scores))
            qualifying = [index for index, values in enumerate(ranks) if values == max(ranks)]
        else:
            require(len(qualifying) == 1, "multiple instant winners in a single transition")
        require(qualifying == data["winners"], "arena winners do not follow the published finish rule")
        result.append((data, (1 / len(qualifying) if seat in qualifying else 0.0)))
    require(len(result) == planned, name + " has incomplete useful work")
    return result


def difference(base, trial):
    groups = defaultdict(list)
    for ((data, actual), (_, original)) in zip(trial, base):
        groups[(data["mode"], (data["seed"] - 104000) // 20)].append(actual - original)
    report = {}
    for mode in MODES:
        means = [statistics.mean(values) for (key, _), values in groups.items() if key == mode]
        mean = statistics.mean(means)
        spread = 1.96 * statistics.stdev(means) / math.sqrt(len(means))
        report[mode] = dict(delta=round(mean, 6), interval_95=[round(mean - spread, 6), round(mean + spread, 6)],
                            clears_margin=mean >= 0.02 and mean - spread > 0)
    return report


def summaries(arms):
    output = {}
    for label, records in arms.items():
        by_mode = {}
        for mode in MODES:
            group = [(data, credit) for data, credit in records if data["mode"] == mode]
            seats = {
                str(count): round(statistics.mean(credit for data, credit in group if data["seats"] == count), 6)
                for count in range(2, 7)
            }
            by_mode[mode] = {
                "games": len(group), "objective": sum(int(data["objective_reached"]) for data, _ in group),
                "wins": round(statistics.mean(credit for _, credit in group), 6),
                "by_table_size": seats, "trades": sum(data["trades"] for data, _ in group),
                "median_table_high_score": statistics.median(max(data["scores"]) for data, _ in group),
                "max_decision_us": max(data["max_decision_us"] for data, _ in group),
            }
        output[label] = by_mode
    return output


def verify(bundle, engine, expected):
    commit = trust(bundle, engine, expected)
    run = json_read(bundle / "ACCEPTANCE.json")
    require(run["profile"] in {"full", "diagnostic"} and not run["execution_failed"], "unknown profile or failed execution")
    planned = 4000 if run["profile"] == "full" else 40
    require(run["games_requested"] == planned * 5 and not run["full_release_acceptance"], "evidence overstates its declared scope")
    check_commands(bundle)
    replays = traces(bundle, engine)
    arms = {name: validate_arm(bundle / (name + ".ndjson"), planned, name)
            for name in ["no-radio", "heuristic", "learned-11", "learned-29", "learned-47"]}
    contrasts = {label: difference(arms["heuristic"], arms[label]) for label in arms if label.startswith("learned")}
    return {"commit": commit, "profile": run["profile"], "completed_games": planned * len(arms),
            "independent_replays": replays, "summary": summaries(arms), "strength": contrasts,
            "strength_gate": planned == 4000 and all(row["clears_margin"] for modes in contrasts.values() for row in modes.values())}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("path", type=Path)
    parser.add_argument("--engine", required=True, type=Path)
    parser.add_argument("--expected-commit", default="HEAD")
    args = parser.parse_args()
    try:
        print(json.dumps(verify(args.path, args.engine, args.expected_commit), indent=2))
    except (SemanticError, KeyError, TypeError, ValueError, OSError, subprocess.SubprocessError) as error:
        print("Evidence rejected: " + str(error), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
