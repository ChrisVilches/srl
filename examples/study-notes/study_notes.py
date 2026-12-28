#!/usr/bin/env python3
"""The notes most worth studying: the N notes (the files items name with
`see`) whose cards are leeches or were graded worst lately.

An example of a custom workflow over the CLI: two commands give all it
needs, `srl find --json` for each card's note and whether it is a leech,
and `srl log --json` for each card's ratings (see docs/cli.md). It ranks
the cards that have a note, leeches first, then by the share of Again in
their last reviews, and prints the notes of the first cards, each once:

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


def score(card, ratings, last):
    """What ranks a card: whether it is a leech, the share of Again in
    its last `last` reviews, and its lapses, the Agains after its first
    review (see docs/scheduling.md, "Replay")."""
    recent = ratings[-last:]
    again_share = recent.count(AGAIN) / len(recent) if recent else 0.0
    lapses = ratings[1:].count(AGAIN)
    return {
        "card": card["id"],
        "see": card["see"],
        "leech": card["leech"],
        "reviews": len(ratings),
        "again_share": again_share,
        "lapses": lapses,
    }


def rank(cards, events, last=10):
    """The scores of the cards that have a note, worst first: leeches,
    then the highest share of Again, then the most lapses; cards never
    reviewed come last. Card IDs break ties."""
    ratings = ratings_by_card(events)
    scores = [score(card, ratings.get(card["id"], []), last) for card in cards if card["see"]]
    scores.sort(key=lambda s: s["card"])
    scores.sort(
        key=lambda s: (s["leech"], s["reviews"] > 0, s["again_share"], s["lapses"]),
        reverse=True,
    )
    return scores


def notes(scores, n):
    """The first `n` notes of the ranked scores, each once, with the
    score of the worst card that names it."""
    chosen = {}
    for s in scores:
        if len(chosen) == n:
            break
        chosen.setdefault(s["see"], s)
    return list(chosen.values())


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("-n", type=int, default=10, help="how many notes (default 10)")
    parser.add_argument(
        "--reviews", type=int, default=10, help="how many last reviews of a card count (default 10)"
    )
    parser.add_argument("--srl", default="srl", help="the srl program (default: srl from PATH)")
    parser.add_argument("--dir", help="the store, as srl --dir takes it")
    parser.add_argument("--verbose", action="store_true", help="say why each note is there")
    args, selector = parser.parse_known_args()
    if args.n < 1 or args.reviews < 1:
        parser.error("-n and --reviews must be at least 1")

    srl = [args.srl, *(["--dir", args.dir] if args.dir else [])]
    cards = run_srl(srl, ["find", *selector])
    events = run_srl(srl, ["log", *selector]) if cards else []
    for s in notes(rank(cards, events, args.reviews), args.n):
        if args.verbose and not s["reviews"]:
            print(f"{s['see']}  {s['card']}  never reviewed")
        elif args.verbose:
            leech = "leech  " if s["leech"] else ""
            print(
                f"{s['see']}  {s['card']}  {leech}again {s['again_share']:.0%} "
                f"of last {min(s['reviews'], args.reviews)}  lapses {s['lapses']}"
            )
        else:
            print(s["see"])


if __name__ == "__main__":
    main()
