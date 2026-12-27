"""Create a deterministic offline source archive for the abstract graph study."""

import argparse
import gzip
import io
from pathlib import Path
import tarfile


FILES = (
    "docs/HEX_INDEPENDENCE_STUDY.md",
    "src/hex_independence.rs",
    "study/hex_orbits.rs",
)


def package(destination: Path) -> None:
    root = Path(__file__).resolve().parents[1]
    with destination.open("wb") as raw:
        with gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=0) as compressed:
            with tarfile.open(fileobj=compressed, mode="w", format=tarfile.USTAR_FORMAT) as archive:
                for name in FILES:
                    data = (root / name).read_bytes()
                    record = tarfile.TarInfo(name)
                    record.size = len(data)
                    record.mode = 0o644
                    record.mtime = 0
                    archive.addfile(record, io.BytesIO(data))


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("destination", type=Path)
    package(parser.parse_args().destination)


if __name__ == "__main__":
    main()
