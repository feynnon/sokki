import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, Pause, Play } from "lucide-react";
import { type SameGuess, type VoiceSampleCheck } from "@/bindings";
import { Kbd, useKeyNames } from "@/components/ui/Kbd";
import { useVoiceClip } from "../speakers/voiceClip";
import { useSpeechTime } from "./SpeakerCard";

/** A correction from "Das war jemand anderes", as the bar shows it. */
export type Fix = {
  from: string;
  to: string;
  /** Lines moved here; `null` until Sokki answered. */
  lines: number | null;
  check: VoiceSampleCheck | null;
  /** Other meetings with the same voice under the same guess. */
  elsewhere: SameGuess[];
  /** How many other meetings were corrected too ("In 3 Meetings"). */
  more: number;
  /** The offer was answered ("Nur hier" or corrected everywhere). */
  answered: boolean;
};

const first = (n: string) => n.split(" ")[0] || n;

/** B4/B5: what just happened, in one line, with "Rückgängig" (⌘Z). */
export const FixBar: React.FC<{ fix: Fix; onUndo: () => void }> = ({
  fix,
  onUndo,
}) => {
  const { t } = useTranslation();
  const keys = useKeyNames();
  // ⌘Z undoes it while the bar shows, unless a field takes the key.
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement | null;
      const typing =
        el?.tagName === "INPUT" ||
        el?.tagName === "TEXTAREA" ||
        el?.isContentEditable;
      if (
        (e.metaKey || e.ctrlKey) &&
        !e.shiftKey &&
        e.key.toLowerCase() === "z" &&
        !typing &&
        // A word just fixed (its bar shows 8 s) takes ⌘Z first.
        !document.querySelector("[data-fix-done]")
      ) {
        e.preventDefault();
        onUndo();
      }
    };
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [onUndo]);
  const what =
    fix.more > 0
      ? t("speakers.card.movedAll", {
          from: fix.from,
          to: fix.to,
          count: fix.more,
        })
      : fix.lines == null
        ? t("speakers.card.movedPending", { from: fix.from, to: fix.to })
        : t("speakers.card.moved", {
            from: fix.from,
            to: fix.to,
            count: fix.lines,
          });
  return (
    <div
      role="status"
      data-speaker-fix
      className="flex max-w-[720px] items-center gap-2.5 self-start rounded-[9px] leading-[1.4] border border-line-strong bg-[var(--vb-card)] py-[7px] ps-3 pe-2 text-[12.5px] text-text shadow-[0_8px_22px_rgba(0,0,0,0.35)]"
    >
      <Check
        width={14}
        height={14}
        aria-hidden="true"
        className="shrink-0 text-moss"
      />
      <span className="min-w-0">
        <span>{what}</span>{" "}
        <span className="text-ink-3">
          {t("speakers.card.learnsNothing", { name: first(fix.from) })}
        </span>
        {fix.check?.learned && (
          <span className="text-moss">
            {" "}
            {t("speakers.card.learned", { name: first(fix.to) })}
          </span>
        )}
      </span>
      <button
        type="button"
        onClick={onUndo}
        className="inline-flex h-7 shrink-0 cursor-pointer items-center gap-2 rounded-[8px] bg-wash ps-2.5 pe-1.5 text-[12.5px] font-medium text-text hover:bg-[color-mix(in_srgb,var(--color-text)_12%,transparent)] focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
      >
        {fix.more > 0 ? t("speakers.card.undoAll") : t("speakers.undo")}
        <Kbd>{keys.undo}</Kbd>
      </button>
    </div>
  );
};

/** B4: the same voice is called the same wrong name elsewhere, by
 * Sokki's guess: each meeting ticked, playable, one button for all. */
export const SameGuessOffer: React.FC<{
  fix: Fix;
  onApply: (picked: SameGuess[]) => void;
  onOnlyHere: () => void;
}> = ({ fix, onApply, onOnlyHere }) => {
  const { t, i18n } = useTranslation();
  const keys = useKeyNames();
  const time = useSpeechTime();
  const clip = useVoiceClip();
  // Sokki's guesses ticked; an old name nobody recorded may be the user's
  // own word, so it waits for a tick.
  const [off, setOff] = useState<Record<string, true>>(() =>
    Object.fromEntries(
      fix.elsewhere
        .filter((g) => !g.guessed)
        .map((g) => [g.meeting_id, true as const]),
    ),
  );
  const picked = fix.elsewhere.filter((g) => !off[g.meeting_id]);
  // ↩ corrects them, as the button shows, only while nothing has the focus:
  // Enter on a link, a cite, a field or in a card does what it does there
  // (second review, 16 Dec 2026: Enter on a link renamed 3 meetings).
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const free =
        (e.target === document.body || e.target === document.documentElement) &&
        !document.querySelector("[role=dialog]");
      if (e.key === "Enter" && !e.repeat && free && picked.length > 0) {
        e.preventDefault();
        onApply(picked);
      }
    };
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [picked, onApply]);
  const date = (at: string) =>
    new Date(Date.parse(at)).toLocaleDateString(i18n.language, {
      day: "numeric",
      month: "short",
    });
  return (
    <div
      data-same-guess
      className="flex max-w-[640px] flex-col gap-1 rounded-xl border border-logo-primary/30 bg-logo-primary/[0.06] px-3.5 py-3"
    >
      <span className="text-[13.5px] font-semibold text-text">
        {t("speakers.card.offerTitle", {
          count: fix.elsewhere.length,
          name: fix.from,
        })}
      </span>
      <span className="text-[12px] leading-[17px] text-ink-3">
        {t("speakers.card.offerHint", { name: fix.from })}
      </span>
      {fix.elsewhere.map((g) => {
        const key = `same-${g.meeting_id}`;
        return (
          <div key={g.meeting_id} className="flex h-8 items-center gap-2.5">
            <input
              type="checkbox"
              checked={!off[g.meeting_id]}
              aria-label={g.title}
              onChange={(e) =>
                setOff((o) => {
                  const { [g.meeting_id]: _, ...rest } = o;
                  return e.target.checked
                    ? rest
                    : { ...rest, [g.meeting_id]: true };
                })
              }
            />
            {g.audio ? (
              <button
                type="button"
                aria-label={t("speakers.play")}
                title={t("speakers.play")}
                onClick={() =>
                  void clip.play(key, g.meeting_id, g.speaker, null)
                }
                className="grid size-5 shrink-0 cursor-pointer place-items-center rounded-full bg-wash text-ink-2 hover:text-text"
              >
                {clip.playing === key ? (
                  <Pause width={10} height={10} />
                ) : (
                  <Play width={10} height={10} className="ms-px" />
                )}
              </button>
            ) : (
              <span className="size-5 shrink-0" />
            )}
            <span className="min-w-0 flex-1 truncate text-[13px] font-medium text-text">
              {g.title || t("speakers.card.untitled")}
            </span>
            <span className="shrink-0 text-[12px] text-ink-3">
              {[
                date(g.started_at),
                g.source_app,
                g.speech_s != null
                  ? t("speakers.card.speaks", { time: time(g.speech_s) })
                  : null,
              ]
                .filter(Boolean)
                .join(" · ")}
            </span>
          </div>
        );
      })}
      <div className="mt-1.5 flex gap-2">
        <button
          type="button"
          disabled={picked.length === 0}
          onClick={() => onApply(picked)}
          className="inline-flex h-7 cursor-pointer items-center gap-2 rounded-[8px] bg-background-ui ps-3 pe-1.5 text-[13px] font-medium text-white hover:bg-background-ui-hover disabled:cursor-default disabled:opacity-50 focus:outline-none focus-visible:ring-2 focus-visible:ring-logo-primary"
        >
          {t("speakers.card.offerApply", { count: picked.length })}
          <Kbd onFill>{keys.enter}</Kbd>
        </button>
        <button
          type="button"
          onClick={onOnlyHere}
          className="h-7 cursor-pointer rounded-[8px] bg-wash px-3 text-[13px] font-medium text-text hover:bg-[color-mix(in_srgb,var(--color-text)_12%,transparent)] focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
        >
          {t("speakers.card.offerOnlyHere")}
        </button>
      </div>
      {clip.error && (
        <p className="text-[12px] text-error select-text">{clip.error}</p>
      )}
    </div>
  );
};
