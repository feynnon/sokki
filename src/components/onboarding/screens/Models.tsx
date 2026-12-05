import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { Cloud, Mic, Search, Sparkles } from "lucide-react";
import { Button } from "../../ui/Button";
import { GradeChip } from "../../shared/GradeChip";
import { OnboardingShell, ScreenHeader, ScreenMain } from "../OnboardingShell";
import { useOnboardingStore } from "../onboardingStore";
import { CLI_INFO, useFoundClis } from "../../settings/models/CliModels";
import { commands } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import {
  SUMMARY_DOWNLOAD_BYTES,
  SUMMARY_NEEDS_BYTES,
  gigabytes,
  macMemory,
  useSummaryModel,
} from "@/hooks/useSummaryModel";
import { formatModelSize } from "@/lib/utils/format";
import { Model } from "./Model";
import type { useOnboardingModels } from "../useOnboardingModels";

type Models = ReturnType<typeof useOnboardingModels>;
type NotesPick = "gemma" | "cli" | "later";

interface ModelsProps {
  progress?: { index: number; count: number };
  models: Models;
  onBack?: () => void;
  /** Speech model picked (catalog id): the flow starts its download. */
  onContinue: (speechId: string) => void;
}

/** With Meetings: the speech model and who writes the meeting notes, on
 * one screen (Robin, 3.12.2026, canvas "Einrichtung-Kurz-A"). Gemma stays
 * picked as before; the person's own Claude Code or Codex sits beside it
 * as an equal tile, and picking it says where the transcripts go. Dictation
 * alone keeps the speech model screen (Model). */
export const ModelsStep: React.FC<ModelsProps> = ({
  progress,
  models,
  onBack,
  onContinue,
}) => {
  const { t, i18n } = useTranslation();
  const lang = i18n.language;
  const { modelId, downloadId, preview, set } = useOnboardingStore();
  const summary = useSummaryModel(preview);
  const { settings, refreshSettings } = useSettings();
  const { found, refresh: searchAgain } = useFoundClis();
  const cli =
    found?.find((c) => c.logged_in && c.provider === "claude_cli") ??
    found?.find((c) => c.logged_in);
  const info = cli ? CLI_INFO[cli.provider] : null;
  // Too little memory for Gemma: nothing picked. A coding CLI is an opt-in
  // the person makes, with where the transcript goes beside it (Robin,
  // 3.12.2026, docs/strategy.md); on such a Mac it is recommended.
  const small = summary.state !== "ready" && !summary.fits;
  // An Intel Mac: no Gemma at all; notes come only from the person's CLI
  // (Robin, 4.12.2026), recommended and picked by them, as on a small Mac.
  const noGemma = summary.state === "unavailable";
  const gemmaReady = summary.state === "ready";
  const [speechOpen, setSpeechOpen] = useState(false);
  const [notes, setNotes] = useState<NotesPick | null>(null);
  const pickedNotes: NotesPick =
    notes ?? (small || noGemma ? "later" : "gemma");

  const pick = models.picks.find((p) => p.role === "pick") ?? models.picks[0];
  const speechId = modelId ?? downloadId ?? pick?.model.id ?? null;
  const speech = models.offered.find((m) => m.id === speechId);
  if (!speech || !speechId) return null;

  if (speechOpen)
    return (
      <Model
        progress={progress}
        models={models}
        onBack={() => setSpeechOpen(false)}
        onChoose={(id) => {
          set({ modelId: id });
          setSpeechOpen(false);
        }}
      />
    );

  const speechMb = Number(models.infoFor(speech)?.size_mb ?? 0);
  const speechOnDisk = !!models.infoFor(speech)?.is_downloaded;
  const totalBytes =
    (speechOnDisk ? 0 : speechMb * 1e6) +
    (pickedNotes === "gemma" && !gemmaReady ? SUMMARY_DOWNLOAD_BYTES : 0);
  const grade = models.grading.overall(speech);
  const isPick = models.picks.find((p) => p.model.id === speechId);

  const go = async () => {
    if (!preview) {
      const m = settings?.meetings;
      if (pickedNotes === "gemma") void summary.start();
      if (pickedNotes === "cli" && cli && m) {
        await commands.setMeetingSettings({
          ...m,
          summary_enabled: true,
          llm_provider: cli.provider,
          cli_model: "",
        });
        // Without Gemma, Claude Code cleans the dictations too: the
        // consent line names them.
        if (noGemma && cli.provider === "claude_cli")
          await commands.changeDictationCleanupCliSetting(true);
        await refreshSettings();
      }
    }
    onContinue(speechId);
  };

  const label = (text: string) => (
    <p className="m-0 mb-[8px] text-start text-label font-semibold uppercase tracking-[0.05em] text-ink-3">
      {text}
    </p>
  );

  const tile = (
    id: NotesPick,
    icon: React.ReactNode,
    name: React.ReactNode,
    line: React.ReactNode,
    meta: React.ReactNode,
  ) => (
    <button
      type="button"
      role="radio"
      aria-checked={pickedNotes === id}
      onClick={() => setNotes(id)}
      className={`flex min-w-0 cursor-pointer flex-col gap-[6px] rounded-panel border-[1.5px] bg-background px-4 py-[12px] text-start text-small ${
        pickedNotes === id
          ? "border-plum-pick"
          : "border-line hover:border-ink-3"
      }`}
    >
      <span className="flex items-center gap-[10px]">
        <span className="grid size-8 shrink-0 place-items-center rounded-[8px] bg-wash text-accent-ink">
          {icon}
        </span>
        <span className="min-w-0 truncate font-semibold text-text">{name}</span>
        <span className="ms-auto shrink-0 text-label text-ink-3">{meta}</span>
      </span>
      <span className={small && id === "gemma" ? "text-warning" : "text-ink-2"}>
        {line}
      </span>
    </button>
  );

  return (
    <OnboardingShell
      progress={progress}
      onBack={onBack}
      hint={totalBytes > 0 ? t("onboarding.model.hint") : ""}
      primary={
        <Button
          variant="primary"
          size="lg"
          className="whitespace-nowrap"
          onClick={() => void go()}
        >
          {totalBytes > 0
            ? t("onboarding.model.download", {
                size: gigabytes(totalBytes, lang),
              })
            : t("onboarding.shell.continue")}
        </Button>
      }
    >
      <ScreenMain
        header={
          <ScreenHeader
            title={t("onboarding.models.title")}
            sub={t("onboarding.models.subtitle")}
          />
        }
      >
        <div className="mx-auto flex w-full max-w-[560px] flex-col">
          {label(t("onboarding.models.speech"))}
          <div className="flex w-full items-center gap-[12px] rounded-panel border-[1.5px] border-line bg-background px-5 py-[12px] text-start text-small">
            <span className="grid size-9 shrink-0 place-items-center rounded-[9px] bg-wash text-ink-2">
              <Mic size={18} aria-hidden="true" />
            </span>
            <span className="flex min-w-0 flex-col">
              <span className="flex items-center gap-[8px] font-semibold text-text">
                <span className="truncate">{speech.name}</span>
                {isPick?.role === "pick" && (
                  <span className="rounded-full border border-line px-[7px] text-[11px] font-medium text-ink-2">
                    {t("onboarding.models.recommended")}
                  </span>
                )}
              </span>
              <span className="flex items-center gap-[6px] text-ink-3">
                <GradeChip letter={grade.letter} label={grade.label} dense />
                {t("onboarding.models.onMac", {
                  size: formatModelSize(speechMb),
                })}
              </span>
            </span>
            <Button
              variant="ghost"
              size="sm"
              className="ms-auto"
              onClick={() => setSpeechOpen(true)}
            >
              {t("onboarding.models.change")}
            </Button>
          </div>
          <div className="h-[18px]" />
          {label(t("onboarding.models.notes"))}
          <div
            className={`grid gap-[10px] ${noGemma ? "grid-cols-1" : "grid-cols-2"}`}
          >
            {!noGemma &&
              tile(
                "gemma",
                <Sparkles size={16} />,
                "Gemma 4 E4B",
                small
                  ? t("onboarding.models.memory", {
                      needs: gigabytes(SUMMARY_NEEDS_BYTES, lang),
                      has: macMemory(summary.memory, lang),
                    })
                  : t("onboarding.models.gemmaLine"),
                gigabytes(SUMMARY_DOWNLOAD_BYTES, lang),
              )}
            {cli && info ? (
              tile(
                "cli",
                <Cloud size={16} />,
                info.name,
                t("onboarding.models.cliLine", { account: info.account }),
                <span className="ms-[6px] rounded-full border border-logo-primary/50 px-[6px] text-[10.5px] font-medium text-accent-ink">
                  {t(
                    small || noGemma
                      ? "onboarding.models.recommended"
                      : "onboarding.models.found",
                  )}
                </span>,
              )
            ) : (
              <div className="flex min-w-0 flex-col gap-[6px] rounded-panel border-[1.5px] border-dashed border-line px-4 py-[12px] text-start text-small">
                <span className="flex items-center gap-[10px]">
                  <span className="grid size-8 shrink-0 place-items-center rounded-[8px] bg-wash text-ink-3">
                    <Cloud size={16} />
                  </span>
                  <span className="font-semibold text-ink-2">
                    {t("onboarding.models.noCliName")}
                  </span>
                </span>
                <span className="text-ink-3">
                  {t("onboarding.models.noCliLine")}{" "}
                  <button
                    type="button"
                    onClick={() => void searchAgain()}
                    className="inline-flex cursor-pointer items-center gap-[3px] font-medium text-accent-ink"
                  >
                    <Search size={12} /> {t("onboarding.models.searchAgain")}
                  </button>
                </span>
              </div>
            )}
          </div>
          <div className="mt-[10px] min-h-[40px]">
            {pickedNotes === "cli" && info && (
              <p className="m-0 flex items-start gap-[8px] text-start text-small leading-[1.45] text-ink-2">
                <Cloud size={14} className="mt-[3px] shrink-0 text-ink-3" />
                <span>
                  {t(
                    noGemma
                      ? info === CLI_INFO.claude_cli
                        ? "onboarding.models.consentNoGemmaClaude"
                        : "onboarding.models.consentNoGemma"
                      : "onboarding.models.consent",
                    {
                      vendor: info.vendor,
                      account: info.account,
                    },
                  )}
                </span>
              </p>
            )}
          </div>
          <button
            type="button"
            onClick={() => setNotes("later")}
            className={`mt-[10px] cursor-pointer self-start text-small ${pickedNotes === "later" ? "font-semibold text-text" : "text-ink-3 hover:text-ink-2"}`}
          >
            {pickedNotes === "later" ? "✓ " : ""}
            {t("onboarding.models.later")}
          </button>
        </div>
      </ScreenMain>
    </OnboardingShell>
  );
};
