#!/usr/bin/env python3
"""Launch watch: collects what's new since the last run from the launch's
public places, so the hourly launch-watch task can draft replies and pass
bugs on. Reads only; it never posts anything anywhere.

Sources:
  - Hacker News: every comment of the Show HN thread (Algolia items API).
    Thread id from --hn, else the newest Show HN that mentions Sokki.
  - GitHub feynnon/sokki: new issues and issue comments (gh), not the
    owner's own.
  - PostHog project 367071: crash events of the last 24 h, grouped by
    place (key in ~/.config/posthog/personal.key, never printed).
Product Hunt is read by the task itself through the Product Hunt connector.

State (seen ids, when each was first seen, known crash places) lives in
$SOKKI_LAUNCH_STATE (default ~/.local/state/sokki-launch-watch/state.json),
outside the repo: comments are other people's words.

  python3 scripts/launch-watch.py poll [--hn ID] [--since 2026-12-08] [--dry-run]
  python3 scripts/launch-watch.py hn-thread ID [--limit N]   # dump a thread, no state

Prints JSON: {"new": [...], "crashes": {...}, "errors": [...]}.
"""
import argparse
import datetime as dt
import json
import os
import pathlib
import subprocess
import sys
import urllib.parse
import urllib.request

REPO = "feynnon/sokki"
OWNER = "feynnon"
POSTHOG = "https://eu.posthog.com/api/projects/367071/query/"
STATE = pathlib.Path(
    os.environ.get("SOKKI_LAUNCH_STATE", "~/.local/state/sokki-launch-watch/state.json")
).expanduser()


def now_iso():
    return dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def get_json(url, headers=None, data=None):
    req = urllib.request.Request(url, data=data, headers=headers or {})
    req.add_header("User-Agent", "launch-watch")
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.load(r)


def strip_html(text):
    import html
    import re

    text = re.sub(r"<p>", "\n\n", text or "")
    text = re.sub(r"<[^>]+>", "", text)
    return html.unescape(text).strip()


# ----- Hacker News -----


def hn_find(since):
    """Newest Show HN story mentioning Sokki created after `since`."""
    ts = int(dt.datetime.fromisoformat(since).replace(tzinfo=dt.timezone.utc).timestamp())
    q = urllib.parse.urlencode(
        {"query": "sokki", "tags": "show_hn", "numericFilters": f"created_at_i>{ts}"}
    )
    hits = get_json(f"https://hn.algolia.com/api/v1/search_by_date?{q}")["hits"]
    return hits[0]["objectID"] if hits else None


def hn_comments(story_id):
    """Every comment of a thread, flattened, with its parent's text."""
    root = get_json(f"https://hn.algolia.com/api/v1/items/{story_id}")
    out = []

    def walk(node, parent_text, depth):
        for c in node.get("children") or []:
            text = strip_html(c.get("text"))
            if c.get("author") and text:
                out.append(
                    {
                        "id": f"hn-{c['id']}",
                        "source": "hn",
                        "url": f"https://news.ycombinator.com/item?id={c['id']}",
                        "author": c["author"],
                        "created_at": c["created_at"][:19] + "Z",
                        "depth": depth,
                        "text": text,
                        "parent_text": parent_text[:400],
                    }
                )
            walk(c, text, depth + 1)

    walk(root, f"{root.get('title') or ''}\n{strip_html(root.get('text'))}".strip(), 0)
    return root, out


# ----- GitHub -----


def gh(path):
    res = subprocess.run(
        ["gh", "api", "--paginate", path], capture_output=True, text=True, timeout=60
    )
    if res.returncode:
        raise RuntimeError(res.stderr.strip()[:300])
    # --paginate concatenates arrays as "][" ; join them.
    return json.loads(res.stdout.replace("]\n[", ",").replace("][", ","))


def github_items(since):
    out = []
    for i in gh(f"repos/{REPO}/issues?state=all&since={since}&per_page=100"):
        if i["user"]["login"] == OWNER:
            continue
        kind = "pr" if "pull_request" in i else "issue"
        if i["created_at"] >= since:
            out.append(
                {
                    "id": f"gh-{kind}-{i['number']}",
                    "source": "github",
                    "kind": kind,
                    "url": i["html_url"],
                    "author": i["user"]["login"],
                    "created_at": i["created_at"],
                    "title": i["title"],
                    "text": (i.get("body") or "")[:4000],
                }
            )
    for c in gh(f"repos/{REPO}/issues/comments?since={since}&per_page=100"):
        if c["user"]["login"] == OWNER or c["created_at"] < since:
            continue
        out.append(
            {
                "id": f"gh-comment-{c['id']}",
                "source": "github",
                "kind": "comment",
                "url": c["html_url"],
                "author": c["user"]["login"],
                "created_at": c["created_at"],
                "text": (c.get("body") or "")[:4000],
            }
        )
    return out


# ----- PostHog crashes -----


def posthog(sql):
    key = (pathlib.Path.home() / ".config/posthog/personal.key").read_text().strip()
    body = json.dumps({"query": {"kind": "HogQLQuery", "query": sql}}).encode()
    return get_json(
        POSTHOG,
        headers={"Authorization": f"Bearer {key}", "Content-Type": "application/json"},
        data=body,
    )["results"]


def crashes():
    """Crashes of the last 24 h by place, and how many installs report at all.
    Crash events arrive with the next daily report, so a crash can show up
    up to a day after it happened."""
    rows = posthog(
        "select properties.place, properties.kind, properties.app_version,"
        " count(), count(distinct distinct_id), max(timestamp) from events"
        " where event = 'crash' and properties.app_version != '0.0.0-selftest'"
        " and timestamp > now() - interval 24 hour group by 1, 2, 3 order by 4 desc limit 50"
    )
    active = posthog(
        "select count(distinct distinct_id) from events where event = 'app_daily'"
        " and timestamp > now() - interval 24 hour"
    )[0][0]
    starts = posthog(
        "select count() from events where event = 'first_start'"
        " and timestamp > now() - interval 24 hour"
    )[0][0]
    return {
        "active_installs_24h": active,
        "first_starts_24h": starts,
        "by_place": [
            {
                "place": r[0],
                "kind": r[1],
                "version": r[2],
                "count": r[3],
                "installs": r[4],
                "last": r[5],
            }
            for r in rows
        ],
    }


# ----- main -----


def load_state():
    try:
        return json.loads(STATE.read_text())
    except (FileNotFoundError, json.JSONDecodeError):
        return {"seen": {}, "crash_places": {}}


def poll(args):
    state = load_state()
    since = args.since or state.get("launch_since") or "2026-12-08"
    since_iso = since if "T" in since else since + "T00:00:00Z"
    errors, items = [], []
    hn_id = args.hn or state.get("hn_id")
    try:
        hn_id = hn_id or hn_find(since_iso[:19])
        if hn_id:
            root, comments = hn_comments(hn_id)
            state["hn_id"] = str(hn_id)
            items += comments
    except Exception as e:  # noqa: BLE001 - report and carry on with the others
        errors.append(f"hn: {e}")
    try:
        items += github_items(since_iso)
    except Exception as e:  # noqa: BLE001
        errors.append(f"github: {e}")
    crash = None
    try:
        crash = crashes()
        for c in crash["by_place"]:
            key = f"{c['place']}|{c['kind']}"
            c["new_place"] = key not in state["crash_places"]
            state["crash_places"].setdefault(key, now_iso())
    except Exception as e:  # noqa: BLE001
        errors.append(f"posthog: {e}")

    seen_at = now_iso()
    new = []
    for it in items:
        if it["id"] in state["seen"]:
            continue
        it["seen_at"] = seen_at
        state["seen"][it["id"]] = seen_at
        new.append(it)
    out = {
        "run_at": seen_at,
        "hn_thread": f"https://news.ycombinator.com/item?id={hn_id}" if hn_id else None,
        "new": new,
        "crashes": crash,
        "errors": errors,
    }
    if not args.dry_run:
        STATE.parent.mkdir(parents=True, exist_ok=True)
        STATE.write_text(json.dumps(state, indent=1))
    json.dump(out, sys.stdout, indent=1, ensure_ascii=False)
    print()


def hn_thread(args):
    root, comments = hn_comments(args.id)
    top = [c for c in comments if c["depth"] == 0][: args.limit]
    json.dump(
        {"title": root.get("title"), "url": root.get("url"), "comments": top},
        sys.stdout,
        indent=1,
        ensure_ascii=False,
    )
    print()


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("poll")
    a.add_argument("--hn", help="Show HN item id")
    a.add_argument("--since", help="only items after this date (default 2026-12-08)")
    a.add_argument("--dry-run", action="store_true", help="don't update the state")
    a.set_defaults(fn=poll)
    b = sub.add_parser("hn-thread")
    b.add_argument("id")
    b.add_argument("--limit", type=int, default=30)
    b.set_defaults(fn=hn_thread)
    args = p.parse_args()
    args.fn(args)


if __name__ == "__main__":
    main()
