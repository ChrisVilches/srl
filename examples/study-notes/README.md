# A custom workflow: the notes most worth studying

`study_notes.py` lists the N notes, the files items name with `see`, that
you most need to read again right now: those whose cards you keep
failing, whether one card again and again or several now and then.

```sh
python3 study_notes.py                      # the 10 notes, of every card
python3 study_notes.py -n 5 in:rust         # 5 notes, of the cards of in:rust
python3 study_notes.py --verbose is:active  # and why each note is there
```

```
$ python3 study_notes.py --verbose
rust/ownership.md  score 2.14  failing 4 of 12 cards  leeches 1  worst k3m9q1.1
rust/lifetimes.md  score 0.82  failing 1 of 3 cards  worst p4n8d2.2
rust/traits.md  score 0.00  failing 0 of 5 cards
```

It is an example of a workflow built on the CLI alone, with no new
command: `srl` doesn't give a card's retention, but it gives what it is
computed from (see [docs/cli.md](../../docs/cli.md)):

- `srl find SELECTOR --json`: each card's note, `see`, and whether it is a
  leech, `leech`;
- `srl log SELECTOR --json`: each card's reviews, with their ratings, and
  its resets.

So a whole run is two `srl` commands, however large the store.

## Requirements

- Python 3, with nothing but its standard library.
- `srl` on PATH, or its path given with `--srl`. The store is the one
  `srl` uses: set `SRL_DIR` or pass `--dir` to choose another.

Meant for Linux, macOS and Windows; tried on Linux only.

## How notes are ranked

Only the cards whose item has a `see` count. Each has a **weakness**, from
0 to 1, from its reviews since its last reset (see
[docs/scheduling.md](../../docs/scheduling.md), "Reset"):

- a leech is 1, the most (see
  [docs/scheduling.md](../../docs/scheduling.md), "Leeches");
- any other card is the number of Agains among its last 10 reviews,
  over the number of those reviews plus one. The extra one is an
  imaginary good review, so a single Again on a fresh card is 0.5, not
  as bad as a leech, while 9 Agains of 10 are 0.82. A card never
  reviewed, or without a recent Again, is 0.

A note's **score** is the sum of the weaknesses of its cards: about how
many of its cards you are failing. Several weak cards add up past one
very weak card, and cards going well add nothing, so a big note doesn't
rise just by having many cards. Notes are printed by score, highest
first, then by their weakest card, then by path; notes with nothing
failing come last. `-n` says how many, 10 by default.

Every other argument is the selector, given as it is to both commands:
`is:active` leaves out drafts and suspended cards. A selector that
matches nothing gives no notes.

## Tests

```sh
python3 -m unittest
```

They never run `srl`: hand-made JSON stands in for its output.
