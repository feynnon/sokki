"""Tests for llm_pass.py, made-up text only: python3 scripts/typing-truth/test_llm_pass.py [sokki-typos binary]
SPDX-License-Identifier: GPL-3.0-only
"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(__file__))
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


@unittest.skipUnless(BINARY, "no sokki-typos binary given")
class Corrected(unittest.TestCase):
    def test_a_curly_apostrophe_keeps_what_follows(self):
        self.assertEqual(L.corrected(BINARY, ["Das ist nciht’s neues", "Das war nciht gut"]),
                         ["Das ist nicht’s neues", "Das war nicht gut"])


if __name__ == "__main__":
    unittest.main()
