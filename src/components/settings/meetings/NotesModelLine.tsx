import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type MeetingRecord, type MeetingSettings } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { useFoundClis } from "../models/CliModels";
import { ACCOUNT_MODELS, NOTE_SCORES } from "../models/notePaths";
import { languageModelName } from "../models/LanguageModels";

/** Under a summary: which model wrote it and its score, and when a signed-in
 * Claude Code or Codex writes better notes, "Neu mit <model> · <score>":
 * switches the notes to that model and writes the summary again (design A,
 * Robin 3.12.2026). Nothing for summaries from before the model was
 * recorded. */
export const NotesModelLine: React.FC<{ record: MeetingRecord }> = ({
  record,
}) => {
  const { t, i18n } = useTranslation();
  const { settings, refreshSettings } = useSettings();
  const { found } = useFoundClis();
  const [busy, setBusy] = useState(false);
  const writer = record.summary_model;
  if (!writer) return null;
  const lang = i18n.language;
  const score = (v: string) =>
    NOTE_SCORES[v]?.toLocaleString(lang, { minimumFractionDigits: 1 });
  const account = ACCOUNT_MODELS.find((o) => o.value === writer);
  const name = account?.name ?? languageModelName(writer, "").split(" · ")[0];
  const mine = NOTE_SCORES[writer] ?? 0;
  const better = ACCOUNT_MODELS.filter(
    (o) =>
      (NOTE_SCORES[o.value] ?? 0) > mine &&
      found?.some((c) => c.provider === o.provider && c.logged_in),
  ).sort((a, b) => NOTE_SCORES[b.value] - NOTE_SCORES[a.value])[0];
  const m = settings?.meetings as MeetingSettings | undefined;

  const rewrite = async () => {
    if (!better || !m) return;
    setBusy(true);
    await commands.setMeetingSettings({
      ...m,
      summary_enabled: true,
      llm_provider: better.provider,
      cli_model: better.model,
    });
    await refreshSettings();
    await commands.rewriteMeetingSummary(record.id);
    setBusy(false);
  };

  return (
    <div
      className="mt-5 flex flex-wrap items-center gap-x-3 gap-y-1 rounded-[9px] bg-wash px-3 py-2 text-[12.5px]"
      data-notes-model={writer}
    >
      <span className="text-ink-2">
        {score(writer)
          ? t("notesPaths.writtenByScore", { name, score: score(writer) })
          : t("notesPaths.writtenBy", { name })}
      </span>
      {better && record.summary_redo !== "running" && (
        <button
          type="button"
          disabled={busy}
          onClick={() => void rewrite()}
          className="ms-auto cursor-pointer text-logo-primary hover:underline disabled:cursor-default disabled:opacity-60"
          data-notes-model-rewrite={better.value}
        >
          {t("notesPaths.rewriteWith", {
            name: better.name,
            score: score(better.value),
          })}
        </button>
      )}
    </div>
  );
};
