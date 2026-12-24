#!/usr/bin/env python3
"""Pack the clean source, original executable, reproducible history and evidence."""
import argparse
from copy import copy
from hashlib import file_digest, sha256
from io import BytesIO
import json
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
from zipfile import ZIP_DEFLATED, ZipFile

ROOT = Path(__file__).resolve().parents[1]


def run(*args):
    return subprocess.check_output(args, cwd=ROOT)


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def web_artifacts(root):
    """Match the TypeScript outputs and the static files copied by make web."""
    if (root / "web").is_symlink() or (root / "dist").is_symlink():
        raise ValueError("symlinked web source or distribution directory")
    scripts = [path.stem + ".js" for path in (root / "web").glob("*.ts")
               if not path.name.endswith(".d.ts")]
    names = sorted([*scripts, "index.html", "mark.svg", "style.css"])
    paths = [root / "dist" / name for name in names]
    for path in paths:
        if path.is_symlink():
            raise ValueError(f"symlinked compiled web asset: {path.name}")
        if not path.is_file():
            raise ValueError(f"missing compiled web asset: {path.name}")
    return paths


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    args = parser.parse_args()
    output = args.output.resolve()
    evidence = args.evidence.resolve()
    if run("git", "status", "--porcelain").strip():
        parser.error("release source must have a clean working tree")
    if not (evidence / "SOURCE_INPUTS.json").is_file():
        parser.error("provide EVIDENCE with a complete source-bound run")
    source = json.loads((evidence / "SOURCE_INPUTS.json").read_text())
    commit = source["commit"]
    source_commit = run("git", "rev-parse", "HEAD").decode().strip()
    if commit != source_commit:
        parser.error("evidence commit does not match the source commit being packaged")
    try:
        assets = web_artifacts(ROOT)
    except ValueError as error:
        parser.error(str(error))
    engine = ROOT / "target/release/hex-harbor"
    report = run(sys.executable, "tools/verify.py", str(evidence), "--engine", str(engine),
                 "--expected-commit", commit)
    metadata = json.loads(run("cargo", "metadata", "--locked", "--offline", "--format-version", "1"))
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="hex-harbor-release-", dir=output.parent) as directory:
        temporary = Path(directory)
        history = temporary / "history.bundle"
        subprocess.run(["git", "bundle", "create", history, "HEAD"], cwd=ROOT, check=True, capture_output=True)
        subprocess.run(["git", "bundle", "verify", history], cwd=ROOT, check=True, capture_output=True)
        archive = temporary / output.name
        prefix = "hex-harbor/"
        tracked = run("git", "archive", "--format=zip", "HEAD")
        with ZipFile(BytesIO(tracked)) as source_zip, ZipFile(archive, "w", ZIP_DEFLATED, compresslevel=7) as package:
            for entry in source_zip.infolist():
                if entry.is_dir():
                    continue
                member = copy(entry)
                member.filename = prefix + entry.filename
                package.writestr(member, source_zip.read(entry), ZIP_DEFLATED)
            package.write(history, prefix + "history.bundle")
            portable = ROOT / "preview/target/HexHarbor-Play.html"
            if portable.is_file():
                package.write(portable, prefix + "HexHarbor-Play.html")
            package.write(engine, prefix + "target/release/hex-harbor")
            for path in assets:
                package.write(path, prefix + "dist/" + path.name)
            for path in sorted(evidence.iterdir()):
                package.write(path, prefix + "evidence/" + evidence.name + "/" + path.name)
            package.writestr(prefix + "evidence/ARENA_REPORT.json", report)
            negative = ROOT / ".agent-local/negative-controls.jsonl"
            if negative.is_file():
                package.write(negative, prefix + "evidence/NEGATIVE_CONTROLS.jsonl")
            for dependency in metadata["packages"]:
                if not dependency["source"]:
                    continue
                source_directory = Path(dependency["manifest_path"]).parent
                label = dependency["name"] + "-" + dependency["version"]
                licenses = sorted(path for path in source_directory.iterdir() if path.name.startswith(("LICENSE", "COPYING", "UNLICENSE")))
                if not licenses:
                    raise SystemExit("No license files located for " + label)
                package.writestr(prefix + "third-party/" + label + "/metadata.txt", dependency["license"] + "\n")
                for license_path in licenses:
                    package.write(license_path, prefix + "third-party/" + label + "/" + license_path.name)
            package.writestr(prefix + "RELEASE.json", json.dumps({
                "version": "0.1.0",
                "source_commit": source_commit,
                "arena_commit": commit, "arena_run": evidence.name, "engine_sha256": digest(engine),
                "engine_platform": platform.system(), "engine_architecture": platform.machine(),
                "github_publication": "verify hosted tree against source_commit", "full_acceptance": False,
            }, indent=2) + "\n")
        with ZipFile(archive) as package:
            if package.testzip() is not None:
                raise SystemExit("ZIP integrity verification failed.")
            if sha256(package.read(prefix + "target/release/hex-harbor")).hexdigest() != source["engine_sha256"]:
                raise SystemExit("Packaged executable does not match the evaluated executable.")
        archive.replace(output)
    print(output)
    print("SHA-256 " + digest(output))


if __name__ == "__main__":
    main()
