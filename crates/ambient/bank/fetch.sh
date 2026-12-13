#!/bin/sh
# Fetches the sources of our bank of sampled instruments, then builds it.
#
#   crates/ambient/bank/fetch.sh [RECIPE] [SOURCES_DIR] [OUT.sf2]
#
# The recipe says where each source is fetched from. A source already
# there is not fetched again; an archive is unpacked where it lands. This
# script checks nothing: the tool that builds the bank refuses any file
# that is not the one the recipe means, by its size and its SHA-256.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
recipe=${1:-"$here/recipe.txt"}
sources=${2:-target/ambient/bank-sources}
mkdir -p "$sources"

# Each source's file and url, as the recipe gives them, one pair a line.
awk '
    /^\[source / { file = ""; url = "" }
    $1 == "file" { sub(/^file[ \t]+/, ""); file = $0 }
    $1 == "url"  { url = $2 }
    file != "" && url != "" { print file "\t" url; file = ""; url = "" }
' "$recipe" | while IFS="$(printf '\t')" read -r file url; do
    if [ -f "$sources/$file" ]; then
        echo "have $file"
        continue
    fi
    archive=$sources/$(basename "$url")
    echo "fetching $url"
    curl --fail --location --progress-bar --output "$archive.part" "$url"
    mv "$archive.part" "$archive"
    case "$archive" in
        *.tar.xz | *.tar.gz | *.tgz | *.tar.bz2) tar -xf "$archive" -C "$sources" && rm "$archive" ;;
        *.zip) unzip -q -o "$archive" -d "$sources" && rm "$archive" ;;
    esac
    if [ ! -f "$sources/$file" ]; then
        echo "$url did not give $file: look in $sources for where it went" >&2
        exit 1
    fi
done

cargo run -p traceline-score --release --features soundfont --example bank -- \
    "$recipe" --sources "$sources" ${3:+--out "$3"}
