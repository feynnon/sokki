#!/usr/bin/env python3
"""Render the feature matrix in docs/research/competitors/README.md from matrix.json.

Edit matrix.json (one object per app, Sokki first), then run this script.
It replaces the text between the MATRIX markers and leaves the rest alone.
"""

import json
import pathlib

DIR = pathlib.Path(__file__).resolve().parent.parent / "docs/research/competitors"
START, END = "<!-- MATRIX:START -->", "<!-- MATRIX:END -->"

ROWS = [
    ("Platforms", [
        ("mac", "Mac"), ("windows", "Windows"), ("linux", "Linux"), ("ios", "iOS"),
        ("android", "Android"), ("web", "Web app"),
    ]),
    ("Privacy and account", [
        ("account_required", "Account required"),
        ("trains_on_data_default", "Trains on your data by default"),
    ]),
    ("Dictation", [
        ("dictation", "Dictation into any app"), ("dictation_local_model", "Local speech model"),
        ("dictation_ai_cleanup", "AI cleanup of dictation"), ("styles_per_app", "Styles/modes per app"),
        ("custom_dictionary", "Custom vocabulary"), ("snippets", "Snippets / text expansion"),
        ("voice_command_edit_mode", "Voice commands / edit selected text"),
        ("translation", "Translation"), ("mobile_keyboard", "Phone keyboard"),
        ("file_transcription", "Transcribe audio/video files"), ("youtube_import", "YouTube import"),
    ]),
    ("Meetings", [
        ("meetings", "Meeting notes"), ("botless_capture", "Without a bot"),
        ("meeting_bot", "Bot that joins the call"), ("auto_detect_meeting", "Detects calls"),
        ("calendar_integration", "Calendar"), ("live_transcript", "Live transcript"),
        ("speaker_diarization", "Speakers separated"),
        ("speaker_names_remembered", "Voices remembered by name"),
        ("screen_or_video_recording", "Screen / video recording"),
    ]),
    ("Notes and AI", [
        ("summary", "Summary"), ("summary_local_llm", "Summary with a local model"),
        ("byo_api_key", "Own API key"), ("templates", "Note templates"),
        ("action_items", "Action items"), ("chat_with_meetings", "Chat with your meetings (in app)"),
        ("search_across_meetings", "Search across meetings"),
        ("notes_shared_auto", "Notes sent to attendees automatically"),
    ]),
    ("Developer and team", [
        ("api_or_mcp", "API or MCP server"), ("cli", "Command line"),
        ("team_workspace", "Team workspace"),
    ]),
]

SYMBOL = {"yes": "✓", "pro": "Pro", "beta": "β", "partial": "~", "no": "–", "?": "?"}


def cell(value: str) -> str:
    word = value.split()[0].strip("(),") if value else "?"
    return SYMBOL.get(word, value)


def render(apps: list[dict]) -> str:
    head = "| Feature | " + " | ".join(a["app"] for a in apps) + " |"
    sep = "|---" * (len(apps) + 1) + "|"
    lines = [head, sep]
    for group, rows in ROWS:
        lines.append(f"| **{group}** |" + " |" * len(apps))
        for key, label in rows:
            lines.append(f"| {label} | " + " | ".join(cell(a.get(key, "?")) for a in apps) + " |")
    lines.append("| **Price** |" + " |" * len(apps))
    lines.append("| Free | " + " | ".join(a["price_free"].replace("|", "/") for a in apps) + " |")
    lines.append("| Paid | " + " | ".join(a["price_paid"].replace("|", "/") for a in apps) + " |")
    lines.append("| Licence | " + " | ".join(a["licence"] for a in apps) + " |")
    return "\n".join(lines)


def main() -> None:
    apps = json.loads((DIR / "matrix.json").read_text())
    readme = DIR / "README.md"
    text = readme.read_text()
    a, b = text.index(START) + len(START), text.index(END)
    readme.write_text(text[:a] + "\n" + render(apps) + "\n" + text[b:])


if __name__ == "__main__":
    main()
