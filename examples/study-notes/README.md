# A custom workflow: the notes most worth studying

`study_notes.py` lists the N notes, the files items name with `see`, that
you most need to read again: the notes of your leeches, then of the cards
you have rated Again most often lately.

```sh
python3 study_notes.py                      # the 10 notes, of every card
python3 study_notes.py -n 5 in:rust         # 5 notes, of the cards of in:rust
python3 study_notes.py --verbose is:active  # and why each note is there
```

```
$ python3 study_notes.py --verbose
rust/ownership.md  k3m9q1.1  leech  again 60% of last 10  lapses 9
rust/lifetimes.md  p4n8d2.2  again 50% of last 4  lapses 2
rust/traits.md  x7k2m9  again 0% of last 3  lapses 0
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

## How cards are ranked

Only the cards whose item has a `see` count. For each, the reviews since
its last reset (see [docs/scheduling.md](../../docs/scheduling.md),
"Reset") give:

- **again share**: the share of Again (1) among its last `--reviews`
  reviews, 10 by default;
- **lapses**: its Agains after its first review, as FSRS counts lapses
  (see [docs/scheduling.md](../../docs/scheduling.md), "Replay").

The cards are sorted leeches first, then by again share, highest first,
then by lapses, most first; cards never reviewed come after the others,
and card IDs break ties. The notes are taken in that order, each once,
until there are N (`-n`, 10 by default). With `--verbose`, each line also
gives the worst card that names the note, and its numbers.

Every other argument is the selector, given as it is to both commands:
`-is:new` leaves out the cards never reviewed, and `is:active` drafts
and suspended cards. A selector that matches nothing gives no notes.

## Tests

```sh
python3 -m unittest
```

They never run `srl`: hand-made JSON stands in for its output.
