#!/usr/bin/env python3
from pathlib import Path
import re
import xml.etree.ElementTree as ET

paths = [Path("README.md"), *Path("docs").rglob("*.md")]
for path in paths:
    content = path.read_text()
    if "—" in content:
        raise SystemExit("Found a disallowed punctuation mark in " + str(path))
    for link in re.findall(r"\]\(([^\s)]+)", content):
        if ":" not in link and not (path.parent / link.split("#")[0]).exists():
            raise SystemExit(f"Broken relative link in {path}: {link}")
graphs = list(Path("docs/diagrams").glob("*.dot"))
if len(graphs) != 12:
    raise SystemExit("Expected 12 architecture diagram sources.")
for graph in graphs:
    root = ET.parse(graph.with_suffix(".svg")).getroot()
    if not root.tag.endswith("}svg") or len(list(root.iter())) < 10:
        raise SystemExit("Invalid rendered diagram " + str(graph))
print(f"Checked {len(paths)} Markdown documents and {len(graphs)} rendered diagrams.")
