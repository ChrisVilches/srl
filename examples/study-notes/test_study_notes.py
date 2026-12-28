"""Tests of study_notes.py. Run with `python3 -m unittest` in this
folder. They never run srl: hand-made JSON stands in for its output.
"""

import unittest

from study_notes import notes, rank, ratings_by_card


def card(id, see="a.md", leech=False):
    return {"id": id, "see": see, "leech": leech}


def review(card, rating):
    return {"type": "review", "card": card, "rating": rating}


def reset(card):
    return {"type": "reset", "card": card}


class Ratings(unittest.TestCase):
    def test_a_reset_forgets_the_reviews_before_it(self):
        events = [review("a.1", 1), review("a.1", 1), reset("a.1"), review("a.1", 3)]
        self.assertEqual(ratings_by_card(events), {"a.1": [3]})

    def test_suspensions_are_ignored(self):
        events = [review("a.1", 2), {"type": "suspend", "card": "a.1"}]
        self.assertEqual(ratings_by_card(events), {"a.1": [2]})


class Rank(unittest.TestCase):
    def test_leeches_come_first_then_the_most_agains(self):
        cards = [card("a.1"), card("b.1"), card("c.1", leech=True)]
        events = [review("a.1", 1), review("a.1", 3), review("b.1", 1), review("c.1", 4)]
        self.assertEqual([s["card"] for s in rank(cards, events)], ["c.1", "b.1", "a.1"])

    def test_only_the_last_reviews_count(self):
        cards = [card("a.1"), card("b.1")]
        events = [review("a.1", 1)] * 3 + [review("a.1", 3)] * 2 + [review("b.1", 1), review("b.1", 3)]
        self.assertEqual([s["card"] for s in rank(cards, events, last=2)], ["b.1", "a.1"])
        self.assertEqual([s["card"] for s in rank(cards, events, last=5)], ["a.1", "b.1"])

    def test_lapses_break_ties_and_a_first_again_is_not_one(self):
        cards = [card("a.1"), card("b.1")]
        events = [review("a.1", 1), review("a.1", 3), review("b.1", 3), review("b.1", 1)]
        scores = rank(cards, events)
        self.assertEqual([(s["card"], s["lapses"]) for s in scores], [("b.1", 1), ("a.1", 0)])

    def test_cards_never_reviewed_come_after_the_reviewed(self):
        cards = [card("a.1"), card("b.1")]
        self.assertEqual([s["card"] for s in rank(cards, [review("b.1", 4)])], ["b.1", "a.1"])

    def test_cards_without_a_note_are_left_out(self):
        self.assertEqual(rank([card("a.1", see=None)], [review("a.1", 1)]), [])


class Notes(unittest.TestCase):
    def test_each_note_once_up_to_n(self):
        cards = [card("a.1", "x.md"), card("b.1", "x.md"), card("c.1", "y.md"), card("d.1", "z.md")]
        events = [review("a.1", 1), review("b.1", 1), review("c.1", 1), review("c.1", 3)]
        chosen = notes(rank(cards, events), 2)
        self.assertEqual([(s["see"], s["card"]) for s in chosen], [("x.md", "a.1"), ("y.md", "c.1")])


if __name__ == "__main__":
    unittest.main()
