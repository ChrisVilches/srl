"""Tests of study_notes.py. Run with `python3 -m unittest` in this
folder. They never run srl: hand-made JSON stands in for its output.
"""

import unittest

from study_notes import rank, ratings_by_card, weakness


def card(id, see="a.md", leech=False):
    return {"id": id, "see": see, "leech": leech}


def review(card, rating):
    return {"type": "review", "card": card, "rating": rating}


def reset(card):
    return {"type": "reset", "card": card}


def paths(notes):
    return [note["see"] for note in notes]


class Ratings(unittest.TestCase):
    def test_a_reset_forgets_the_reviews_before_it(self):
        events = [review("a.1", 1), review("a.1", 1), reset("a.1"), review("a.1", 3)]
        self.assertEqual(ratings_by_card(events), {"a.1": [3]})

    def test_suspensions_are_ignored(self):
        events = [review("a.1", 2), {"type": "suspend", "card": "a.1"}]
        self.assertEqual(ratings_by_card(events), {"a.1": [2]})


class Weakness(unittest.TestCase):
    def test_a_leech_is_the_weakest(self):
        self.assertEqual(weakness(True, [3, 3]), 1.0)

    def test_agains_over_reviews_plus_one(self):
        self.assertEqual(weakness(False, []), 0.0)
        self.assertEqual(weakness(False, [1]), 0.5)
        self.assertEqual(weakness(False, [1, 3, 1]), 0.5)
        self.assertEqual(weakness(False, [3, 4]), 0.0)

    def test_only_the_last_ten_reviews_count(self):
        self.assertEqual(weakness(False, [1] * 5 + [3] * 10), 0.0)


class Rank(unittest.TestCase):
    def test_several_failing_cards_beat_one(self):
        cards = [card("a.1", "one.md"), card("b.1", "many.md"), card("b.2", "many.md")]
        events = [review("a.1", 1), review("a.1", 1)]
        events += [review(c, r) for c in ("b.1", "b.2") for r in (1, 3)]
        # one.md: 2/3; many.md: 1/3 + 1/3, a tie broken by the worst card.
        self.assertEqual(paths(rank(cards, events)), ["one.md", "many.md"])
        events.append(review("b.2", 1))
        self.assertEqual(paths(rank(cards, events)), ["many.md", "one.md"])

    def test_cards_going_well_add_nothing(self):
        cards = [card("a.1", "big.md"), card("a.2", "big.md"), card("b.1", "small.md")]
        events = [review("a.1", 3), review("a.2", 4), review("b.1", 1)]
        self.assertEqual(paths(rank(cards, events)), ["small.md", "big.md"])

    def test_a_leech_counts_as_much_as_a_card_failed_every_time(self):
        cards = [card("a.1", "leech.md", leech=True), card("b.1", "failed.md")]
        events = [review("a.1", 3)] + [review("b.1", 1)] * 10
        self.assertEqual(paths(rank(cards, events)), ["leech.md", "failed.md"])

    def test_notes_without_failures_come_last_by_path(self):
        cards = [card("a.1", "z.md"), card("b.1", "y.md"), card("c.1", "x.md")]
        self.assertEqual(paths(rank(cards, [review("a.1", 1)])), ["z.md", "x.md", "y.md"])

    def test_cards_without_a_note_are_left_out(self):
        self.assertEqual(rank([card("a.1", see=None)], [review("a.1", 1)]), [])

    def test_what_verbose_shows(self):
        cards = [card("a.1"), card("a.2", leech=True), card("a.3")]
        [note] = rank(cards, [review("a.1", 1)])
        self.assertEqual(
            {k: note[k] for k in ("score", "cards", "weak", "leeches", "worst")},
            {"score": 1.5, "cards": 3, "weak": 2, "leeches": 1, "worst": "a.2"},
        )


if __name__ == "__main__":
    unittest.main()
