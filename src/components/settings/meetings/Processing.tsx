import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Loader2, Mail } from "lucide-react";
import {
  commands,
  events,
  type EarlyTranscript,
  type MailPreview,
  type MeetingRecord,
} from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { notify } from "@/stores/noticeStore";
import { holdMail, recipientNames } from "./MailWaiting";
import { useFollowEnd } from "./followEnd";

/**
 * A meeting that is still being processed is a usable page (Robin,
 * 2026-12-15: "I should be able to drop my own notes, and see the transcript
 * already. And only on the summary page should there be the summary still
 * being processed. And I should already be able say whether I want to send
 * out the summary or not."). Design B of four (Robin, 2026-12-16): two
 * columns as while recording, the notes left, the transcript right; the
 * send choice is the line of the waiting mail (`MailWaiting.tsx`). Once
 * the note is done, the page is the reader with its tabs.
 */

export const isProcessing = (record: MeetingRecord) =>
  record.status.kind === "processing";

/** The transcript before the note exists: the live text right after the
 * stop, the real one once transcription is done (`meeting/early.rs`).
 * Asked again whenever the meeting changes (each stage). */
export const useEarlyTranscript = (
  record: MeetingRecord,
): EarlyTranscript | null => {
  const [early, setEarly] = useState<EarlyTranscript | null>(null);
  const on = isProcessing(record);
  useEffect(() => {
    setEarly(null);
    if (!on) return;
    let live = true;
    const load = () =>
      void commands
        .meetingEarlyTranscript(record.id)
        .then((e) => {
          if (live) setEarly(e ?? null);
        })
        .catch(() => {});
    load();
    const unlisten = events.meetingChanged.listen((e) => {
      if (e.payload.id === record.id) load();
    });
    // Once more when listening: a change between the first load and the
    // listener would be missed otherwise.
    void unlisten.then(() => {
      if (live) load();
    });
    return () => {
      live = false;
      void unlisten.then((fn) => fn());
    };
  }, [record.id, on]);
  return early;
};

/** Above the notes while the meeting is processed: the stage and when
 * the notes come. The only place the page says it's busy. */
export const SummaryPending: React.FC<{ record: MeetingRecord }> = ({
  record,
}) => {
  const { t } = useTranslation();
  const s = record.status;
  const stage = s.kind === "processing" ? s.stage : "summarizing";
  const pct =
    s.kind === "processing" && s.progress != null
      ? ` ${Math.round(s.progress * 100)}%`
      : "";
  return (
    <div data-summary-pending className="flex flex-col gap-0.5">
      <span className="flex items-center gap-2 text-sm text-ink-3">
        <Loader2 width={14} height={14} className="animate-spin" />
        {t(`meetings.stage.${stage}`, { defaultValue: stage })}
        {pct}
      </span>
      <span className="ps-[22px] text-xs text-ink-3">
        {t(record.sample ? "meetings.sample.soon" : "meetings.notesWhen")}
      </span>
    </div>
  );
};

/** One line of the early transcript: "[mm:ss] text" while it is the live
 * text, "[mm:ss] Speaker: text" once transcribed (`meeting/early.rs`). */
const parseLine = (line: string, speakers: boolean) => {
  const m = line.match(/^\[([\d:]+)\]\s*(.*)$/);
  if (!m) return { at: "", who: "", text: line };
  const rest = m[2];
  const sep = speakers ? rest.indexOf(": ") : -1;
  return sep > 0
    ? { at: m[1], who: rest.slice(0, sep), text: rest.slice(sep + 2) }
    : { at: m[1], who: "", text: rest };
};

/**
 * The right column while the meeting is processed, where the live text
 * was while it recorded (`LiveColumn`): the live text right after the
 * stop, the transcript with speakers once it is done, before the summary.
 */
export const EarlyColumn: React.FC<{ record: MeetingRecord }> = ({
  record,
}) => {
  const { t } = useTranslation();
  const early = useEarlyTranscript(record);
  const text = early?.text ?? "";
  const speakers = !!early?.final;
  const lines = text
    .split("\n")
    .filter((l) => l.trim())
    .map((l) => parseLine(l, speakers));
  const { box, onScroll } = useFollowEnd(lines.length);
  const about = !text
    ? t("meetings.processing.transcriptWaiting")
    : speakers
      ? t("meetings.processing.transcriptSpeakers")
      : t("meetings.processing.transcriptLive");
  return (
    <div
      className="flex min-h-0 flex-col gap-3"
      data-early-column={early?.final ? "final" : text ? "live" : "none"}
    >
      <div className="text-[12px] font-semibold uppercase tracking-wide text-ink-3">
        {t("meetings.notes.view.transcript")}
      </div>
      <p
        data-early-transcript
        className="text-[12.5px] leading-[18px] text-ink-3"
      >
        {about}
      </p>
      <div
        ref={box}
        onScroll={onScroll}
        className="min-h-0 flex-1 overflow-y-auto pe-1 flex flex-col gap-3 text-[14px] leading-[21px] text-ink-2 select-text"
      >
        {lines.map((l, i) => (
          <div key={i} className="flex gap-3">
            <span className="w-[42px] shrink-0 pt-px font-mono text-[12px] text-ink-3">
              {l.at}
            </span>
            <span>
              {l.who && <b className="font-semibold text-ink-2">{l.who}: </b>}
              <span className={l.who ? "text-text" : undefined}>{l.text}</span>
            </span>
          </div>
        ))}
      </div>
    </div>
  );
};

const link =
  "text-ink-2 underline underline-offset-2 hover:text-text cursor-pointer";

/** "Send" now, said before the notes exist. */
const sendLater = async (id: string, failed: string): Promise<boolean> => {
  const r = await commands.meetingMailSendLater(id).catch((e) => ({
    status: "error" as const,
    error: String(e),
  }));
  if (r?.status !== "error") return true;
  notify({ title: failed, detail: r.error, level: "error" });
  return false;
};

/**
 * While the meeting is processed: will its notes go out once they're done?
 * "Notizen gehen nach der Zusammenfassung an Lea, Jonas · Nicht senden";
 * after that "Notizen gehen an niemanden · Doch senden". With automatic
 * sending off: "Notizen danach an Lea, Jonas senden? · Senden". Nothing when
 * nobody would get them (no event, nobody invited). The choice is the
 * meeting's (`mail_held`, `mail_wanted`) and holds for a Slack huddle's post
 * too. Shown at once on a click; the record catches up.
 */
export const MailChoiceLine: React.FC<{
  record: MeetingRecord;
  preview: MailPreview | null;
}> = ({ record, preview }) => {
  const { t } = useTranslation();
  const { settings } = useSettings();
  const auto = settings?.meetings?.mail_notes_auto ?? false;
  // The click's answer, until the record says the same.
  const [said, setSaid] = useState<"send" | "hold" | null>(null);
  useEffect(
    () => setSaid(null),
    [record.id, record.mail_held, record.mail_wanted],
  );
  // Only before the note exists: a summary added later to a finished note
  // (the background retry) keeps the finished page's mail line.
  if (
    !isProcessing(record) ||
    record.note_path ||
    record.sample ||
    record.mailed
  )
    return null;
  const names = recipientNames(preview);
  if (!names) return null;
  const held = said ? said === "hold" : record.mail_held;
  const wanted = said ? said === "send" : record.mail_wanted;
  const goes = !held && (auto || wanted);
  const failed = t("speakers.saveFailed");
  return (
    <p
      data-mail-choice={goes ? "send" : "hold"}
      className="flex flex-wrap items-center gap-x-1.5 text-[12px] text-ink-2"
    >
      <Mail width={13} height={13} className="text-ink-3 shrink-0" />
      <span>
        {goes
          ? t("meetings.processing.mailLater", { names })
          : held
            ? t("meetings.processing.mailHeld")
            : t("meetings.processing.mailAsk", { names })}
      </span>
      <span className="text-ink-3">·</span>
      {goes ? (
        <button
          type="button"
          className={link}
          onClick={() => {
            setSaid("hold");
            void holdMail(record.id, failed).then((ok) => {
              if (!ok) setSaid(null);
            });
          }}
        >
          {t("meetings.mail.hold")}
        </button>
      ) : (
        <button
          type="button"
          className={link}
          onClick={() => {
            setSaid("send");
            void sendLater(record.id, failed).then((ok) => {
              if (!ok) setSaid(null);
            });
          }}
        >
          {held
            ? t("meetings.processing.sendAfterAll")
            : t("meetings.processing.send")}
        </button>
      )}
    </p>
  );
};
