#!/usr/bin/env python3
"""The notes most worth studying: the N notes (the files items name with
`see`) whose cards you are failing the most right now.

An example of a custom workflow over the CLI: two commands give all it
needs, `srl find --json` for each card's note and whether it is a leech,
and `srl log --json` for each card's ratings (see docs/cli.md). Each card
has a weakness from 0 to 1, from its last reviews; a note's score is the
sum of the weaknesses of its cards, so one card failed again and again
and several cards failed now and then both make a note worth studying.
The notes with the highest scores are printed, best to study first:

    python3 study_notes.py                     # the 10 notes, of every card
    python3 study_notes.py -n 5 in:rust        # 5 notes, of the cards of in:rust
    python3 study_notes.py --verbose is:active # and why each note is there

The selector, as srl takes it, is given to both commands. Runs `srl`
from PATH, or the program of `--srl`; set SRL_DIR or pass `--dir` to
choose the store. Standard library only. Meant for Linux, macOS and
Windows; tried on Linux only.
"""

import argparse
import json
import subprocess
import sys

AGAIN = 1
# How many of a card's last reviews its weakness looks at.
LAST_REVIEWS = 10


def run_srl(srl, args):
    """The JSON objects printed by `srl ARGS --json`, one per line. Exit
    code 1, nothing found, gives none."""
    done = subprocess.run(
        [*srl, *args, "--json"], capture_output=True, text=True, encoding="utf-8"
    )
    if done.returncode == 1:
        return []
    if done.returncode != 0:
        sys.stderr.write(done.stderr)
        sys.exit(done.returncode)
    return [json.loads(line) for line in done.stdout.splitlines() if line.strip()]


def ratings_by_card(events):
    """Each card's ratings since its last reset, oldest first."""
    ratings = {}
    for event in events:
        if event["type"] == "review":
            ratings.setdefault(event["card"], []).append(event["rating"])
        elif event["type"] == "reset":
            ratings[event["card"]] = []
    return ratings


def weakness(leech, ratings):
    """How much a card is being failed now, from 0 to 1: 1 for a leech,
    which srl says keeps being forgotten (see docs/scheduling.md,
    "Leeches"); otherwise the Agains of its last reviews over their
    number plus one, so that one Again of one review is 0.5, not 1, and
    a card never reviewed is 0."""
    if leech:
        return 1.0
    recent = ratings[-LAST_REVIEWS:]
    return recent.count(AGAIN) / (len(recent) + 1)


def rank(cards, events):
    """The notes of the cards, worst first: by the sum of the weaknesses
    of their cards, then by their weakest card's, then by path."""
    ratings = ratings_by_card(events)
    by_note = {}
    for card in cards:
        if not card["see"]:
            continue
        note = by_note.setdefault(
            card["see"],
            {"see": card["see"], "score": 0.0, "cards": 0, "weak": 0, "leeches": 0,
             "worst": None, "worst_weakness": 0.0},
        )
        w = weakness(card["leech"], ratings.get(card["id"], []))
        note["score"] += w
        note["cards"] += 1
        note["weak"] += w > 0
        note["leeches"] += card["leech"]
        if note["worst"] is None or w > note["worst_weakness"]:
            note["worst"], note["worst_weakness"] = card["id"], w
    notes = sorted(by_note.values(), key=lambda note: note["see"])
    notes.sort(key=lambda note: (note["score"], note["worst_weakness"]), reverse=True)
    return notes


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("-n", type=int, default=10, help="how many notes (default 10)")
    parser.add_argument("--srl", default="srl", help="the srl program (default: srl from PATH)")
    parser.add_argument("--dir", help="the store, as srl --dir takes it")
    parser.add_argument("--verbose", action="store_true", help="say why each note is there")
    args, selector = parser.parse_known_args()
    if args.n < 1:
        parser.error("-n must be at least 1")

    srl = [args.srl, *(["--dir", args.dir] if args.dir else [])]
    cards = run_srl(srl, ["find", *selector])
    events = run_srl(srl, ["log", *selector]) if cards else []
    for note in rank(cards, events)[: args.n]:
        if args.verbose:
            leeches = f"  leeches {note['leeches']}" if note["leeches"] else ""
            worst = f"  worst {note['worst']}" if note["weak"] else ""
            print(
                f"{note['see']}  score {note['score']:.2f}  "
                f"failing {note['weak']} of {note['cards']} cards{leeches}{worst}"
            )
        else:
            print(note["see"])


if __name__ == "__main__":
    main()
