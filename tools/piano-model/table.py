"""Writes the piano down as the table the engine plays from.

    python3 tools/piano-model/table.py

After `laws.py` and `deep.py`. The piano written down is `q-laws-still`,
the sketch kept by ear over the others played from the laws. For each of the 88
keys the table holds each partial as that sketch plays it at a medium
strength, as one tone or two, and how its level answers to the strength:
all a note needs to be played without working anything out. It is
written to `target/ambient/piano-model/piano.txt`, which `play` and
`render` take with `--piano`.

Another sketch can be heard in a piece too, without taking the place of
the one that is kept: the one kept before it, to hear the two again, or
one that is not kept yet.

    python3 tools/piano-model/table.py l

writes `l-laws-top` to `piano-l.txt` beside it, `n` writes
`n-laws-forte` to `piano-n.txt`, `m` writes
`m-laws-blow` to `piano-m.txt`, `k` writes `k-laws-struck` to
`piano-k.txt` and `i` writes `i-laws-hammer` to `piano-i.txt`.

A table holds the level of a partial as a slope and a bend in the
strength, which is what the hammer's law comes to between a soft blow
and a firm one. A partial a string tells for itself, strength by
strength, goes up by steps that are not a curve: its slope and its bend
are those that come nearest to it at the strengths a piece plays most.

The laws hold the piano in some twenty-two hundred numbers; the table is
those laws read out key by key, and is some ten times as long.

Two things are set as the bank sets them, so that the two pianos can be
heard one against the other in the same piece: each key is tuned as the
SoundFont tunes its recording, and a note let go falls as fast as the
SoundFont lets it fall.

The piano is written down with its two sides, as the files `piano.py`
names `two-sides` play it. The tones are those of the left side. The right side is the same
tones, since a microphone does not change how a string rings: each is
written with how much louder it is on the right and by what share of a
turn it is ahead there, and the blow with how much louder it is on the
right and how much of it the two sides share. See `sides.py`.

Three things differ from the sketch, and the last lines printed say by
how much. Partials too far under the loudest of their key to be heard
are left out. A firmer note falls a little faster by one number for all
its tones, where the sketch works the fall out again at each strength.
And the hammer's blow is the engine's own noise, as loud in each band.

From `m` on, a high string's blow is its own: under such a key the table
has a line for each band of the blow the string tells, saying how much
louder it is there than the blow of the whole keyboard and how fast it
falls. See `fit_blows` in `laws.py`.

From `n` on, the table says what a blow harder than the firmest adds:
after each partial, how many dB louder a step of strength above it makes
that partial, and in a line of its own for each band of the blow, the
same. Up to the firm blow it is the table of `m`, number for number. A
partial too faint to be kept at the firm blow is not brought in for the
hard ones. See `fit_hard` in `laws.py`.

`o` is `n` but for the strings under A2, whose partials above the first
few are told as those of the strings above them are since `k`. `p` is
`o` with each group of those partials moved by what the recording holds
in its span: see `deep.py`. `q` is `p` with the two tones of a partial
set apart only where its string was measured to beat: see `fit_beats` in
`laws.py`.
"""

import math
import os
import sys
from multiprocessing import Pool

import numpy as np

from card import PHRASE
from knock import EDGES
from measure import SOURCE, WORK, key_of
from laws import hats
from piano import LAWS, RATE, fall_partials, play, recorded_key, tones_of, with_sides
from sf2 import SoundFont

# The sketches a table can be written from: the one kept by ear, which
# is written when none is named, the one kept before it, and those
# proposed since.
SKETCHES = {
    "i": "i-laws-hammer",
    "k": "k-laws-struck",
    "l": "l-laws-top",
    "m": "m-laws-blow",
    "n": "n-laws-forte",
    "o": "o-laws-low",
    "p": "p-laws-deep",
    "q": "q-laws-still",
}
KEPT = "q"
SKETCH = sys.argv[1] if len(sys.argv) > 1 else KEPT
OUT = os.path.join(WORK, "piano.txt" if SKETCH == KEPT else "piano-%s.txt" % SKETCH)
# The strength the tones are told at, a step of strength as the laws
# count it, and the firmest blow that was measured.
MEDIUM = 48
STEP = 24
FIRMEST = 76
# The strengths a slope and a bend are set to come nearest at, for a
# partial whose level goes up by steps: those it was recorded at, less
# the softest.
NEAREST = (30, 40, 60, 76)
# A partial this far under the loudest of its key, at the firmest blow,
# is left out: it is not heard under the others.
KEEP = 70.0
# The player of a SoundFont lets a note fall by this many dB over the
# time the SoundFont gives for letting it go.
LET_GO = 20 * 9.226 / math.log(10)


def as_the_bank(font):
    """For each key, how the bank's own piano is set: by how many cents
    the SoundFont moves its recording, and how long it takes to let a
    note go. The left side's, which is the side that was measured."""
    by_key = {}
    for zone in font.zones:
        if zone.get("pan", 0) >= 0:
            continue
        low, high = zone["keys"]
        for key in range(low, high + 1):
            cents = zone.get("fine", 0) + 100 * zone.get("coarse", 0)
            by_key[key] = (cents, 2 ** (zone.get("release", -12000) / 1200))
    return by_key


def firmer():
    """By how many dB/s every tone falls faster for a step of strength:
    the one pace that comes nearest to what the law of falls adds at
    each of its moments."""
    falls = LAWS["faint"]["falls"]
    moments = np.array([law["after"] for law in falls])
    added = np.array([law["law"][-1] for law in falls])
    return float(np.sum(moments * added) / np.sum(moments**2))


def sketched(key, strength):
    """The partials of a key as the sketch being written plays them."""
    return fall_partials(
        key,
        strength,
        True,
        hammer=True,
        struck=SKETCH in ("k", "l", "m", "n", "o", "p", "q"),
        top=SKETCH in ("l", "m", "n", "o", "p", "q"),
        low=SKETCH in ("o", "p", "q"),
        deeper=SKETCH in ("p", "q"),
        still=SKETCH == "q",
    )


def harder(key, n):
    """How many dB a step of strength above the firm blow adds to a
    partial of a key, in the sketch being written: nothing before `n`."""
    if SKETCH not in ("n", "o", "p", "q"):
        return 0.0
    hard = LAWS["hard"]
    at = np.log2(hard["partials"])
    curve = np.array(hard["louder"][hard["keys"].index(recorded_key(key))])
    return float((hats(np.clip(np.array([math.log2(n)]), at[0], at[-1]), at) @ curve)[0])


def own_blow(key):
    """The bands of the blow a key has as its own, in the sketch being
    written: for each, where it starts in hertz, how much louder it is
    than the blow of the whole keyboard in dB, and how fast it falls in
    dB/s. None before `m`, and none for a key under those that tell
    theirs."""
    told = LAWS["blows"]
    if SKETCH not in ("m", "n", "o", "p", "q") or recorded_key(key) < told["from"]:
        return []
    string = told["keys"].index(recorded_key(key))
    return [
        (band["from"], louder, falls)
        for band, louder, falls in zip(LAWS["knock"], told["level"][string], told["falls"][string])
        if falls is not None
    ]


def one_key(key):
    """The partials of a key as the table holds them: those of the
    sketch at the medium strength, each with how its level bends with
    the strength and with its place between the two sides, which no
    strength moves; and without those that are not heard."""
    soft, medium, firm, firmest = (
        sketched(key, strength) for strength in (MEDIUM - STEP, MEDIUM, MEDIUM + STEP, FIRMEST)
    )
    heard = max(partial["level"] for partial in firmest) - KEEP
    stepped = {}
    if any(partial.get("stepped") for partial in medium):
        stepped = {strength: sketched(key, strength) for strength in NEAREST}
    kept = []
    for at, (low, partial, high, top) in enumerate(zip(soft, with_sides(key, medium), firm, firmest)):
        if top["level"] < heard:
            continue
        told = dict(partial)
        told.pop("stepped", None)
        # The law of levels is a slope and a bend in the strength: three
        # strengths say both exactly.
        told["rise"] = (high["level"] - low["level"]) / 2
        told["bend"] = (high["level"] + low["level"]) / 2 - partial["level"]
        if partial.get("stepped"):
            # Steps are not a curve: the slope and the bend that come
            # nearest to them, with the medium strength left exact.
            reach = np.array([(strength - MEDIUM) / STEP for strength in NEAREST])
            over = np.array([stepped[strength][at]["level"] for strength in NEAREST]) - partial["level"]
            (rise, bend), *_ = np.linalg.lstsq(np.stack([reach, reach**2], 1), over, rcond=None)
            told["rise"], told["bend"] = float(rise), float(bend)
        told["harder"] = harder(key, partial["n"])
        kept.append(told)
    return key, kept


def at_strength(partials, strength, faster):
    """The partials of a key as the engine plays them at a strength."""
    reach = (strength - MEDIUM) / STEP
    played = []
    for partial in partials:
        told = dict(partial)
        told["level"] = partial["level"] + partial["rise"] * reach + partial["bend"] * reach**2
        told["pace"] = max(partial["pace"] + faster * reach, 0.05)
        if "lingers" in partial:
            told["lingers"] = max(partial["lingers"] + faster * reach, 0.05)
        played.append(told)
    return played


def level(sound, at, wide=0.2):
    a, b = int((at - wide / 2) * RATE), int((at + wide / 2) * RATE)
    return 10 * math.log10(float(np.mean(sound[max(a, 0) : b] ** 2)) + 1e-14)


def number(value):
    return "%.6g" % value


if __name__ == "__main__":
    if SKETCH not in SKETCHES:
        raise SystemExit(
            "no sketch is called « %s »: write nothing for the one kept by ear, or one of %s"
            % (SKETCH, ", ".join(sorted(set(SKETCHES) - {KEPT})))
        )
    if not os.path.exists(SOURCE):
        raise SystemExit(
            "the piano of the bank is not here: %s\n"
            "fetch it with crates/ambient/bank/fetch.sh and detailed.txt, or name it with AMBIENT_PIANO_SOURCE" % SOURCE
        )
    bank = as_the_bank(SoundFont(SOURCE))
    faster = firmer()
    with Pool(8) as pool:
        keys = dict(pool.imap(one_key, range(21, 109)))

    lines = [
        "measured-piano 1",
        "# A grand piano as a table of its partials, for traceline-score:",
        "# play and render take it with --piano. Made by tools/piano-model/table.py.",
        "#",
        "# Measured on the Salamander Grand Piano by Alexander Holm, in the SF2",
        "# version assembled by roberto@zenvoid.org for the FreePats project,",
        "# under the Creative Commons Attribution 3.0 licence (CC BY 3.0): this",
        "# table is drawn from it, and that credit goes where the table goes.",
    ]
    if SKETCH != KEPT:
        lines += [
            "#",
            "# This table holds the sketch %s, which is not the one kept by ear." % SKETCHES[SKETCH],
        ]
    lines += [
        "#",
        "# firmer: dB/s by which every tone falls faster for a step of strength.",
        "# A step of strength is 24 of the 127 a key can be struck at; the",
        "# tones are told at 48.",
        "firmer %s" % number(faster),
        "# blow: a band of the hammer's noise, from and to in hertz; its level",
        "# in dB at middle C, per octave up, per step of strength and its bend;",
        "# how fast it falls in dB/s; and for its two sides, how much louder it",
        "# is on the right in dB, and how much of it they share, from 0 to 1.",
    ]
    sides = LAWS["sides"]["blow"]
    for band in LAWS["knock"]:
        at = EDGES.index(band["from"])
        told = [band[name] for name in ("from", "to", "level", "octave", "strength", "bend", "falls")]
        lines.append("blow " + " ".join(number(value) for value in told + [sides["louder"][at], sides["shared"][at]]))
    if SKETCH in ("n", "o", "p", "q"):
        lines += [
            "# harder: a band of the blow, by where it starts in hertz, and how",
            "# many dB a step of strength above the firmest blow adds to it. The",
            "# laws are told up to a blow of %d; the recording has harder ones." % FIRMEST,
        ]
        for band, more in zip(LAWS["knock"], LAWS["hard"]["blow"]):
            if more:
                lines.append("harder %s %s" % (number(band["from"]), number(more)))
    lines += [
        "# key: its number, 60 being middle C, and how fast a note let go",
        "# falls, in dB/s. Then a line a partial, as the left side has it:",
        "# hertz, level in dB, its rise per step of strength and its bend, how",
        "# fast it falls in dB/s; then its place on the right, how much louder",
        "# in dB and by what share of a turn ahead. Where a second tone",
        "# lingers: how far under the partial it starts in dB, how fast it",
        "# falls, how many hertz from the first it sits, whether it starts a",
        "# quarter turn after it (1) or before (-1); and its own place on the",
        "# right, as for the first.",
    ]
    if SKETCH in ("n", "o", "p", "q"):
        lines += [
            "# One number more ends the line: how many dB a step of strength above",
            "# the firmest blow adds to the partial.",
        ]
    if SKETCH in ("m", "n", "o", "p", "q"):
        lines += [
            "# own: under a key, a band of the blow as that key has it: where the",
            "# band starts in hertz, how much louder the key is there than the blow",
            "# says in dB, and how fast it falls in dB/s. A band a key says nothing",
            "# of is the blow's.",
        ]
    count = pairs = 0
    for key in range(21, 109):
        cents, seconds = bank[key]
        lines.append("key %d %s" % (key, number(LET_GO / seconds)))
        for band in own_blow(key):
            lines.append("own " + " ".join(number(value) for value in band))
        for partial in keys[key]:
            told = [
                partial["frequency"] * 2 ** (cents / 1200),
                partial["level"],
                partial["rise"],
                partial["bend"],
                partial["pace"],
                round(partial["right"], 2),
                round(partial["ahead"], 3),
            ]
            if "under" in partial:
                told += [partial["under"], partial["lingers"], partial["apart"], partial["turn"]]
                told += [round(partial["right_lingers"], 2), round(partial["ahead_lingers"], 3)]
                pairs += 1
            if SKETCH in ("n", "o", "p", "q"):
                told.append(round(partial["harder"], 2))
            lines.append(" ".join(number(value) for value in told))
            count += 1
    with open(OUT, "w") as out:
        out.write("\n".join(lines) + "\n")
    print(
        "%s: %d partials for 88 keys, %d of them as two tones; %d kB"
        % (os.path.relpath(OUT), count, pairs, os.path.getsize(OUT) // 1000)
    )
    print("a firmer note falls faster by %.2f dB/s a step of strength" % faster)

    # How far the table is from the sketch it writes down, on the notes
    # of the phrase: a measure, not a judgement.
    notes = sorted({(key_of(name), strength) for _, name, strength, _ in PHRASE})
    cut, moved = [], []
    for key, strength in notes:
        whole = sketched(key, strength)
        sketch = play(tones_of(whole), 3.0)
        # The same partials as the sketch has them, less those left out.
        names = {partial["n"] for partial in keys[key]}
        left_out = play(tones_of([partial for partial in whole if partial["n"] not in names]), 3.0)
        cut.append(level(left_out, 0.5, 1.0) - level(sketch, 0.5, 1.0))
        table = play(tones_of(at_strength(keys[key], strength, faster)), 3.0)
        moved.append(max(abs(level(table, at) - level(sketch, at)) for at in (0.1, 0.5, 1.0, 2.0)))
    print(
        "against the sketch, on the %d notes of the phrase: what is left out sits %.0f dB"
        " under the note at the least; a note's level is off by %.1f dB in the middle"
        " over its first two seconds, %.1f at the most" % (len(notes), -max(cut), float(np.median(moved)), max(moved))
    )
