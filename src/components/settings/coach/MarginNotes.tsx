import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, events, type CoachMarkRow } from "@/bindings";
import { openCoach } from "./open";

/** Margin notes in a meeting's transcript (design D, Robin 2026-11-30):
 * a line where the coach saw a pattern gets a short note beside it, amber
 * for a pattern, green for a strength. A click opens the note: the quote,
 * one thing to try, "Trifft zu / Trifft nicht zu", and the way to the
 * pattern on the Coach page. */

/** The meeting's marks, reloaded when the coach writes or feedback lands. */
export function useCoachMarks(meetingId: string): CoachMarkRow[] {
  const [marks, setMarks] = useState<CoachMarkRow[]>([]);
  useEffect(() => {
    let live = true;
    const load = () =>
      void commands.meetingCoachMarks(meetingId).then((r) => {
        if (live && r.status === "ok") setMarks(r.data);
      });
    load();
    const unlisten = events.coachChanged.listen((e) => {
      if (!e.payload.meeting_id || e.payload.meeting_id === meetingId) load();
    });
    return () => {
      live = false;
      void unlisten.then((fn) => fn());
    };
  }, [meetingId]);
  return marks;
}

export const MarginNote: React.FC<{
  meetingId: string;
  mark: CoachMarkRow;
  onHide: () => void;
}> = ({ meetingId, mark, onHide }) => {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [given, setGiven] = useState(mark.feedback ?? "");
  const give = (v: "fits" | "wrong") => {
    const next = given === v ? null : v;
    setGiven(next ?? "");
    if (next === "wrong") onHide();
    void commands
      .coachFeedback(meetingId, mark.at_ms, mark.code, next)
      .then((r) => {
        if (r.status !== "ok") console.error(r.error);
      });
  };
  const tone = mark.positive
    ? "border-[var(--color-moss)] bg-[var(--color-moss-wash)]"
    : "border-[var(--color-warning)] bg-[var(--color-warning-wash)]";
  return (
    <div
      className={`font-sans rounded-md border-s-2 px-2 py-1 text-[12px] leading-[1.45] ${tone}`}
      data-coach-note={mark.code}
      data-coach-note-at={mark.at_ms}
    >
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="w-full text-start font-medium text-text cursor-pointer"
      >
        {t(`coach.codes.${mark.code}.short`)}
        {!mark.is_me && (
          <span className="font-normal text-ink-3"> · {mark.speaker}</span>
        )}
      </button>
      {open && (
        <div
          className="flex flex-col gap-1.5 pt-1 text-ink-2"
          data-coach-note-open
        >
          <span>{t("coach.quoted", { quote: mark.quote })}</span>
          {mark.is_me && <span>{t(`coach.codes.${mark.code}.tip`)}</span>}
          <span className="flex flex-wrap gap-x-3 gap-y-1">
            {(["fits", "wrong"] as const).map((v) => (
              <button
                key={v}
                type="button"
                aria-pressed={given === v}
                data-coach-feedback={v}
                onClick={() => give(v)}
                className={`cursor-pointer hover:text-text ${given === v ? "text-text font-medium" : "text-ink-3"}`}
              >
                {t(`coach.${v}`)}
              </button>
            ))}
            {(mark.is_me || mark.person_id) && (
              <button
                type="button"
                data-coach-show
                onClick={() =>
                  openCoach(
                    mark.is_me
                      ? { kind: "pattern", code: mark.code }
                      : { kind: "person", id: mark.person_id ?? "" },
                  )
                }
                className="text-logo-primary cursor-pointer hover:underline"
              >
                {t("coach.showInCoach")}
              </button>
            )}
          </span>
        </div>
      )}
    </div>
  );
};
