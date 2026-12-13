#!/usr/bin/env python3
"""Export the bolder playback artwork without changing the app icon."""

import argparse
from pathlib import Path
import subprocess
import tempfile
import xml.etree.ElementTree as ET


artwork = Path(__file__).resolve().parent
asset = artwork.parent / "Player/Assets.xcassets/NowPlayingArtwork.imageset"
profile = "/System/Library/ColorSync/Profiles/sRGB Profile.icc"
svg = "http://www.w3.org/2000/svg"


def bold_long_loop():
    ET.register_namespace("", svg)
    root = ET.parse(artwork / "long-loop.svg").getroot()
    root.set("class", "light")
    mark = ET.Element(f"{{{svg}}}g", transform="translate(-113 -113) scale(1.22)")
    for element in list(root):
        role = element.get("class")
        if role == "groove":
            root.remove(element)
            continue
        if role == "loop":
            element.set("stroke-width", "71")
        elif role == "station":
            element.set("r", "61")
            element.set("stroke-width", "53")
        elif role == "play":
            element.set("d", "M431 407L635 512L431 617Z")
            element.set("stroke-width", "23")
        else:
            continue
        root.remove(element)
        mark.append(element)
    root.append(mark)
    return ET.tostring(root, encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=asset / "LongLoop-bold.png")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        png = Path(work) / "LongLoop-bold.png"
        subprocess.run(["rsvg-convert", "-o", png], input=bold_long_loop(), check=True)
        subprocess.run(["sips", "--embedProfile", profile, png], check=True)
        args.output.write_bytes(png.read_bytes())


if __name__ == "__main__":
    main()
