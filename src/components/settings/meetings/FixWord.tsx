import React, { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, Pencil } from "lucide-react";
import { commands, type WordPlaces } from "@/bindings";
import { Kbd, useKeyNames } from "@/components/ui/Kbd";
import { useHovered, useHoverTimer } from "@/lib/hoverTimer";
import { keycapLabels } from "@/lib/utils/keyboard";
import { useOsType } from "@/hooks/useOsType";
import { notify } from "@/stores/noticeStore";
import { openSettingsPage } from "@/components/settings/sokki/settingsPages";

/**
 * Correcting a misheard word where you read it (card fix-word-in-place,
 * Robin 16.12.2026: design A, "click fixes, the time mark jumps"). A word
 * under the mouse gets a dotted line; a click opens the field at the word,
 * with the other forms the recognition heard ticked. "Everywhere" (Enter)
 * writes it right in this meeting and the older ones and teaches the
 * Wörterbuch ("heard as"), "Only here" changes the one place. The summary
 * is not written again. Selecting 1–3 words still offers "Correct ⌘E", a
 * right-click opens the field too. The same layer serves one dictation.
 */

/** A meeting's note changed on disk; `useMeetingNote` reloads it. */
export const NOTE_CHANGED = "sokki-note-changed";
/** The field opened: a cited point closes its quote. */
export const FIX_OPENED = "sokki-fix-opened";

type Part = "summary" | "transcript";

interface Picked {
  word: string;
  part: Part;
  /** Index among the word's occurrences in its part, before this one; -1
   * while only pointed at (counted on the click). */
  index: number;
  rect: { x: number; y: number; w: number; h: number };
  /** In a summary point's quote, which closes when the card opens. */
  inQuote: boolean;
}

type Target =
  | { kind: "meeting"; id: string; transcript?: string }
  | { kind: "dictation"; id: number };

const isWordChar = (c: string | undefined) => !!c && /[\p{L}\p{N}_]/u.test(c);

/** Whole-word occurrences of `word` in `text`, as the backend counts them
 * (`meeting_core::fix_word`): as written, and with a capital at a sentence
 * start for a word in small letters. With `before`, only those that start
 * before that place. */
export function countWord(
  text: string,
  word: string,
  before = text.length,
): number {
  const forms = [word];
  const first = word.charAt(0);
  if (first && first !== first.toUpperCase())
    forms.push(first.toUpperCase() + word.slice(1));
  const at = new Set<number>();
  for (const f of forms) {
    let i = text.indexOf(f);
    while (i !== -1) {
      if (
        i < before &&
        !isWordChar(text[i - 1]) &&
        !isWordChar(text[i + f.length])
      )
        at.add(i);
      i = text.indexOf(f, i + 1);
    }
  }
  return at.size;
}

const partOf = (n: Node | null) =>
  (n instanceof Element ? n : n?.parentElement)?.closest<HTMLElement>(
    "[data-fix-part]",
  ) ?? null;

/** Inside a part but not its text: a time mark and its tip, a quote open
 * over it, decoration. The backend's note has none of them. */
const NOT_TEXT =
  "[data-cite-mark], [data-cite-tip], [data-quote], [aria-hidden=true]";

/** The text of `box` a reader sees before `range` starts. */
function textBefore(box: HTMLElement, range: Range): string {
  const at = document.createRange();
  at.setStart(range.startContainer, range.startOffset);
  let out = "";
  const w = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
  while (w.nextNode()) {
    const n = w.currentNode as Text;
    if (at.comparePoint(n, 0) > 0) break;
    const skip = n.parentElement?.closest(NOT_TEXT);
    // A skipped bit still parts the words around it.
    if (partOf(n) !== box || (skip && skip !== box && box.contains(skip))) {
      out += " ";
      continue;
    }
    out +=
      n === range.startContainer ? n.data.slice(0, range.startOffset) : n.data;
  }
  return out;
}

/** The word `range` holds, if it is one to correct: 1–3 words, no line
 * break, letters in it, inside one part of `root`. With `withIndex`, which
 * of the word's places it is, as the backend counts them; `transcript`
 * counts the places before a quoted line (`data-fix-line`), its
 * "[06:40] Lena: " (`data-fix-lead`) included. */
function pickFromRange(
  root: HTMLElement,
  range: Range,
  transcript?: string,
  withIndex = true,
): Picked | null {
  const raw = range.toString();
  const word = raw.trim();
  if (
    !word ||
    word.length > 40 ||
    /\n/.test(word) ||
    word.split(/\s+/).length > 3 ||
    !/\p{L}/u.test(word)
  )
    return null;
  const box = partOf(range.startContainer);
  if (!box || box !== partOf(range.endContainer) || !root.contains(box))
    return null;
  let index = -1;
  if (withIndex) {
    const lead = raw.length - raw.trimStart().length;
    // With the word itself, for a place that runs into it ("ja ja ja").
    const text = textBefore(box, range) + raw.slice(0, lead);
    index = countWord(text + word, word, text.length);
    const line = box.dataset.fixLine;
    if (line !== undefined && transcript !== undefined) {
      const lines = transcript.split("\n");
      const n = Number(line);
      const speaker = (lines[n] ?? "").slice(0, Number(box.dataset.fixLead));
      index += countWord([...lines.slice(0, n), speaker].join("\n"), word);
    }
  }
  const r = range.getBoundingClientRect();
  return {
    word,
    part: box.dataset.fixPart as Part,
    index,
    rect: { x: r.left, y: r.top, w: r.width, h: r.height },
    inQuote: !!box.closest("[data-quote]"),
  };
}

function pickFromSelection(
  root: HTMLElement,
  transcript?: string,
): Picked | null {
  const sel = window.getSelection();
  if (!sel || sel.rangeCount === 0 || sel.isCollapsed) return null;
  return pickFromRange(root, sel.getRangeAt(0), transcript);
}

/** Things a click keeps for itself: buttons, links, the time marks. */
const OWN_CLICK = "button, a, input, textarea, [role=button], [data-no-fix]";

/** The word under the pointer, as a range. */
function wordAt(x: number, y: number): Range | null {
  const pos = document.caretRangeFromPoint?.(x, y);
  if (!pos || pos.startContainer.nodeType !== Node.TEXT_NODE) return null;
  const text = pos.startContainer.textContent ?? "";
  let a = pos.startOffset;
  let b = pos.startOffset;
  while (a > 0 && isWordChar(text[a - 1])) a--;
  while (b < text.length && isWordChar(text[b])) b++;
  if (a === b) return null;
  const r = document.createRange();
  r.setStart(pos.startContainer, a);
  r.setEnd(pos.startContainer, b);
  // caretRangeFromPoint answers the nearest letter, also beside the text:
  // only a pointer on the word itself counts.
  const box = r.getBoundingClientRect();
  if (x < box.left - 1 || x > box.right + 1 || y < box.top || y > box.bottom)
    return null;
  return r;
}

/** Selects the word under the pointer (for a right-click). */
function selectWordAt(x: number, y: number) {
  const r = wordAt(x, y);
  if (!r) return;
  const sel = window.getSelection();
  sel?.removeAllRanges();
  sel?.addRange(r);
}

const CARD_W = 372;
const HINT_DELAY_MS = 500;

export const FixWordLayer: React.FC<{
  meetingId?: string;
  /** The meeting's transcript, for a word in a quoted passage. */
  transcript?: string;
  /** A dictation instead of a meeting. */
  dictationId?: number;
  className?: string;
  children: React.ReactNode;
}> = ({ meetingId, transcript, dictationId, className, children }) => {
  const target: Target | null =
    dictationId !== undefined
      ? { kind: "dictation", id: dictationId }
      : meetingId
        ? { kind: "meeting", id: meetingId, transcript }
        : null;
  const targetKey = target ? `${target.kind}:${target.id}` : "";
  const { t } = useTranslation();
  const os = useOsType();
  const keys = useKeyNames();
  const fixKey = keycapLabels(os === "macos" ? "command+e" : "ctrl+e", os).join(
    os === "macos" ? "" : "+",
  );
  const root = useRef<HTMLDivElement>(null);
  const [picked, setPicked] = useState<Picked | null>(null);
  const [card, setCard] = useState<Picked | null>(null);
  const [hover, setHover] = useState<Picked | null>(null);
  const [hint, setHint] = useState(false);
  const hintTimer = useRef<number | undefined>(undefined);
  const [done, setDone] = useState<{
    text: string;
    undo: number;
    rule: boolean;
  } | null>(null);

  const refresh = useCallback(() => {
    if (card || !root.current) return;
    // One layer per dictation in the history: a selection elsewhere costs
    // each of them one check.
    const at = window.getSelection()?.anchorNode;
    if (!at || !root.current.contains(at)) return setPicked(null);
    setPicked(pickFromSelection(root.current, transcript));
  }, [card, transcript]);

  useEffect(() => {
    document.addEventListener("selectionchange", refresh);
    return () => document.removeEventListener("selectionchange", refresh);
  }, [refresh]);
  useEffect(() => {
    setPicked(null);
    setCard(null);
    setDone(null);
    setHover(null);
  }, [targetKey]);
  // The bar, line and card sit where the word was; scrolling moves it away.
  useEffect(() => {
    const away = () => {
      setPicked(null);
      setHover(null);
      setCard(null);
    };
    const sc = root.current?.closest(".overflow-y-auto");
    sc?.addEventListener("scroll", away, { passive: true });
    return () => sc?.removeEventListener("scroll", away);
  }, [targetKey]);
  useEffect(() => () => window.clearTimeout(hintTimer.current), []);

  const openAt = useCallback((p: Picked) => {
    setCard(p);
    setPicked(null);
    setHover(null);
    window.dispatchEvent(new CustomEvent(FIX_OPENED));
  }, []);

  const open = useCallback(() => {
    const p = root.current && pickFromSelection(root.current, transcript);
    if (p) openAt(p);
  }, [openAt, transcript]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = os === "macos" ? e.metaKey : e.ctrlKey;
      if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "e") {
        if (root.current && pickFromSelection(root.current, transcript)) {
          e.preventDefault();
          open();
        }
      }
      if (
        mod &&
        !e.shiftKey &&
        e.key.toLowerCase() === "z" &&
        done &&
        !(e.target instanceof HTMLInputElement) &&
        !(e.target instanceof HTMLTextAreaElement)
      ) {
        e.preventDefault();
        void undo(done.undo);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  // The "fixed" bar with its Undo goes after 8 s, standing still while the
  // mouse is on it (`@/lib/hoverTimer`).
  const [doneHovered, doneHover] = useHovered();
  useHoverTimer(done, 8000, doneHovered, () => setDone(null));

  const changed = () => {
    if (target?.kind === "meeting")
      window.dispatchEvent(
        new CustomEvent(NOTE_CHANGED, { detail: target.id }),
      );
  };

  const undo = async (id: number) => {
    const r = await commands.undoFixMeetingWord(id);
    // A failed Undo stays in the bar to try again.
    if (r.status === "error")
      return notify({ title: t("meetings.fixWord.failed"), detail: r.error });
    setDone(null);
    if (r.data) notify({ title: t("meetings.fixWord.textStayed") });
    changed();
  };

  /** The word under the pointer, if a click there would open the field. */
  const pointed = (e: React.MouseEvent, withIndex = true): Picked | null => {
    const el = e.target as HTMLElement;
    if (!root.current || el.closest(OWN_CLICK)) return null;
    if (!el.closest("[data-fix-part]")) return null;
    const r = wordAt(e.clientX, e.clientY);
    return r && pickFromRange(root.current, r, transcript, withIndex);
  };

  const showHover = (p: Picked | null) => {
    const same =
      p &&
      hover &&
      p.word === hover.word &&
      p.rect.x === hover.rect.x &&
      p.rect.y === hover.rect.y;
    if (same) return;
    window.clearTimeout(hintTimer.current);
    setHint(false);
    setHover(p);
    if (p)
      hintTimer.current = window.setTimeout(() => setHint(true), HINT_DELAY_MS);
  };

  // The same element either way, so the text keeps its node when a
  // dictation gets its id (after a retry).
  if (!target) return <div className={className}>{children}</div>;

  return (
    <div
      ref={root}
      className={className}
      style={{ cursor: hover ? "pointer" : undefined }}
      onMouseMove={(e) => {
        if (card || e.buttons) return showHover(null);
        showHover(pointed(e, false));
      }}
      onMouseLeave={() => showHover(null)}
      onClick={(e) => {
        if (e.button !== 0 || e.detail > 1) return;
        const sel = window.getSelection();
        // Selecting to copy is no click on a word.
        if (sel && !sel.isCollapsed && sel.toString().trim()) return;
        const p = pointed(e);
        if (p) openAt(p);
      }}
      onDoubleClick={() => {
        // A double click selects the word, as always (to copy it).
        setCard(null);
      }}
      onContextMenu={(e) => {
        const el = e.target as HTMLElement;
        if (!el.closest("[data-fix-part]")) return;
        const sel = window.getSelection();
        if (!sel || sel.isCollapsed) selectWordAt(e.clientX, e.clientY);
        if (root.current && pickFromSelection(root.current, transcript)) {
          e.preventDefault();
          open();
        }
      }}
    >
      {children}
      {hover && !card && (
        <>
          <div
            aria-hidden="true"
            data-fix-hover
            className="fixed z-30 pointer-events-none border-b-[1.5px] border-dotted border-logo-primary"
            style={{
              left: hover.rect.x,
              top: hover.rect.y + hover.rect.h - 1,
              width: hover.rect.w,
            }}
          />
          {hint && (
            <div
              role="tooltip"
              data-fix-hint
              className="fixed z-40 pointer-events-none inline-flex items-center gap-1.5 h-[26px] rounded-[7px] border border-line bg-background px-2 text-[12px] font-medium text-text shadow-[0_4px_12px_rgba(0,0,0,0.25)] whitespace-nowrap"
              style={{
                left: Math.max(8, hover.rect.x - 6),
                top: Math.max(8, hover.rect.y - 32),
              }}
            >
              <Pencil width={12} height={12} aria-hidden="true" />
              {t("meetings.fixWord.hint")}
            </div>
          )}
        </>
      )}
      {picked && !card && (
        <div
          data-fix-bar
          className="fixed z-40 flex items-center rounded-[10px] border border-line bg-background p-1 shadow-[0_8px_24px_rgba(0,0,0,0.28)]"
          style={{
            left: Math.max(8, picked.rect.x - 4),
            top: Math.max(8, picked.rect.y - 40),
          }}
        >
          <button
            type="button"
            onMouseDown={(e) => e.preventDefault()}
            onClick={open}
            className="h-7 inline-flex items-center gap-1.5 rounded-[7px] px-2.5 text-[13px] font-medium text-text hover:bg-wash cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
          >
            <Pencil width={13} height={13} aria-hidden="true" />
            {t("meetings.fixWord.fix")}
            <Kbd>{fixKey}</Kbd>
          </button>
        </div>
      )}
      {card && !card.inQuote && (
        // The word stays marked while the card has the focus (a quote
        // closes for the card: nothing to mark there).
        <div
          aria-hidden="true"
          className="fixed z-30 pointer-events-none rounded-[3px] bg-logo-primary/30"
          style={{
            left: card.rect.x - 1,
            top: card.rect.y,
            width: card.rect.w + 2,
            height: card.rect.h,
          }}
        />
      )}
      {card && (
        <FixCard
          target={target}
          picked={card}
          enter={keys.enter}
          onClose={() => setCard(null)}
          onDone={(text, id, rule) => {
            setCard(null);
            window.getSelection()?.removeAllRanges();
            setDone({ text, undo: id, rule });
            changed();
          }}
        />
      )}
      {done && (
        <div
          role="status"
          data-fix-done
          {...doneHover}
          className="fixed z-40 bottom-[64px] flex items-center gap-3 rounded-xl border border-line bg-background py-2 pl-3.5 pr-2 text-[13px] text-text shadow-[0_8px_24px_rgba(0,0,0,0.28)]"
          style={{ left: root.current?.getBoundingClientRect().left ?? 0 }}
        >
          <span className="size-4 rounded-full bg-[var(--color-success,#4caf7a)] grid place-items-center">
            <Check width={11} height={11} className="text-background" />
          </span>
          <span>{done.text}</span>
          <button
            type="button"
            onClick={() => void undo(done.undo)}
            className="h-6 inline-flex items-center gap-1.5 rounded-md px-2 text-[12px] font-medium text-ink-2 hover:bg-wash hover:text-text cursor-pointer"
          >
            {t("meetings.fixWord.undo")}
            <Kbd>{os === "macos" ? "⌘Z" : "Ctrl+Z"}</Kbd>
          </button>
          {done.rule && (
            <button
              type="button"
              data-fix-rule
              onClick={() => {
                setDone(null);
                openSettingsPage({ page: "vocabulary" });
              }}
              className="h-6 inline-flex items-center rounded-md px-2 text-[12px] font-medium text-accent-ink hover:bg-wash cursor-pointer"
            >
              {t("meetings.fixWord.seeRule")}
            </button>
          )}
        </div>
      )}
    </div>
  );
};

const FixCard: React.FC<{
  target: Target;
  picked: Picked;
  enter: string;
  onClose: () => void;
  onDone: (text: string, undo: number, rule: boolean) => void;
}> = ({ target, picked, enter, onClose, onDone }) => {
  const { t } = useTranslation();
  const [to, setTo] = useState(picked.word);
  const [places, setPlaces] = useState<WordPlaces | null>(null);
  /** Heard forms left unticked: the unsure ones, until the person ticks
   * them, and any sure one the person unticks. */
  const [off, setOff] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const card = useRef<HTMLFormElement>(null);

  useEffect(() => {
    input.current?.select();
    let live = true;
    const ask =
      target.kind === "meeting"
        ? commands.meetingWordPlaces(target.id, picked.word)
        : commands.dictationWordPlaces(target.id, picked.word);
    void ask.then((r) => {
      if (!live || r.status !== "ok") return;
      setPlaces(r.data);
      setOff(
        new Set(r.data.variants.filter((v) => !v.sure).map((v) => v.word)),
      );
    });
    return () => {
      live = false;
    };
  }, [target.kind, target.id, picked.word]);

  useEffect(() => {
    const away = (e: MouseEvent) => {
      if (card.current && !card.current.contains(e.target as Node)) onClose();
    };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [onClose]);

  // A word the Mac knows ("Kosten") may be right elsewhere: Enter changes
  // only this place and teaches nothing.
  const common = !!places?.common_word;
  const variants = places?.variants ?? [];
  const ticked = variants.filter((v) => !off.has(v.word));
  const hereCount = places
    ? places.title +
      places.summary +
      places.transcript +
      ticked.reduce((n, v) => n + v.count, 0)
    : 0;
  // Older meetings: the word and the ticked forms only, as Überall sends.
  const older = (places?.others ?? []).map((o) => ({
    id: o.id,
    n:
      o.count +
      variants.reduce(
        (sum, v, i) => sum + (off.has(v.word) ? 0 : (o.variants[i] ?? 0)),
        0,
      ),
  }));
  const olderCount = older.reduce((n, o) => n + o.n, 0);
  const goal = to.trim();
  // Clicked on the right word already ("Lumara"): Überall still writes
  // its ticked heard forms right; Nur hier has nothing to change.
  // Überall waits for the places: they say whether the word is a common
  // one (then Enter is Nur hier) and what else changes.
  const okHere = !!goal && goal !== picked.word && !busy;
  const okAll = !!places && (okHere || (!!goal && !busy && ticked.length > 0));

  const submit = async (everywhere: boolean) => {
    if (!(everywhere ? okAll : okHere)) return;
    setBusy(true);
    const t0 = performance.now();
    const forms = everywhere ? ticked.map((v) => v.word) : [];
    const r =
      target.kind === "meeting"
        ? await commands.fixMeetingWord({
            id: target.id,
            from: picked.word,
            to: goal,
            only: everywhere
              ? null
              : { part: picked.part, index: picked.index },
            also: everywhere
              ? older.filter((o) => o.n > 0).map((o) => o.id)
              : [],
            dictionary: everywhere,
            variants: forms,
          })
        : await commands.fixDictationWord({
            id: target.id,
            from: picked.word,
            to: goal,
            only: everywhere ? null : picked.index,
            dictionary: everywhere,
            variants: forms,
          });
    console.debug(`fix word: ${Math.round(performance.now() - t0)} ms`);
    setBusy(false);
    if (r.status === "error") {
      notify({ title: t("meetings.fixWord.failed"), detail: r.error });
      onClose();
      return;
    }
    const n = r.data.changed;
    const text =
      r.data.meetings > 1
        ? t("meetings.fixWord.doneMany", {
            count: n,
            word: goal,
            meetings: r.data.meetings,
          })
        : t("meetings.fixWord.done", { count: n, word: goal });
    onDone(
      everywhere ? `${text} · ${t("meetings.fixWord.fromNow")}` : text,
      r.data.undo,
      everywhere,
    );
  };

  const left = Math.min(
    Math.max(8, picked.rect.x - 10),
    window.innerWidth - CARD_W - 8,
  );
  const below = picked.rect.y + picked.rect.h + 8;
  const top =
    below + 260 > window.innerHeight ? Math.max(8, picked.rect.y - 268) : below;

  const line = !places
    ? "…"
    : common
      ? t("meetings.fixWord.common")
      : [
          target.kind === "meeting"
            ? t("meetings.fixWord.hereCount", { count: hereCount })
            : t("meetings.fixWord.dictationCount", { count: hereCount }),
          olderCount
            ? t("meetings.fixWord.olderCount", { count: olderCount })
            : null,
          t("meetings.fixWord.fromNow"),
        ]
          .filter(Boolean)
          .join(" · ");

  const btn =
    "h-7 inline-flex items-center gap-2 rounded-[8px] text-[13px] font-medium cursor-pointer disabled:opacity-50 disabled:cursor-default focus:outline-none focus-visible:ring-2 focus-visible:ring-logo-primary";
  const primary = `${btn} ps-3 pe-1.5 text-white bg-background-ui hover:bg-background-ui-hover`;
  const secondary = `${btn} px-3 text-text bg-wash hover:bg-line`;

  return (
    <form
      ref={card}
      data-fix-card
      onSubmit={(e) => {
        e.preventDefault();
        if (places) void submit(!common);
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          onClose();
        }
      }}
      className="fixed z-50 flex flex-col gap-2.5 rounded-xl border border-line bg-background p-3.5 shadow-[0_12px_32px_rgba(0,0,0,0.35)]"
      style={{ left, top, width: CARD_W }}
    >
      <div className="text-[11px] font-semibold uppercase tracking-wide text-ink-3">
        {t("meetings.fixWord.title", { word: picked.word })}
      </div>
      <input
        ref={input}
        value={to}
        onChange={(e) => setTo(e.target.value)}
        aria-label={t("meetings.fixWord.field")}
        spellCheck={false}
        className="h-8 rounded-lg border border-logo-primary/70 bg-wash px-2.5 text-[14px] text-text focus:outline-none focus:ring-2 focus:ring-logo-primary/30"
      />
      {variants.length > 0 && (
        <div className="flex flex-col gap-1.5" data-fix-variants>
          <span className="text-[13px] text-ink-2">
            {t("meetings.fixWord.heardToo")}
          </span>
          <div className="flex flex-wrap gap-1.5">
            {variants.map((v) => {
              const on = !off.has(v.word);
              return (
                <button
                  key={v.word}
                  type="button"
                  aria-pressed={on}
                  // The field keeps the focus: Enter still applies.
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() =>
                    setOff((s) => {
                      const n = new Set(s);
                      if (on) n.add(v.word);
                      else n.delete(v.word);
                      return n;
                    })
                  }
                  className={`h-[22px] inline-flex items-center gap-1 rounded-full px-2 text-[12px] cursor-pointer ${
                    on
                      ? "bg-logo-primary/15 text-text"
                      : "border border-line text-ink-2"
                  }`}
                >
                  {on && (
                    <Check
                      width={11}
                      height={11}
                      className="text-logo-primary"
                      aria-hidden="true"
                    />
                  )}
                  {v.word} {v.count}×
                </button>
              );
            })}
          </div>
        </div>
      )}
      <div className="text-[12px] leading-4 text-ink-3" data-fix-line>
        {line}
      </div>
      <div className="flex justify-end gap-2 pt-0.5">
        {common ? (
          <>
            <button
              type="button"
              disabled={!okAll}
              onClick={() => void submit(true)}
              className={secondary}
            >
              {t("meetings.fixWord.everywhere")}
            </button>
            <button type="submit" disabled={!okHere} className={primary}>
              {t("meetings.fixWord.onlyHere")}
              <Kbd onFill>{enter}</Kbd>
            </button>
          </>
        ) : (
          <>
            <button
              type="button"
              disabled={!okHere}
              onClick={() => void submit(false)}
              className={secondary}
            >
              {t("meetings.fixWord.onlyHere")}
            </button>
            <button type="submit" disabled={!okAll} className={primary}>
              {t("meetings.fixWord.everywhere")}
              <Kbd onFill>{enter}</Kbd>
            </button>
          </>
        )}
      </div>
    </form>
  );
};
