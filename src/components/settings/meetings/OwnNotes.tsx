import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { ArrowDown } from "lucide-react";
import {
  commands,
  type LiveLine,
  type LiveSpeaker,
  type MeetingRecord,
} from "@/bindings";
import { useSettingsStore } from "@/stores/settingsStore";
import { useFollowEnd } from "./followEnd";

/** Waits this long after the last key before saving (ms). */
const SAVE_DELAY = 400;

/** The person's own notes: a plain text field, saved as they type
 * (`meetings/<id>/notes.md`). */
export const NotesEditor: React.FC<{
  record: MeetingRecord;
  autoFocus?: boolean;
  /** Fewer rows when shown after the meeting. */
  minRows?: number;
  /** The grey text in the empty field. */
  placeholder?: string;
}> = ({ record, autoFocus, minRows = 12, placeholder }) => {
  const { t } = useTranslation();
  const [text, setText] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const area = useRef<HTMLTextAreaElement>(null);
  const pending = useRef<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const id = record.id;

  const flush = () => {
    if (timer.current) clearTimeout(timer.current);
    timer.current = null;
    const value = pending.current;
    pending.current = null;
    if (value === null) return;
    void commands.setMeetingNotes(id, value).then((r) => {
      setError(r.status === "error" ? r.error : null);
    });
  };

  useEffect(() => {
    let live = true;
    setText(null);
    void commands.getMeetingNotes(id).then((v) => {
      if (live) setText(v);
    });
    return () => {
      live = false;
      flush();
    };
  }, [id]);

  // Grows with its text; the page scrolls, not the field.
  useLayoutEffect(() => {
    const el = area.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${el.scrollHeight}px`;
  }, [text]);

  useEffect(() => {
    if (autoFocus && text !== null) area.current?.focus();
  }, [autoFocus, text !== null]);

  if (text === null) return null;
  return (
    <div className="flex flex-col gap-1">
      <textarea
        ref={area}
        data-own-notes
        value={text}
        rows={minRows}
        spellCheck
        aria-label={t("meetings.notes.label")}
        placeholder={placeholder ?? t("meetings.notes.placeholder")}
        onChange={(e) => {
          setText(e.target.value);
          pending.current = e.target.value;
          if (timer.current) clearTimeout(timer.current);
          timer.current = setTimeout(flush, SAVE_DELAY);
        }}
        onBlur={flush}
        className="w-full resize-none overflow-hidden bg-transparent text-[15px] leading-[26px] text-text placeholder:text-ink-3 focus:outline-none select-text"
      />
      {error && <p className="text-xs text-error select-text">{error}</p>}
    </div>
  );
};

function clock(s: number): string {
  const t = Math.max(0, Math.floor(s));
  const h = Math.floor(t / 3600);
  const m = Math.floor((t % 3600) / 60);
  const sec = String(t % 60).padStart(2, "0");
  return h
    ? `${h}:${String(m).padStart(2, "0")}:${sec}`
    : `${String(m).padStart(2, "0")}:${sec}`;
}

/** A live line's key: its track (from the speaker id, "mic:S1") and
 * start; two tracks can start a line at the same moment. */
const lineKey = (l: LiveLine) =>
  `${l.speaker?.id.split(":")[0] ?? ""}@${l.start_s}`;

/** How long a name that changed stays highlighted (ms). */
const CHANGED_MS = 2500;

/** A live line's speaker, as the finished transcript writes it ("Ich:",
 * "Speaker 2:"). A name Sortformer's live stream guessed is dotted, as
 * guessed names are on the speaker chips; one a later speaker window
 * changed is highlighted for a moment (design A, Robin 17.12.2026). */
export const LiveName: React.FC<{ speaker: LiveSpeaker; changed: boolean }> = ({
  speaker,
  changed,
}) => {
  const { t } = useTranslation();
  // Only the name: a line re-renders when it changes, not on any setting.
  const userName = useSettingsStore((s) => s.settings?.meetings?.user_name);
  const name = speaker.me
    ? userName || t("meetings.notes.me")
    : t("meetings.notes.speakerN", { n: speaker.number ?? 1 });
  return (
    <>
      <b
        data-live-speaker={speaker.sure ? "sure" : "guess"}
        title={speaker.sure ? undefined : t("meetings.notes.speakerGuess")}
        className={`font-semibold ${speaker.sure ? "text-text" : "text-ink-2 underline decoration-dotted decoration-[1.5px] underline-offset-[3px]"} ${changed ? "rounded-[3px] bg-[color-mix(in_srgb,var(--color-logo-primary)_22%,transparent)] px-0.5 -mx-0.5 transition-colors" : ""}`}
      >
        {name}:
      </b>{" "}
    </>
  );
};

/** What the live transcript has heard so far, newest at the bottom. Opens
 * at the end and follows it; scrolling up to read stops that, and "Zum
 * Neuesten" (or scrolling back down) resumes it (Robin, 2026-11-27). */
export const LiveColumn: React.FC<{ record: MeetingRecord }> = ({ record }) => {
  const { t } = useTranslation();
  const [lines, setLines] = useState<LiveLine[]>([]);
  // Lines whose shown name changed (by track and start), until when to
  // highlight them.
  const [changed, setChanged] = useState<Map<string, number>>(new Map());
  const seen = useRef<Map<string, string>>(new Map());
  const { box, onScroll, reading, jump } = useFollowEnd(lines.length);

  useEffect(() => {
    let live = true;
    seen.current = new Map();
    const read = () =>
      void commands.meetingLiveTranscript(record.id).then((l) => {
        if (!live) return;
        const now = Date.now();
        const next = new Map<string, number>();
        for (const line of l) {
          // Lights up when a window gave the line another speaker and its
          // shown name changed with it; numbers moving for other reasons
          // (the user decided, someone heard earlier) don't.
          const sp = line.speaker;
          const now_ = sp
            ? `${sp.id}|${sp.me ? "me" : (sp.number ?? 1)}`
            : null;
          const key = lineKey(line);
          const before = seen.current.get(key);
          if (now_ && before) {
            const [id0, name0] = before.split("|");
            const [id1, name1] = now_.split("|");
            if (id0 !== id1 && name0 !== name1) next.set(key, now);
          }
          if (now_) seen.current.set(key, now_);
        }
        setChanged((old) => {
          const m = new Map([...old].filter(([, at]) => now - at < CHANGED_MS));
          next.forEach((at, k) => m.set(k, at));
          return m;
        });
        setLines(l);
      });
    read();
    const timer = setInterval(read, 1000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [record.id]);

  return (
    <div className="flex min-h-0 flex-col gap-3" data-live-column>
      <div className="flex items-center gap-2 text-[12px] font-semibold uppercase tracking-wide text-ink-3">
        <span
          className="inline-block size-1.5 rounded-full animate-pulse"
          style={{ background: "var(--vb-rec)" }}
          aria-hidden="true"
        />
        {t("meetings.notes.live")}
      </div>
      <div className="relative min-h-0 flex-1 flex flex-col">
        <div
          ref={box}
          onScroll={onScroll}
          data-live-lines
          className="min-h-0 flex-1 overflow-y-auto pe-1 flex flex-col gap-3 text-[14px] leading-[21px] text-ink-2 select-text"
          aria-live="polite"
        >
          {lines.length === 0 ? (
            <p className="text-ink-3">{t("meetings.notes.listening")}</p>
          ) : (
            lines.map((l, i) => (
              <div key={i} className="flex gap-3">
                <span className="w-[42px] shrink-0 pt-px font-mono text-[12px] text-ink-3">
                  {clock(l.start_s)}
                </span>
                <span>
                  {l.speaker && (
                    <LiveName
                      speaker={l.speaker}
                      changed={changed.has(lineKey(l))}
                    />
                  )}
                  {l.text}
                </span>
              </div>
            ))
          )}
        </div>
        {reading && (
          <button
            type="button"
            onClick={jump}
            data-jump-latest
            className="absolute bottom-2 left-1/2 -translate-x-1/2 flex items-center gap-1.5 h-7 ps-2.5 pe-3 rounded-full border border-line bg-[var(--vb-segment)] text-[12.5px] font-medium text-text shadow-[0_2px_8px_rgba(0,0,0,0.25)] cursor-pointer whitespace-nowrap hover:bg-wash focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
          >
            <ArrowDown width={14} height={14} aria-hidden="true" />
            {t("meetings.notes.jumpToLatest")}
          </button>
        )}
      </div>
    </div>
  );
};

/** The "Meine Notizen" section: the person's lines bright and word for
 * word, Sokki's additions grey under them. */
export const CombinedView: React.FC<{ markdown: string }> = ({ markdown }) => {
  const { t } = useTranslation();
  const blocks: { line: string; added: string[] }[] = [];
  for (const raw of markdown.split("\n")) {
    const nested = raw.match(/^\s{2,}- (.*)$/);
    if (nested && blocks.length) {
      blocks[blocks.length - 1].added.push(nested[1]);
      continue;
    }
    const top = raw.match(/^- (.*)$/);
    if (top) blocks.push({ line: top[1], added: [] });
  }
  return (
    <div className="flex flex-col gap-3 select-text" data-combined>
      <p className="text-[12.5px] text-ink-3">
        {t("meetings.notes.combinedHint")}
      </p>
      {blocks.map((b, i) => (
        <div key={i} className="flex flex-col gap-0.5">
          <div className="text-[15px] leading-[24px] text-text">{b.line}</div>
          {b.added.length > 0 && (
            <ul className="flex flex-col gap-0.5 ps-4">
              {b.added.map((a, j) => (
                <li
                  key={j}
                  className="flex gap-2 text-[15px] leading-[24px] text-ink-3"
                >
                  <span aria-hidden="true">•</span>
                  <span>{a}</span>
                </li>
              ))}
            </ul>
          )}
        </div>
      ))}
    </div>
  );
};

export type NoteView = "notes" | "combined" | "summary" | "transcript";

const VIEW_KEY = "sokki.meetings.view";

/** The view the person chose last (all meetings share it). */
export function rememberedView(): NoteView | null {
  try {
    const v = localStorage.getItem(VIEW_KEY);
    return v === "notes" ||
      v === "combined" ||
      v === "summary" ||
      v === "transcript"
      ? v
      : null;
  } catch {
    return null;
  }
}

export function rememberView(v: NoteView) {
  try {
    localStorage.setItem(VIEW_KEY, v);
  } catch {
    // Private window or blocked storage: it just isn't remembered.
  }
}

/** Notizen | Kombiniert | AI-Zusammenfassung | Transkript. */
export const ViewSwitch: React.FC<{
  value: NoteView;
  views: NoteView[];
  onChange: (v: NoteView) => void;
}> = ({ value, views, onChange }) => {
  const { t } = useTranslation();
  return (
    <div
      role="tablist"
      aria-label={t("meetings.notes.views")}
      className="inline-flex self-start h-[var(--vb-control-h)] rounded-[8px] border border-line bg-wash p-[2px] text-[13px] font-medium"
    >
      {views.map((v) => (
        <button
          key={v}
          type="button"
          role="tab"
          aria-selected={value === v}
          data-view={v}
          onClick={() => onChange(v)}
          className={`h-full cursor-pointer whitespace-nowrap rounded-[6px] px-3 transition-colors duration-150 focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary ${
            value === v
              ? "bg-[var(--vb-segment)] text-text shadow-[0_1px_2px_rgba(0,0,0,0.25)]"
              : "text-ink-2 hover:text-text"
          }`}
        >
          {t(`meetings.notes.view.${v}`)}
        </button>
      ))}
    </div>
  );
};
