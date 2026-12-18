#!/usr/bin/env python3
"""Checks the design canvas's index before a publish (docs/design-canvas.md).

    scripts/canvas-lint.py <canvas.json>
    scripts/canvas-lint.py --self-test   # the checks on made-up canvases

Robin, 11 Dec 2026, on the page "Offen": "Hard to read, I don't know what I
should look at, at what state is the thing in." Two sessions had put their
boards on the same spot, and a title of one lay across the other's. So:

- Nothing overlaps on a page: no two boards, no title over a board or a
  title, with the gaps the Design type asks for (80 px in a row).
- Every open question has its own page ("Offen · <Thema>"), not a shared
  "Offen" where questions pile up.
- Each such page starts with a title that says the state: "offen", "gebaut"
  or "released", and with a sticky that says what Robin decides.

Exit 1 on any finding; it prints each one with the boards it is about.
"""

import json
import sys

STATES = ("offen", "gebaut", "released", "zur abnahme")
TITLE_LINE = 72 * 1.25  # a title1 note: one bold 72 px line


def rect_of_board(b):
    return (b["x"], b["y"], b["x"] + b["w"], b["y"] + b["h"])


def rect_of_note(n):
    if n.get("kind") == "title1":
        # As wide as its text (bold 72 px: ~0.6 em a letter), at most maxW.
        w = 72 * 0.6 * len(n.get("text", ""))
        if "maxW" in n:
            w = min(w, n["maxW"])
        return (n["x"], n["y"], n["x"] + w, n["y"] + TITLE_LINE)
    if n.get("kind") is None and "w" in n:
        # A sticky grows with its text (~13 px a letter at the default
        # size, 34 px lines, 48 px padding), up to 4/3 of its width.
        w = n["w"]
        lines = sum(max(1, -(-len(l) * 13 // max(w - 48, 1))) for l in n.get("text", "").split("\n"))
        h = min(w * 4 / 3, lines * 34 + 48)
        return (n["x"], n["y"], n["x"] + w, n["y"] + h)
    return None  # the person's own shapes: theirs to place


def overlap(a, b, gap=0):
    return not (
        a[2] + gap <= b[0] or b[2] + gap <= a[0] or a[3] + gap <= b[1] or b[3] + gap <= a[1]
    )


def lint(c):
    pages = {p["id"]: p["name"] for p in c.get("pages", [])}
    first = next(iter(pages), None)
    items = {}
    for k, b in c.get("boards", {}).items():
        items.setdefault(b.get("page", first), []).append(("board " + k, rect_of_board(b)))
    for k, n in c.get("notes", {}).items():
        r = rect_of_note(n)
        if r:
            items.setdefault(n.get("page", first), []).append(("note " + k, r))
    out = []
    for page, xs in items.items():
        for i, (an, ar) in enumerate(xs):
            for bn, br in xs[i + 1 :]:
                if overlap(ar, br):
                    out.append(f"{pages.get(page, page)}: {an} overlaps {bn}")
    # Open questions: one page each, a title with the state, a sticky.
    for pid, name in pages.items():
        if pid == first:
            continue
        lower = name.lower()
        if lower.strip() == "offen":
            n = sum(1 for b in c.get("boards", {}).values() if b.get("page") == pid)
            if n:
                out.append(
                    f'{name}: {n} boards share one page; give each question its own page "Offen · <Thema>"'
                )
            continue
        notes = [n for n in c.get("notes", {}).values() if n.get("page") == pid]
        titles = [n for n in notes if n.get("kind") == "title1"]
        if not any(any(s in n["text"].lower() for s in STATES) for n in titles):
            out.append(f'{name}: no title saying the state ({", ".join(STATES)})')
        if lower.startswith("offen") and not any(n.get("kind") is None and "w" in n for n in notes):
            out.append(f"{name}: no sticky saying what Robin decides")
    out += top_left_status(c)
    return out


# Robin, 17.12.2026 (approved from his 11.12. words on the page "Offen": "I
# don't know what I should look at, at what state is the thing in"): every
# page with boards opens with one note that gives the status and asks the
# one question. "Top-left" is the note with the smallest (y, x) on the page,
# the first thing anyone reads there; it must hold a status word
# (case-insensitive) and a "?".
TOP_LEFT_STATES = ("offen", "gebaut", "released")


def top_left_status(c):
    pages = [p["id"] for p in c.get("pages", [])]
    first = pages[0] if pages else None
    with_boards = {b.get("page", first) for b in c.get("boards", {}).values()}
    out = []
    for pid in pages:
        if pid not in with_boards:
            continue
        notes = [
            n
            for n in c.get("notes", {}).values()
            if n.get("page", first) == pid and n.get("text", "").strip()
        ]
        top = min(notes, key=lambda n: (n["y"], n["x"]), default=None)
        text = top["text"].lower() if top else ""
        if not (any(s in text for s in TOP_LEFT_STATES) and "?" in text):
            out.append(
                f"Seite {pid}: oben links fehlt die Notiz mit Stand (offen/gebaut/released) "
                "und der einen Frage an Robin (Robin, 11.12.: 'I don't know what I should "
                "look at, at what state is the thing in')."
            )
    return out


def self_test():
    """Made-up canvases: one that passes, one that fails each new rule."""
    board = {"x": 0, "y": 200, "w": 400, "h": 300, "title": "A", "page": "p"}
    good = {
        "pages": [{"id": "heute", "name": "Heute"}, {"id": "p", "name": "Offen · Beispiel"}],
        "boards": {"a.dc.html": board},
        "notes": {
            "t": {"kind": "title1", "x": 0, "y": 0, "page": "p", "maxW": 2000,
                  "text": "Beispiel: offen, A oder B?"},
            "s": {"x": 600, "y": 200, "w": 400, "page": "p", "text": "Empfehlung A."},
        },
    }
    assert lint(good) == [], lint(good)
    no_question = json.loads(json.dumps(good))
    no_question["notes"]["t"]["text"] = "Beispiel: offen"
    no_state = json.loads(json.dumps(good))
    no_state["notes"]["t"]["text"] = "Beispiel: A oder B?"
    # The question sits in a sticky, but a title above it opens the page.
    not_first = json.loads(json.dumps(good))
    not_first["notes"]["t"]["text"] = "Beispiel: offen"
    not_first["notes"]["s"]["text"] = "Offen: A oder B?"
    no_notes = {"pages": [{"id": "heute", "name": "Heute"}],
                "boards": {"b.dc.html": dict(board, page="heute")}}
    for name, c, pid in [("no question", no_question, "p"), ("no state", no_state, "p"),
                         ("not first", not_first, "p"), ("no notes", no_notes, "heute")]:
        found = top_left_status(c)
        assert len(found) == 1 and found[0].startswith(f"Seite {pid}:"), (name, found)
    # A page without boards needs no note.
    assert top_left_status({"pages": [{"id": "leer", "name": "Leer"}]}) == []
    print("canvas-lint self-test: ok")


def main():
    if sys.argv[1:] == ["--self-test"]:
        return self_test()
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    found = lint(json.load(open(sys.argv[1])))
    for f in found:
        print(f)
    print(f"canvas-lint: {len(found)} finding(s)" if found else "canvas-lint: clean")
    sys.exit(1 if found else 0)


if __name__ == "__main__":
    main()
