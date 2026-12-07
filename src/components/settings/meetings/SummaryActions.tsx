import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Loader2, RotateCw, SlidersHorizontal } from "lucide-react";
import { commands, type MeetingRecord } from "@/bindings";
import { notify } from "@/stores/noticeStore";
import { openPrompt } from "../prompts/prompts";

const BUTTON =
  "inline-flex cursor-pointer items-center gap-1 rounded hover:text-text focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary";

/** Beside "Zusammenfassung" (design 1, Robin 7.12.2026): "Neu" writes the
 * summary again, "Prompt" opens its page; after a rewrite, "Vorherige
 * zurück". Small text, always there. */
export const SummaryActions: React.FC<{
  record: MeetingRecord;
  title: string;
}> = ({ record, title }) => {
  const { t } = useTranslation();
  // Said at the click, before the record has caught up.
  const [asked, setAsked] = useState(false);
  useEffect(
    () => setAsked(false),
    [record.id, record.summary_redo, record.summary_model],
  );
  const running = asked || record.summary_redo === "running";
  const failedToStart = (detail: string) =>
    notify({ title: t("prompts.failed"), detail });

  return (
    <span
      className="flex shrink-0 items-center gap-3.5 text-[12px] text-ink-2"
      data-summary-actions
    >
      {running ? (
        <span className="inline-flex items-center gap-1.5" data-summary-writing>
          <Loader2 width={13} height={13} className="animate-spin" />
          {t("prompts.writing")}
        </span>
      ) : (
        <>
          {record.summary_redo === "failed" && (
            <span className="text-warning">{t("prompts.failed")}</span>
          )}
          {record.summary_redo === "done" && (
            <button
              type="button"
              className={`${BUTTON} text-accent-ink`}
              onClick={() =>
                void commands.restoreMeetingSummary(record.id).then((r) => {
                  if (r.status === "error") failedToStart(r.error);
                })
              }
              data-summary-undo
            >
              {t("prompts.undo")}
            </button>
          )}
          <button
            type="button"
            className={BUTTON}
            title={t("prompts.rewrite")}
            onClick={() => {
              setAsked(true);
              void commands.rewriteMeetingSummary(record.id).then((r) => {
                if (r.status !== "error") return;
                setAsked(false);
                failedToStart(r.error);
              });
            }}
            data-summary-again
          >
            <RotateCw width={13} height={13} aria-hidden="true" />
            {t("prompts.again")}
          </button>
        </>
      )}
      <button
        type="button"
        className={BUTTON}
        onClick={() =>
          openPrompt({ name: "summary", meeting: { id: record.id, title } })
        }
        data-summary-prompt
      >
        <SlidersHorizontal width={13} height={13} aria-hidden="true" />
        {t("prompts.open")}
      </button>
    </span>
  );
};
