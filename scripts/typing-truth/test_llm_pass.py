"""Tests for llm_pass.py, made-up text only: python3 scripts/typing-truth/test_llm_pass.py [sokki-typos binary]
SPDX-License-Identifier: GPL-3.0-only
"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(__file__))
import analyse as A  # noqa: E402
import llm_judge as J  # noqa: E402
import llm_pass as L  # noqa: E402

BINARY = sys.argv.pop() if len(sys.argv) > 1 and os.path.exists(sys.argv[-1]) else None


class Apply(unittest.TestCase):
    def test_a_fix_changes_one_place(self):
        self.assertEqual(L.apply("das ist das Ding, das zählt", "das => dass"), "dass ist das Ding, das zählt")

    def test_the_place_follows_the_fix_before(self):
        self.assertEqual(L.apply("das hier its so das es geht", "its => ist\ndas => dass"),
                         "das hier ist so dass es geht")

    def test_a_slip_listed_twice_is_fixed_twice(self):
        self.assertEqual(L.apply("its da, its hier", "its => ist\nits => ist"), "ist da, ist hier")

    def test_a_fix_never_feeds_the_next(self):
        self.assertEqual(L.apply("ab cd", "ab => cd\ncd => ef"), "cd ef")

    def test_no_fix_is_dropped(self):
        self.assertEqual(L.apply("THE plan", "THE => OK\nplan => Plan not a slip, skip"), "THE plan")


class Rewritten(unittest.TestCase):
    def test_a_mark_between_two_words_stays(self):
        self.assertEqual(L.rewritten("wi,rhaben heute", "wirhaben heute"), "wi,rhaben heute")

    def test_near_words_only(self):
        self.assertEqual(L.rewritten("vllt its es da", "vielleicht ist es da"), "vllt ist es da")


class Allowed(unittest.TestCase):
    def ok(self, old, new):
        return L.allowed(old, new, {"das", "Text"}, {"review", "text"}, {"qonto": "Qonto"})

    def test_an_own_word_only_gets_its_own_spelling(self):
        self.assertFalse(self.ok("qonto", "Konto"))
        self.assertTrue(self.ok("qonto", "Qonto"))

    def test_capitals(self):
        self.assertFalse(self.ok("Ich", "ich"))
        self.assertFalse(self.ok("LLM", "llm"))
        self.assertFalse(self.ok("review", "Review"))
        self.assertFalse(self.ok("LLMs", "llms"))
        self.assertTrue(self.ok("text", "Text"))
        self.assertTrue(self.ok("nachricht", "Nachricht"))
        self.assertTrue(self.ok("DAs", "Das"))


class Judge(unittest.TestCase):
    def changes(self, a, b):
        return J.changes(A.tokens(a), A.tokens(b))

    def test_changes_are_as_small_as_they_go(self):
        self.assertEqual(self.changes("das wi rhaben gut", "das wir haben gut"), [(1, 2, "wir"), (2, 3, "haben")])
        self.assertEqual(self.changes("so zurück kommen, nciht", "so zurückkommen, nicht"),
                         [(1, 3, "zurückkommen"), (3, 4, "nicht")])
        self.assertEqual(self.changes("nur das m", "nur das"), [(2, 3, "")])
        self.assertEqual(self.changes("ein wort hier", "ein neues wort hier"), [(0, 1, "ein neues")])

    def test_each_kind_is_counted_once(self):
        text = "Ahja die qonto datei its da udn user"
        items = [{"id": "a", "raw": text, "typed": [[0, len(text)]]}]
        have = J.settled(items, {("a", 0, 1, "Ah ja"): (False, True), ("a", 2, 3, "Konto"): (False, False),
                                 ("a", 3, 4, "Datei"): (True, True), ("a", 4, 5, "ist"): (True, True),
                                 ("a", 6, 7, "um"): (True, False), ("a", 6, 7, "und"): (True, True),
                                 ("a", 7, 8, "User"): (False, False)})
        run = {"a": [(0, 1, "Ah ja"), (2, 3, "Konto"), (3, 4, "Datei"), (6, 7, "um"), (7, 8, "User")]}
        c, harm = J.tally(items, run, have, J.units(have))
        self.assertEqual((c["TP"], c["FN"], c["FP letters"], c["other"], c["english"], c["TN"]), (1, 2, 1, 1, 1, 4))
        self.assertEqual(harm, [("qonto", "Konto")])


@unittest.skipUnless(BINARY, "no sokki-typos binary given")
class Corrected(unittest.TestCase):
    def test_a_curly_apostrophe_keeps_what_follows(self):
        self.assertEqual(L.corrected(BINARY, ["Das ist nciht’s neues", "Das war nciht gut"]),
                         ["Das ist nicht’s neues", "Das war nicht gut"])


if __name__ == "__main__":
    unittest.main()
