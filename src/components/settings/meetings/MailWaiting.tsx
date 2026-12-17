import React from "react";
import { useTranslation } from "react-i18next";
import { Clock, ShieldAlert } from "lucide-react";
import { commands, type MailPreview, type MeetingRecord } from "@/bindings";
import { notify } from "@/stores/noticeStore";

/**
 * The notes mail waits 15 minutes after the note is done, so a wrong name
 * can be fixed before it goes out (Robin, 3 Dec 2026; meeting/mail.rs
 * `mail_at`). One line under the speakers, the names you'd fix right above
 * it: "Notizen gehen um 14:47 an Lea Brandt, Jonas Weber · Jetzt senden ·
 * Nicht senden" (Robin's pick B of four, 3 Dec 2026).
 */

/** The time the mail goes, "14:47", or null when nothing waits. */
export const useMailAt = (record: MeetingRecord): string | null => {
  const { i18n } = useTranslation();
  if (!record.mail_at || record.mailed) return null;
  const at = new Date(record.mail_at);
  if (Number.isNaN(at.getTime())) return null;
  return at.toLocaleTimeString(i18n.language, {
    hour: "2-digit",
    minute: "2-digit",
  });
};

export const recipientNames = (preview: MailPreview | null): string =>
  (preview?.to ?? []).map((r) => r.name || r.email).join(", ");

export const sendNow = async (id: string, onError?: (e: string) => void) => {
  const r = await commands.meetingMailSend(id).catch((e) => ({
    status: "error" as const,
    error: String(e),
  }));
  // A failure with a button is on screen already, as a notice
  // (meeting/mail.rs, SHOWN_AS_NOTICE).
  if (r?.status === "error" && r.error !== SHOWN_AS_NOTICE) onError?.(r.error);
};

/** The send failed and its notice with the fix button shows already. */
export const SHOWN_AS_NOTICE = "shown_as_notice";

/** "Nicht senden"; false when it failed (a notice says so). */
export const holdMail = async (id: string, failed: string) => {
  const r = await commands.meetingMailHold(id).catch((e) => ({
    status: "error" as const,
    error: String(e),
  }));
  if (r?.status === "error") {
    notify({ title: failed, detail: r.error, level: "error" });
    return false;
  }
  return true;
};

const link =
  "text-ink-2 underline underline-offset-2 hover:text-text cursor-pointer";

export const MailWaitingLine: React.FC<{
  record: MeetingRecord;
  preview: MailPreview | null;
}> = ({ record, preview }) => {
  const { t } = useTranslation();
  const at = useMailAt(record);
  // Everyone it would go to is held back (MailHeldLine says why).
  if (!at || (preview && preview.to.length === 0 && preview.held.length > 0))
    return null;
  return (
    <p
      data-mail-waiting
      className="flex flex-wrap items-center gap-x-1.5 text-[12px] text-ink-2"
    >
      <Clock width={13} height={13} className="text-ink-3 shrink-0" />
      <span>
        {t("meetings.mail.waitLine", {
          time: at,
          names: recipientNames(preview),
        })}
      </span>
      <span className="text-ink-3">·</span>
      <button
        type="button"
        className={link}
        onClick={() =>
          void sendNow(record.id, (e) => notify({ title: e, level: "error" }))
        }
      >
        {t("meetings.mail.sendNow")}
      </button>
      <span className="text-ink-3">·</span>
      <button
        type="button"
        className={link}
        onClick={() => void holdMail(record.id, t("speakers.saveFailed"))}
      >
        {t("meetings.mail.hold")}
      </button>
    </p>
  );
};

/** Why a held name is only a guess, in the line's words. */
const heldWhy = (preview: MailPreview): string => {
  const whys = new Set(preview.held.map((h) => h.why));
  const why = whys.size === 1 ? [...whys][0] : "unconfirmed";
  if (why === "voice")
    return preview.has_guest_list ? "voiceNotInvited" : "voice";
  if (why === "call_app")
    return preview.has_guest_list ? "callAppNotInvited" : "callApp";
  return "unconfirmed";
};

/**
 * Names Sokki only guessed (voice, call app) and no list has (guest list,
 * huddle, call) get no mail by themselves (Robin, 16 Dec 2026, after a
 * voice guess mailed a meeting's notes to someone who wasn't in the call;
 * his pick A of four): "Ohne Jonas Weber: nur die Stimme passt, nicht
 * eingeladen · Doch an Jonas". The click confirms the name (as "Stimmt" on
 * the speaker card) and sends to them too: with the waiting mail, or at
 * once after it went. With nobody sure, nothing goes by itself: "Stimmt,
 * an … senden" confirms and sends. With no mail waiting and none sent, it
 * only confirms ("Jonas bestätigen"): nothing goes without the user.
 */
export const MailHeldLine: React.FC<{
  record: MeetingRecord;
  preview: MailPreview | null;
}> = ({ record, preview }) => {
  const { t } = useTranslation();
  const [busy, setBusy] = React.useState(false);
  const at = useMailAt(record);
  if (record.sample || !preview || preview.problem === "no_summary")
    return null;
  const held = preview.held ?? [];
  if (held.length === 0) return null;
  const mailed = record.mailed ?? preview.mailed;
  const nobodySure = preview.to.length === 0 && !mailed;
  // No mail waits and none went (sending off, held, too old): the click
  // only confirms; the names then go with the next send.
  const confirmOnly = !nobodySure && !mailed && !at;
  const names = held.map((h) => h.name).join(", ");
  const first = held[0].name.split(/\s+/)[0];
  const why = t(`meetings.mail.heldWhy.${heldWhy(preview)}`);
  const release = async () => {
    setBusy(true);
    const r = await commands
      .meetingMailRelease(
        record.id,
        held.map((h) => h.name),
        nobodySure,
      )
      .catch((e) => ({ status: "error" as const, error: String(e) }));
    setBusy(false);
    if (r?.status === "error" && r.error !== SHOWN_AS_NOTICE)
      notify({ title: r.error, level: "error" });
  };
  const action = confirmOnly
    ? held.length === 1
      ? t("meetings.mail.heldOkOne", { name: first })
      : t("meetings.mail.heldOkAll")
    : nobodySure
      ? held.length === 1
        ? t("meetings.mail.heldConfirmOne", { name: first })
        : t("meetings.mail.heldConfirmAll")
      : held.length === 1
        ? t("meetings.mail.heldSendOne", { name: first })
        : t("meetings.mail.heldSendAll");
  return (
    <p
      data-mail-held
      className="flex flex-wrap items-center gap-x-1.5 text-[12px] text-ink-2"
    >
      <ShieldAlert width={13} height={13} className="text-amber-400 shrink-0" />
      <span>
        {nobodySure
          ? t("meetings.mail.heldNone", { names, why })
          : t("meetings.mail.heldLine", { names, why })}
      </span>
      <span className="text-ink-3">·</span>
      <button
        type="button"
        className={link}
        disabled={busy}
        onClick={() => void release()}
      >
        {action}
      </button>
    </p>
  );
};

/** The waiting mail and the names it holds back, as one block (gone when
 * both are). */
export const MailLines: React.FC<{
  record: MeetingRecord;
  preview: MailPreview | null;
}> = ({ record, preview }) => (
  <div className="flex flex-col gap-1.5 empty:hidden">
    <MailWaitingLine record={record} preview={preview} />
    <MailHeldLine record={record} preview={preview} />
  </div>
);
