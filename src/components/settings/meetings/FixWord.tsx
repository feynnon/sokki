import React, { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, Pencil } from "lucide-react";
import { commands, type WordPlaces } from "@/bindings";
import { Kbd, useKeyNames } from "@/components/ui/Kbd";
import { useHovered, useHoverTimer } from "@/lib/hoverTimer";
import { keycapLabels } from "@/lib/utils/keyboard";
import { useOsType } from "@/hooks/useOsType";
import { notify } from "@/stores/noticeStore";

/**
 * Correcting a misheard word in a meeting (card fix-word-in-meeting, design
 * A): select a word in the summary or transcript (or right-click it), then
 * "Correct ⌘E". A card asks where it applies: this meeting, other meetings,
 * the Wörterbuch. Sokki replaces the text (the summary is not written
 * again) and offers Undo.
 */

/** A meeting's note changed on disk; `useMeetingNote` reloads it. */
export const NOTE_CHANGED = "sokki-note-changed";

type Part = "summary" | "transcript";

interface Picked {
  word: string;
  part: Part;
  /** Index among the word's occurrences in its part, before this one. */
  index: number;
  rect: { x: number; y: number; w: number; h: number };
}

const isWordChar = (c: string | undefined) => !!c && /[\p{L}\p{N}_]/u.test(c);

/** Whole-word occurrences of `word` in `text`, as the backend counts them
 * (`meeting_core::fix_word`): as written, and with a capital at a sentence
 * start for a word in small letters. */
export function countWord(text: string, word: string): number {
  const forms = [word];
  const first = word.charAt(0);
  if (first && first !== first.toUpperCase())
    forms.push(first.toUpperCase() + word.slice(1));
  const at = new Set<number>();
  for (const f of forms) {
    let i = text.indexOf(f);
    while (i !== -1) {
      if (!isWordChar(text[i - 1]) && !isWordChar(text[i + f.length]))
        at.add(i);
      i = text.indexOf(f, i + 1);
    }
  }
  return at.size;
}

/** The word the selection holds, if it is one to correct: 1–3 words, no
 * line break, letters in it. */
function pickFromSelection(root: HTMLElement): Picked | null {
  const sel = window.getSelection();
  if (!sel || sel.rangeCount === 0 || sel.isCollapsed) return null;
  const range = sel.getRangeAt(0);
  const raw = sel.toString();
  const word = raw.trim();
  if (
    !word ||
    word.length > 40 ||
    /\n/.test(word) ||
    word.split(/\s+/).length > 3 ||
    !/\p{L}/u.test(word)
  )
    return null;
  const partOf = (n: Node | null) =>
    (n instanceof Element ? n : n?.parentElement)?.closest<HTMLElement>(
      "[data-fix-part]",
    ) ?? null;
  const box = partOf(range.startContainer);
  if (!box || box !== partOf(range.endContainer) || !root.contains(box))
    return null;
  // Where the trimmed word starts, to count the ones before it.
  const before = document.createRange();
  before.setStart(box, 0);
  before.setEnd(range.startContainer, range.startOffset);
  const lead = raw.length - raw.trimStart().length;
  const r = range.getBoundingClientRect();
  return {
    word,
    part: box.dataset.fixPart as Part,
    index: countWord(before.toString() + raw.slice(0, lead), word),
    rect: { x: r.left, y: r.top, w: r.width, h: r.height },
  };
}

/** Selects the word under the pointer (for a right-click). */
function selectWordAt(x: number, y: number) {
  const pos = document.caretRangeFromPoint?.(x, y);
  if (!pos || pos.startContainer.nodeType !== Node.TEXT_NODE) return;
  const text = pos.startContainer.textContent ?? "";
  let a = pos.startOffset;
  let b = pos.startOffset;
  while (a > 0 && isWordChar(text[a - 1])) a--;
  while (b < text.length && isWordChar(text[b])) b++;
  if (a === b) return;
  const r = document.createRange();
  r.setStart(pos.startContainer, a);
  r.setEnd(pos.startContainer, b);
  const sel = window.getSelection();
  sel?.removeAllRanges();
  sel?.addRange(r);
}

const CARD_W = 360;

export const FixWordLayer: React.FC<{
  meetingId: string;
  children: React.ReactNode;
}> = ({ meetingId, children }) => {
  const { t } = useTranslation();
  const os = useOsType();
  const keys = useKeyNames();
  const fixKey = keycapLabels(os === "macos" ? "command+e" : "ctrl+e", os).join(
    os === "macos" ? "" : "+",
  );
  const root = useRef<HTMLDivElement>(null);
  const [picked, setPicked] = useState<Picked | null>(null);
  const [card, setCard] = useState<Picked | null>(null);
  const [done, setDone] = useState<{
    text: string;
    undo: number;
  } | null>(null);

  const refresh = useCallback(() => {
    if (card || !root.current) return;
    setPicked(pickFromSelection(root.current));
  }, [card]);

  useEffect(() => {
    document.addEventListener("selectionchange", refresh);
    return () => document.removeEventListener("selectionchange", refresh);
  }, [refresh]);
  useEffect(() => {
    setPicked(null);
    setCard(null);
    setDone(null);
  }, [meetingId]);
  // The bar and card sit where the word was; scrolling moves the word away.
  useEffect(() => {
    const away = () => setPicked(null);
    const sc = root.current?.closest(".overflow-y-auto");
    sc?.addEventListener("scroll", away, { passive: true });
    return () => sc?.removeEventListener("scroll", away);
  }, []);

  const open = useCallback(() => {
    const p = root.current && pickFromSelection(root.current);
    if (p) {
      setCard(p);
      setPicked(null);
    }
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = os === "macos" ? e.metaKey : e.ctrlKey;
      if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "e") {
        if (root.current && pickFromSelection(root.current)) {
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

  const changed = () =>
    window.dispatchEvent(new CustomEvent(NOTE_CHANGED, { detail: meetingId }));

  const undo = async (id: number) => {
    setDone(null);
    const r = await commands.undoFixMeetingWord(id);
    if (r.status === "error")
      notify({ title: t("meetings.fixWord.failed"), detail: r.error });
    changed();
  };

  return (
    <div
      ref={root}
      onContextMenu={(e) => {
        const target = e.target as HTMLElement;
        if (!target.closest("[data-fix-part]")) return;
        const sel = window.getSelection();
        if (!sel || sel.isCollapsed) selectWordAt(e.clientX, e.clientY);
        if (root.current && pickFromSelection(root.current)) {
          e.preventDefault();
          open();
        }
      }}
    >
      {children}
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
      {card && (
        // The word stays marked while the card has the focus.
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
          meetingId={meetingId}
          picked={card}
          enter={keys.enter}
          onClose={() => setCard(null)}
          onDone={(text, id) => {
            setCard(null);
            window.getSelection()?.removeAllRanges();
            setDone({ text, undo: id });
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
        </div>
      )}
    </div>
  );
};

const Row: React.FC<{
  on: boolean;
  onChange: (v: boolean) => void;
  label: string;
  sub: string;
  name: string;
}> = ({ on, onChange, label, sub, name }) => (
  <label className="flex items-start gap-2.5 cursor-pointer text-[13px] leading-[18px]">
    <input
      type="checkbox"
      name={name}
      checked={on}
      onChange={(e) => onChange(e.target.checked)}
      className="mt-[2px] size-[15px] shrink-0 accent-[var(--color-logo-primary)] cursor-pointer"
    />
    <span className="flex flex-col">
      <span className="text-text">{label}</span>
      <span className="text-[12px] leading-4 text-ink-3">{sub}</span>
    </span>
  </label>
);

const FixCard: React.FC<{
  meetingId: string;
  picked: Picked;
  enter: string;
  onClose: () => void;
  onDone: (text: string, undo: number) => void;
}> = ({ meetingId, picked, enter, onClose, onDone }) => {
  const { t } = useTranslation();
  const [to, setTo] = useState(picked.word);
  const [places, setPlaces] = useState<WordPlaces | null>(null);
  const [here, setHere] = useState(true);
  // Robin (30 Nov): every box ticked by default.
  const [others, setOthers] = useState(true);
  const [dict, setDict] = useState(true);
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const card = useRef<HTMLFormElement>(null);

  useEffect(() => {
    input.current?.select();
    let live = true;
    void commands.meetingWordPlaces(meetingId, picked.word).then((r) => {
      if (!live || r.status !== "ok") return;
      setPlaces(r.data);
      // A word the Mac knows ("Kosten") may be right elsewhere: only here.
      if (r.data.common_word) {
        setHere(false);
        setOthers(false);
        setDict(false);
      }
    });
    return () => {
      live = false;
    };
  }, [meetingId, picked.word]);

  useEffect(() => {
    const away = (e: MouseEvent) => {
      if (card.current && !card.current.contains(e.target as Node)) onClose();
    };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [onClose]);

  const hereCount = places
    ? places.title + places.summary + places.transcript
    : 0;
  const where = places
    ? [
        places.title ? t("meetings.fixWord.partTitle") : null,
        places.summary ? t("meetings.fixWord.partSummary") : null,
        places.transcript ? t("meetings.fixWord.partTranscript") : null,
      ]
        .filter(Boolean)
        .join(", ")
    : "";
  const otherCount = places?.others.reduce((n, o) => n + o.count, 0) ?? 0;
  const target = to.trim();
  const ok = !!target && target !== picked.word && !busy;

  const submit = async () => {
    if (!ok) return;
    setBusy(true);
    const t0 = performance.now();
    const r = await commands.fixMeetingWord({
      id: meetingId,
      from: picked.word,
      to: target,
      only: here ? null : { part: picked.part, index: picked.index },
      also: others && places ? places.others.map((o) => o.id) : [],
      dictionary: dict,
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
            word: target,
            meetings: r.data.meetings,
          })
        : t("meetings.fixWord.done", { count: n, word: target });
    onDone(
      dict ? `${text} · ${t("meetings.fixWord.inDictionary")}` : text,
      r.data.undo,
    );
  };

  const left = Math.min(
    Math.max(8, picked.rect.x - 8),
    window.innerWidth - CARD_W - 8,
  );
  const below = picked.rect.y + picked.rect.h + 8;
  const top =
    below + 330 > window.innerHeight ? Math.max(8, picked.rect.y - 338) : below;

  return (
    <form
      ref={card}
      data-fix-card
      onSubmit={(e) => {
        e.preventDefault();
        void submit();
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          onClose();
        }
      }}
      className="fixed z-50 flex flex-col gap-3 rounded-xl border border-line bg-background p-3.5 shadow-[0_12px_32px_rgba(0,0,0,0.35)]"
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
      <Row
        name="here"
        on={here}
        onChange={setHere}
        label={t("meetings.fixWord.here")}
        sub={
          here
            ? places
              ? t("meetings.fixWord.hereSub", { count: hereCount, where })
              : "…"
            : t("meetings.fixWord.onlyThis")
        }
      />
      {places && places.others.length > 0 && (
        <Row
          name="others"
          on={others}
          onChange={setOthers}
          label={t("meetings.fixWord.others", { count: places.others.length })}
          sub={
            places.others.length === 1
              ? t("meetings.fixWord.othersOne", {
                  count: otherCount,
                  title: places.others[0].title,
                })
              : t("meetings.fixWord.othersSub", { count: otherCount })
          }
        />
      )}
      <Row
        name="dictionary"
        on={dict}
        onChange={setDict}
        label={t("meetings.fixWord.dictionary")}
        sub={t("meetings.fixWord.dictionarySub", {
          word: target || picked.word,
          heard: picked.word,
        })}
      />
      <div className="flex justify-end gap-2 pt-0.5">
        <button
          type="button"
          onClick={onClose}
          className="h-7 rounded-[7px] px-3 text-[13px] font-medium text-ink-2 hover:bg-wash hover:text-text cursor-pointer"
        >
          {t("meetings.fixWord.cancel")}
        </button>
        <button
          type="submit"
          disabled={!ok}
          className="h-7 ps-3 pe-1.5 inline-flex items-center gap-2 rounded-[8px] text-[13px] font-medium text-white bg-background-ui hover:bg-background-ui-hover cursor-pointer disabled:opacity-50 disabled:cursor-default focus:outline-none focus-visible:ring-2 focus-visible:ring-logo-primary"
        >
          {t("meetings.fixWord.apply")}
          <Kbd onFill>{enter}</Kbd>
        </button>
      </div>
    </form>
  );
};
