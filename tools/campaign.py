#!/usr/bin/env python3
"""Execute protocol 1 and preserve per-game outcomes and provenance."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import os
import platform
import re
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
ENGINE = ROOT / "target/release/hex-harbor"
IDENTITY = (11, 29, 47)


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def digest(path):
    with path.open("rb") as stream:
        return __import__("hashlib").file_digest(stream, "sha256").hexdigest()


def write(path, value):
    path.write_text(json.dumps(value, indent=2, sort_keys=True) + "\n")


def source_inputs():
    paths = git("ls-files", "-z").rstrip("\0").split("\0")
    return {path: digest(ROOT / path) for path in paths if path}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--run-id", required=True)
    parser.add_argument("--profile", choices=("diagnostic", "full"), required=True)
    parser.add_argument("--acceptance", action="store_true")
    args = parser.parse_args()
    if not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_.-]{2,63}", args.run_id):
        parser.error("supply a new RUN_ID of 3 to 64 letters, numbers, dots, underscores or hyphens")
    if args.acceptance and args.profile != "full":
        parser.error("acceptance requires PROFILE=full")
    if git("status", "--porcelain"):
        parser.error("commit all source changes before running the campaign")
    if shutil.disk_usage(ROOT).free < 256_000_000:
        parser.error("less than 256 MB available for bounded artifacts")
    games, training = (4_000, 120) if args.profile == "full" else (40, 12)
    bundle = ROOT / "evidence" / args.run_id
    bundle.mkdir(parents=True, exist_ok=False)
    initial = time.time()
    stats = os.statvfs(ROOT)
    write(bundle / "SOURCE_INPUTS.json", {"commit": git("rev-parse", "HEAD"), "files": source_inputs(),
                                           "engine_sha256": digest(ENGINE)})
    write(bundle / "DATASETS.json", {"source": "original synthetic self-play", "evaluation_start": 104000,
                                       "games_per_arm": games, "fit_games_per_seed": training, "initializations": IDENTITY})
    write(bundle / "ENVIRONMENT.json", {"platform": platform.platform(), "machine": platform.machine(),
                                           "logical_cpu": os.cpu_count(),
                                           "rustc": subprocess.check_output(["rustc", "-V"], text=True).strip(),
                                           "node": subprocess.check_output(["node", "-v"], text=True).strip(),
                                           "python": sys.version, "free_bytes": stats.f_bavail * stats.f_frsize})
    commands = []

    def run(label, arguments, env=None):
        started = time.monotonic()
        destination = bundle / (label + ".log")
        timeout = False
        with destination.open("wb") as log:
            try:
                result = subprocess.run(arguments, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT,
                                        env=env, timeout=600, check=False).returncode
            except subprocess.TimeoutExpired:
                timeout = True
                result = 124
        commands.append({"label": label, "args": [str(arg).replace(str(ROOT) + "/", "") for arg in arguments],
                         "exit": result, "seconds": round(time.monotonic() - started, 6), "timeout": timeout})
        return result

    with ThreadPoolExecutor(max_workers=3) as executor:
        fit = {seed: executor.submit(run, "train-" + str(seed),
                    [ENGINE, "train", str(training), str(seed), bundle / f"model-{seed}.json"]) for seed in IDENTITY}
        if any(future.result() for future in fit.values()):
            failed = True
        else:
            failed = False
            arms = [("no-radio", "-", "off"), ("heuristic", "-", "on")] + [
                (f"learned-{seed}", bundle / f"model-{seed}.json", "on") for seed in IDENTITY]
            tasks = [executor.submit(run, arm, [ENGINE, "simulate", str(games), "104000", model, radio,
                                                bundle / (arm + ".ndjson")]) for arm, model, radio in arms]
            tasks.append(executor.submit(run, "traces", [ENGINE, "traces", "20", "104000", bundle / "traces.ndjson"]))
            tasks.append(executor.submit(run, "room", ["node", "--test", "tests/rooms.test.mjs"],
                                         {**os.environ, "HARBOR_ROOM_EVIDENCE": str(bundle / "room.json")}))
            failed = any(future.result() for future in tasks)
    (bundle / "COMMANDS.jsonl").write_text("".join(json.dumps(item) + "\n" for item in sorted(commands, key=lambda item: item["label"])))
    write(bundle / "RESOURCE.json", {"wall_seconds": time.time() - initial,
                                      "artifact_bytes_before_manifest": sum(path.stat().st_size for path in bundle.iterdir()),
                                      "project_limit_bytes": 5_000_000_000, "concurrency": 3})
    write(bundle / "ACCEPTANCE.json", {"format": 1, "profile": args.profile, "games_requested": games * 5,
                                       "scope": "original game arena", "execution_failed": failed,
                                       "remote_source_verified": False, "full_release_acceptance": False})
    write(bundle / "MANIFEST.json", {path.name: digest(path) for path in sorted(bundle.iterdir())})
    print(bundle.relative_to(ROOT))
    if failed:
        return 1
    result = subprocess.run([sys.executable, "tools/verify.py", bundle, "--engine", ENGINE], cwd=ROOT, check=False)
    if args.acceptance:
        print("Release acceptance remains open because remote source parity and the graphical browser walkthrough are unverified.")
        return 1
    return result.returncode


if __name__ == "__main__":
    raise SystemExit(main())
