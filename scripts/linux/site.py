#!/usr/bin/env python3
"""sokki.org once Sokki for Omarchy (Linux) is public: one list of edits, two uses.

  python3 scripts/linux/site.py preview   # writes website/linux-preview/ (hidden)
  python3 scripts/linux/site.py check     # do the edits still apply? is the preview current?
  python3 scripts/linux/site.py publish   # "Linux veröffentlichen": edits the real
                                          # pages, removes the preview

The preview is the whole site as it will read, under sokki.org/linux-preview/:
not linked, not in the sitemap, noindex on every page. Only pages that
change are copied; their links to each other stay inside the preview, links
to the rest go to the live pages. Every edit must match exactly once, so a
page that changed in meetings since fails loudly instead of going stale.
The same pattern as Windows (scripts/windows/site.py until 11 Dec 2026).

Publishing also needs the Worker's /omarchy route live
(website-counter/scripts/deploy.sh): the install command is
`curl -fsSL https://sokki.org/omarchy | bash`.
"""
import pathlib
import re
import shutil
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
SITE = ROOT / "website"
PREVIEW = SITE / "linux-preview"
CMD = "curl -fsSL https://sokki.org/omarchy | bash"

# On a Linux PC (not Android): the Omarchy command first, Omarchy's keys.
LINUX_JS = """<script>
// Linux (Omarchy): its install command and keys first. No tracking.
(() => {
  const forced = new URLSearchParams(location.search).get("os") || sessionStorage.getItem("os");
  if (forced) sessionStorage.setItem("os", forced);
  const ua = navigator.userAgent;
  const linux = forced ? forced === "linux" : /Linux/.test(ua) && !/Android/.test(ua);
  if (!linux) return;
  document.querySelectorAll("[data-linux]").forEach((el) => (el.textContent = el.dataset.linux));
  document.querySelectorAll("[data-mac-only]").forEach((el) => (el.style.display = "none"));
  document.querySelectorAll("[data-linux-only]").forEach((el) => (el.style.display = ""));
  // The Omarchy line before the Mac and Windows ones.
  document.querySelectorAll("[data-linux-first]").forEach((el) => {
    el.innerHTML = el.innerHTML.replace("<br>", "") + "<br>";
    el.parentNode.prepend(el);
  });
})();
</script>
</body>"""

OMARCHY_CARD = f"""<div class="card cmd" data-linux-only style="display: none">
<code id="omarchy">{CMD}</code>
<button type="button" class="btn small" data-copy="omarchy">Copy command</button>
</div>
"""

OMARCHY_LINE = ("<span data-linux-first><br>Omarchy (Linux): Omarchy 4 on x86_64 or ARM, as a beta: "
                "meeting notes and dictation; <a href=\"/get/#omarchy\">the install command</a>. omarchy update keeps it current.</span>")

# (old, new) per file; each old must occur exactly once.
EDITS = {
    "index.html": [
        ("<title>Sokki: dictation, meeting notes and autocorrect for Mac and Windows.",
         "<title>Sokki: dictation, meeting notes and autocorrect for Mac, Windows and Omarchy."),
        ('meeting notes and autocorrect for Mac and Windows. Speech recognition, speaker detection and summaries run on your computer,',
         'meeting notes and autocorrect for Mac, Windows and Omarchy (Linux). Speech recognition, speaker detection and summaries run on your computer,'),
        ('"operatingSystem": "macOS 14.2 or later (Apple silicon or Intel); Windows 10 or 11, 64-bit (beta)"',
         '"operatingSystem": "macOS 14.2 or later (Apple silicon or Intel); Windows 10 or 11, 64-bit (beta); Omarchy 4 (Arch Linux), x86_64 or ARM (beta)"'),
        ('<p class="lead">Local, free, open source. For Mac and Windows.</p>',
         '<p class="lead">Local, free, open source. For Mac, Windows and Omarchy.</p>'),
        ('<a class="btn primary" href="#download" data-win="Download for Windows">Download for Mac</a>',
         '<a class="btn primary" href="#download" data-win="Download for Windows" data-linux="Get it for Omarchy">Download for Mac</a>'),
        ('<span class="key" data-win="Ctrl Space">⌥ Space</span>',
         '<span class="key" data-win="Ctrl Space" data-linux="Right Alt">⌥ Space</span>'),
        ('<button type="button" class="btn small" data-copy="install">Copy command</button>\n</div>\n',
         '<button type="button" class="btn small" data-copy="install">Copy command</button>\n</div>\n' + OMARCHY_CARD),
        ('then Run anyway.</span></p>\n</section>\n</main>',
         'then Run anyway.</span>' + OMARCHY_LINE + '</p>\n</section>\n</main>'),
        ("</script>\n</body>", "</script>\n" + LINUX_JS),
    ],
    "get/index.html": [
        ('<meta property="og:description" content="Everything you say or type, on Mac and Windows.',
         '<meta property="og:description" content="Everything you say or type, on Mac, Windows and Omarchy.'),
        ('<section class="card choice" data-for="other" hidden>',
         f"""<section class="card choice" data-for="linux" id="omarchy" hidden>
<h2 class="headline">Sokki for Omarchy <span class="caption">beta</span></h2>
<p>Paste this into a terminal. It installs Sokki, puts it in the bar and the Omarchy menu, and downloads the speech models.</p>
<div class="card cmd" style="margin: 0">
<code id="omarchy-cmd">{CMD}</code>
<button type="button" class="btn small" data-copy-text="omarchy-cmd">Copy</button>
</div>
<p class="caption" style="margin: 0">Omarchy 4 on x86_64 or ARM (Arch Linux with Hyprland). Sokki asks when a call starts; Super + Ctrl + M shows your meetings, Alt + Space or holding Right Alt dictates. Summaries come from a local model through Ollama, which the installer sets up. omarchy update keeps it current. Not on Omarchy yet: autocorrect, dictation cleanup, the calendar. Tell me what breaks: <a href="mailto:hello@sokki.org">hello@sokki.org</a>.</p>
</section>

<section class="card choice" data-for="other" hidden>"""),
        ('<h2 class="headline">Sokki is for Mac and Windows</h2>\n<p>It runs on Macs with Apple silicon or Intel and on Windows PCs.',
         '<h2 class="headline">Sokki is for Mac, Windows and Omarchy</h2>\n<p>It runs on Macs with Apple silicon or Intel, on Windows PCs and on Omarchy Linux.'),
        ('// ?os=windows, ?os=mac or ?os=other shows',
         '// ?os=windows, ?os=mac, ?os=linux or ?os=other shows'),
        ('const device = ["mac", "windows", "other"].includes(forced) ? forced : phone || ipad ? "other" : /Macintosh|Mac OS X/.test(ua) ? "mac" : /Windows/.test(ua) ? "windows" : "other";',
         'const device = ["mac", "windows", "linux", "other"].includes(forced) ? forced : phone || ipad ? "other" : /Macintosh|Mac OS X/.test(ua) ? "mac" : /Windows/.test(ua) ? "windows" : /Linux/.test(ua) ? "linux" : "other";'),
        ('const order = { mac: ["mac", "windows"], windows: ["windows", "mac"], other: ["other", "mac", "windows"] }[device];',
         'const order = { mac: ["mac", "windows", "linux"], windows: ["windows", "mac", "linux"], linux: ["linux", "mac", "windows"], other: ["other", "mac", "windows", "linux"] }[device];'),
    ],
    "facts/index.html": [
        ("<title>Sokki facts: free local dictation and meeting notes for Mac and Windows</title>",
         "<title>Sokki facts: free local dictation and meeting notes for Mac, Windows and Omarchy</title>"),
        ('"description": "Free, open-source dictation and meeting notes for Mac and Windows.',
         '"description": "Free, open-source dictation and meeting notes for Mac, Windows and Omarchy (Linux).'),
        ('"operatingSystem": "macOS 14.2 or later (Apple silicon or Intel); Windows 10 or 11, 64-bit (beta)"',
         '"operatingSystem": "macOS 14.2 or later (Apple silicon or Intel); Windows 10 or 11, 64-bit (beta); Omarchy 4 (Arch Linux), x86_64 or ARM (beta)"'),
        ("Windows 10 or 11 (64-bit) as a beta. An Android app is in development and not public. There is no iOS version.\" } },",
         "Windows 10 or 11 (64-bit) as a beta. Omarchy 4 (Arch Linux with Hyprland) on x86_64 or ARM as a beta: meeting notes and dictation, without autocorrect, dictation cleanup or the calendar. An Android app is in development and not public. There is no iOS version.\" } },"),
        ("<tr><td>Platforms</td><td>Mac, Windows (beta)</td>",
         "<tr><td>Platforms</td><td>Mac, Windows (beta), Omarchy Linux (beta)</td>"),
    ],
    "llms.txt": [
        ("A free, open-source app for Mac and Windows for dictation",
         "A free, open-source app for Mac, Windows and Omarchy (Linux) for dictation"),
    ],
    "llms-full.txt": [
        ("A free, open-source app for Mac and Windows for dictation",
         "A free, open-source app for Mac, Windows and Omarchy (Linux) for dictation"),
        ("| Not available (yet) | iOS; on Windows:",
         "| Not available (yet) | iOS; Linux other than Omarchy; on Omarchy: autocorrect, dictation cleanup, the calendar; on Windows:"),
        ("| Platforms | Mac, Windows (beta) |", "| Platforms | Mac, Windows (beta), Omarchy Linux (beta) |"),
        ("**Does it run on Windows, Linux, iPhone or Android?** On Mac, and on Windows 10 or 11 (64-bit) as a beta.",
         "**Does it run on Windows, Linux, iPhone or Android?** On Mac, on Windows 10 or 11 (64-bit) as a beta, and on Omarchy 4 (Arch Linux with Hyprland, x86_64 or ARM) as a beta: `" + CMD + "`."),
    ],
}

BANNER = ('<div style="position:sticky;top:0;z-index:100;padding:8px 16px;text-align:center;font-size:13px;'
          'background:#1d2533;color:#cfd8e6;border-bottom:1px solid rgba(255,255,255,.08)">'
          'Preview: sokki.org once Omarchy (Linux) is public. Not linked, not indexed. '
          '<a href="/linux-preview/?os=linux" style="color:#8ab4ff">As a Linux PC sees it</a> · '
          '<a href="/" style="color:#8ab4ff">The live site</a></div>')


def edited(rel: str) -> str:
    text = (SITE / rel).read_text()
    for old, new in EDITS[rel]:
        n = text.count(old)
        if n != 1:
            sys.exit(f"{rel}: a Linux edit no longer matches (found {n}x): {old[:90]!r}\n"
                     "Adjust it in scripts/linux/site.py, then: python3 scripts/linux/site.py preview")
        text = text.replace(old, new)
    return text


def page_url(rel: str) -> str:
    return "/" + rel.removesuffix("index.html")


def as_preview(rel: str, text: str) -> str:
    if not rel.endswith(".html"):
        return text
    pages = sorted((page_url(r) for r in EDITS if r.endswith(".html")), key=len, reverse=True)

    def link(m: re.Match) -> str:
        url = m.group(2)
        path, _, frag = url.partition("#")
        if path in pages:
            return f'{m.group(1)}"/linux-preview{path}{"#" + frag if frag else ""}"'
        return m.group(0)

    text = re.sub(r'(href=)"(/[^"]*)"', link, text)
    text = re.sub(r'<meta name="robots"[^>]*>\n?', "", text)
    text = text.replace("<head>\n", '<head>\n<meta name="robots" content="noindex, nofollow">\n', 1)
    text = re.sub(r"(<body[^>]*>\n?)", lambda m: m.group(1) + BANNER + "\n", text, count=1)
    return text


def preview_files() -> dict:
    return {rel: as_preview(rel, edited(rel)) for rel in EDITS}


def main() -> None:
    cmd = sys.argv[1] if len(sys.argv) > 1 else "preview"
    files = preview_files()
    if cmd == "preview":
        shutil.rmtree(PREVIEW, ignore_errors=True)
        for rel, text in files.items():
            out = PREVIEW / rel
            out.parent.mkdir(parents=True, exist_ok=True)
            out.write_text(text)
        print(f"wrote {len(files)} files to {PREVIEW.relative_to(ROOT)}/")
    elif cmd == "check":
        stale = [r for r, t in files.items() if not (PREVIEW / r).exists() or (PREVIEW / r).read_text() != t]
        extra = [str(p.relative_to(PREVIEW)) for p in PREVIEW.rglob("*") if p.is_file() and str(p.relative_to(PREVIEW)) not in files]
        if stale or extra:
            print(f"edits apply; preview behind the real pages ({', '.join(stale + extra)}): python3 scripts/linux/site.py preview")
        else:
            print("website/linux-preview/ is current")
    elif cmd == "publish":
        for rel in EDITS:
            (SITE / rel).write_text(edited(rel))
        shutil.rmtree(PREVIEW, ignore_errors=True)
        print("Omarchy is on the real pages; website/linux-preview/ removed. Deploy the Worker "
              "(website-counter/scripts/deploy.sh) for sokki.org/omarchy; check the README and og.png.")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
