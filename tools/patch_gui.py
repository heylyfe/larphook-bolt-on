"""Build the twelve new parts before the page is made.

models.yml runs this file after the uploaded files are unpacked and before the
icon sheet and the pages are built, so the new .glb files are there in time. The
workflow deletes the file again before it commits.
"""

import pathlib
import subprocess
import sys

root = pathlib.Path(__file__).resolve().parents[1]
subprocess.run(
    [sys.executable, str(root / "tools" / "bolt-on-models" / "build_parts.py")],
    check=True,
    cwd=root,
)
