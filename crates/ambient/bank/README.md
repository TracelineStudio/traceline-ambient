# The downloadable SoundFont

The general SoundFont for Traceline Score is made from the pinned
MuseScore_General input and the instrument selection in `recipe.txt`.
It is not the upstream SoundFont and does not include the separate
piano made by `detailed.txt`. Neither the input nor the built bank
belongs in Git.

[`soundfont-v0.1.0.json`](soundfont-v0.1.0.json) pins the first package.
The recipe SHA-256 identifies the exact revision of the selection. The
versioned recipe retains the old name in its build example; use
`fetch.sh` to build it with the renamed package. The release tag
identifies the source commit with the builder and notice. The descriptor
gives the exact byte count and SHA-256 of both assets.
A client pins a descriptor for one version and bundles the notices for
offline credits. Downloading the bank is optional; the engine's own
sounds still work without it.

## Rebuild and check

From the root of the tagged source (or its merged commit before tagging):

```sh
crates/ambient/bank/fetch.sh crates/ambient/bank/recipe.txt \
    target/ambient/bank-sources target/ambient/traceline-ambient.sf2
```

The builder checks the input's exact size and SHA-256. It writes
`traceline-ambient.sf2` and `traceline-ambient.notices.txt`, then opens
the bank with the engine. The full upstream MIT notice and
acknowledgements are in the SF2's `INFO` comment and in the companion
file. The upstream text is kept beside the recipe with line endings
and trailing spaces normalised.

Build twice to separate output paths and compare the files. Use `wc -c`
and `shasum -a 256` on both assets, and `shasum -a 256` on `recipe.txt`;
check all results against the descriptor. To hear the bank with Chapel,
stage the [pinned score pack](../../../README.md#music-catalog) first:

```sh
cargo run -p traceline-score --release --features playback,soundfont \
    --example play -- --piece target/ambient/score-pack/pieces/chapel.txt \
    --soundfont target/ambient/traceline-ambient.sf2
```

## Publish and verify

1. After the packaging change merges and publication is approved, use
   the merged commit that produced the pinned bytes. Check that the tag
   does not already exist. Prepare a dedicated GitHub Release under the
   descriptor's tag, pointing to that commit, and keep it separate from
   app releases. Do not mark it as the latest release.
2. Before making the release public, attach and check the two files
   under the exact names in the descriptor. Never retarget the tag or
   replace an asset under it. Corrections use a new version, descriptor
   and tag; clients never fetch from a `latest` URL.
3. After publication, download each pinned URL to a fresh scratch file
   without credentials, using `curl -q --fail --location --proto '=https'`
   with `--proto-redir '=https' --output FILE URL`. Run `wc -c` and
   `shasum -a 256` on those downloaded bytes and compare both results
   to the descriptor. A release page or upload success does not prove
   the public asset works. Do not ship the client until the anonymous
   asset check passes.
