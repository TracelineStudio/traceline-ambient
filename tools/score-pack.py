#!/usr/bin/env python3
"""Verify the pinned catalog and materialize it for tools or app packaging."""

import argparse
import hashlib
from io import BytesIO
from pathlib import Path
import shutil
import tempfile
from urllib.request import urlopen
from zipfile import ZipFile

REVISION = "c3cc3eac0d56b634d95b11770dda4d815e846df8"
SHA256 = "23be055cb3e4c9be543b4c719d83a6c4927a8515d00358d830e675174879c9df"
URL = ("https://raw.githubusercontent.com/TracelineStudio/traceline-score-music/"
       f"{REVISION}/score-packs/v1/score-pack.zip")
ROOT = Path(__file__).resolve().parents[1]
DEFAULT_OUTPUT = ROOT / "target/ambient/score-pack"
MARKER = ".score-pack"
IOS_PLAYLISTS = {f"playlists/{name}.txt" for name in ("nebula", "solstice", "blazing-rides")}


def verified(cache):
    cached = cache.is_file()
    if cached:
        data = cache.read_bytes()
    else:
        with urlopen(URL, timeout=60) as response:
            data = response.read()
    if hashlib.sha256(data).hexdigest() != SHA256:
        raise ValueError(f"score pack SHA-256 mismatch; remove {cache} before retrying")
    if not cached:
        cache.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile(dir=cache.parent, delete=False) as file:
            temp = Path(file.name)
            try:
                file.write(data)
                file.close()
                temp.replace(cache)
            finally:
                temp.unlink(missing_ok=True)
    return ZipFile(BytesIO(data))


def stage(pack, output, layout):
    if output.is_symlink() or (output.exists() and not (output / MARKER).is_file()):
        raise ValueError(f"refusing to replace {output}; choose a dedicated score pack directory")
    with tempfile.TemporaryDirectory(dir=output.parent) as temp:
        tree = Path(temp) / "catalog"
        tree.mkdir()
        (tree / MARKER).write_text(f"{REVISION}\n", encoding="ascii")
        for name in ("CREDITS.md", "LICENSE"):
            destination = name if layout == "full" else f"MusicCredits/{name}"
            path = tree / destination
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(pack.read(name))
        if layout == "android":
            (tree / "attic.txt").write_bytes(pack.read("pieces/attic.txt"))
        else:
            names = set(pack.namelist()) - {"LICENSE", "CREDITS.md"}
            if layout == "ios":
                if not IOS_PLAYLISTS <= names:
                    raise ValueError("score pack lacks an iOS playlist")
                names = IOS_PLAYLISTS | {name for name in names if name.startswith("pieces/")}
            pack.extractall(tree, sorted(names))
        # Replace the dedicated output so obsolete resources cannot ship.
        if output.exists():
            shutil.rmtree(output)
        tree.replace(output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--layout", choices=("full", "ios", "android"), default="full")
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT,
                        help="dedicated output directory; its contents are replaced")
    parser.add_argument("--cache", type=Path,
                        default=DEFAULT_OUTPUT.parent / f"score-pack-{REVISION}.zip",
                        help="verified archive cache; an existing archive is checked again")
    args = parser.parse_args()
    output = args.output.absolute()
    try:
        with verified(args.cache) as pack:
            output.parent.mkdir(parents=True, exist_ok=True)
            stage(pack, output, args.layout)
    except (OSError, ValueError) as error:
        parser.exit(1, f"score pack: {error}\n")
    print(f"Verified catalog {REVISION}; staged {args.layout} score pack at {output}")


if __name__ == "__main__":
    main()
