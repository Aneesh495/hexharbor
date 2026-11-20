#!/usr/bin/env python3
"""Attack a bounded copy of an evidence bundle and exercise the real verifier."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def read(path):
    return json.loads(path.read_text())


def rewrite(path, value):
    path.write_text(json.dumps(value) + "\n")


def resign(directory):
    files = {path.name: hashlib.sha256(path.read_bytes()).hexdigest()
             for path in directory.iterdir() if path.name != "MANIFEST.json"}
    rewrite(directory / "MANIFEST.json", files)


def patch_traces(path, change):
    traces = [json.loads(line) for line in path.read_text().splitlines()]
    change(traces[0])
    path.write_text("".join(json.dumps(trace) + "\n" for trace in traces))


def double_spend(room):
    index = next(index for index, command in enumerate(room["trace"]["journal"])
                 if command["action"]["type"] == "accept")
    journal = room["trace"]["journal"]
    journal.insert(index + 1, journal[index])


def forged_events(trace):
    trace["final_state"]["events"][0]["message"] = "This never happened."
    trace["public"]["events"][0]["message"] = "This never happened."


def alter_json(path, change):
    value = read(path)
    change(value)
    rewrite(path, value)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("evidence", type=Path)
    parser.add_argument("--commit", default="HEAD")
    parser.add_argument("--engine", default=Path("target/release/hex-harbor"), type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    controls = [
        ("illegal-combination", "unsupported scenario", True,
         lambda root: patch_traces(root / "traces.ndjson", lambda game: game["genesis"].update(mode="regatta+soundings"))),
        ("forged-score", "saved final state or score", True,
         lambda root: patch_traces(root / "traces.ndjson", lambda game: game["final_state"]["players"][0].update(score=99))),
        ("hidden-hand", "hidden hand", True,
         lambda root: patch_traces(root / "traces.ndjson", lambda game: game["public"]["players"][1].update(cargo=[0, 0, 1]))),
        ("double-spent-trade", "already closed offer", True,
         lambda root: alter_json(root / "room.json", double_spend)),
        ("fake-completion", "forged completion", True,
         lambda root: patch_traces(root / "traces.ndjson", lambda game: game.update(journal=game["journal"][:1]))),
        ("failed-native-replay", "bound native replay differs", True,
         lambda root: patch_traces(root / "traces.ndjson", forged_events)),
        ("source-mismatch", "source commit differs", True,
         lambda root: alter_json(root / "SOURCE_INPUTS.json", lambda value: value.update(commit="0" * 40))),
        ("artifact-corruption", "artifact hash mismatch", False,
         lambda root: (root / "heuristic.ndjson").write_text("{")),
        ("missing-artifact", "missing or oversized records", True,
         lambda root: (root / "learned-29.ndjson").unlink()),
    ]
    results = []
    for name, expected, hashes, change in controls:
        with tempfile.TemporaryDirectory(prefix="verify-" + name + "-", dir=".agent-local") as scratch:
            bundle = Path(scratch) / "evidence"
            shutil.copytree(args.evidence, bundle)
            change(bundle)
            if hashes:
                resign(bundle)
            command = [sys.executable, "tools/verify.py", str(bundle), "--engine", str(args.engine),
                       "--expected-commit", args.commit]
            result = subprocess.run(command, capture_output=True, text=True, timeout=60, check=False)
            stderr = result.stderr.strip()
            results.append({"control": name, "command": command, "exit": result.returncode, "reason": stderr,
                            "expected_fragment": expected, "passed": result.returncode != 0 and expected in stderr})
    args.output.write_text("".join(json.dumps(row) + "\n" for row in results))
    print(f"{sum(result['passed'] for result in results)}/{len(results)} invalid bundles rejected for the expected reason.")
    return int(not all(result["passed"] for result in results))


if __name__ == "__main__":
    raise SystemExit(main())
