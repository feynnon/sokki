import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ChevronDown, ChevronRight, SquareTerminal } from "lucide-react";
import { commands, type MeetingSettings } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import { SettingContainer } from "@/components/ui/SettingContainer";
import { ToggleSwitch } from "@/components/ui/ToggleSwitch";
import { Dropdown } from "@/components/ui/Dropdown";
import { useFormatLocale } from "../meetings/useFormatLocale";
import {
  BUILTIN_MODEL,
  languageModelName,
  selectedLanguageModel,
} from "../models/LanguageModels";
import { CLI_INFO, useFoundClis } from "../models/CliModels";
import { SETTINGS_ANCHOR } from "./settingsFocus";

/** The command that shows and sets the prompt (CLI.md); not translated. */
const PROMPT_COMMAND = "sokki coach prompt";

/** Who changed the prompt, as the line under it says it. */
function changedBy(by: string, you: string): string {
  if (!by) return "";
  return by === "app" ? you : by;
}

/** Einstellungen › Coach: the margin notes, the weekly profile, the model
 * that writes it and its prompt (folded; who changed it last, also through
 * `sokki coach prompt`). `glow`: just arrived from the coach's gear. */
export const CoachGroup: React.FC<{ glow?: boolean }> = ({ glow }) => {
  const { t } = useTranslation();
  const locale = useFormatLocale();
  const { settings, refreshSettings } = useSettings();
  const m = settings?.meetings as MeetingSettings | undefined;
  const { found } = useFoundClis();
  const [open, setOpen] = useState(false);
  const [fallback, setFallback] = useState("");
  const [draft, setDraft] = useState<string | null>(null);

  useEffect(() => {
    void commands.coachDefaultPrompt().then(setFallback);
  }, []);

  if (!m) return null;
  const save = async (patch: Partial<MeetingSettings>) => {
    await commands.setMeetingSettings({ ...m, ...patch });
    await refreshSettings();
  };
  const own = (m.coach_profile_prompt ?? "").trim() !== "";
  const prompt = own ? (m.coach_profile_prompt ?? "") : fallback;
  const savePrompt = (text: string) => {
    const mine = text.trim() === fallback.trim() ? "" : text;
    if (mine === (m.coach_profile_prompt ?? "")) return;
    void save({
      coach_profile_prompt: mine,
      coach_profile_prompt_by: "app",
      coach_profile_prompt_at_ms: Date.now(),
    });
  };

  const summary = selectedLanguageModel(m);
  const options = [
    {
      value: "",
      label: t("coach.settings.modelSame", {
        name: languageModelName(summary, t("coach.settings.modelOff")),
      }),
    },
  ];
  for (const f of found ?? []) {
    const info = CLI_INFO[f.provider];
    if (!info) continue;
    for (const mdl of info.models) {
      const value = `${f.provider}|${mdl.value}`;
      options.push({ value, label: languageModelName(value, "") });
    }
  }
  options.push({
    value: BUILTIN_MODEL,
    label: languageModelName(BUILTIN_MODEL, ""),
  });
  const pick = m.coach_profile_model ?? "";
  if (pick && !options.some((o) => o.value === pick))
    options.push({ value: pick, label: languageModelName(pick, "") });

  const by = changedBy(
    m.coach_profile_prompt_by ?? "",
    t("coach.settings.byYou"),
  );
  const at = m.coach_profile_prompt_at_ms
    ? new Date(m.coach_profile_prompt_at_ms).toLocaleString(locale, {
        day: "numeric",
        month: "short",
        hour: "2-digit",
        minute: "2-digit",
      })
    : "";

  return (
    <SettingsGroup
      title={t("coach.settings.group")}
      anchor={SETTINGS_ANCHOR.coach}
      cardClassName={glow ? "sk-arrive" : ""}
    >
      <ToggleSwitch
        grouped
        descriptionMode="inline"
        label={t("coach.settings.marks")}
        description={t("coach.settings.marksDescription")}
        checked={m.coach_enabled}
        onChange={(v) => void save({ coach_enabled: v })}
      />
      <ToggleSwitch
        grouped
        descriptionMode="inline"
        label={t("coach.settings.auto")}
        description={t("coach.settings.autoDescription")}
        checked={m.coach_profile_auto ?? true}
        onChange={(v) => void save({ coach_profile_auto: v })}
      />
      <SettingContainer
        grouped
        descriptionMode="inline"
        title={t("coach.settings.model")}
        description={t("coach.settings.modelDescription")}
      >
        <Dropdown
          options={options}
          selectedValue={pick}
          onSelect={(v) => void save({ coach_profile_model: v })}
        />
      </SettingContainer>
      <div className="px-4 py-3 flex flex-col gap-2" data-coach-prompt>
        <div className="flex items-start justify-between gap-6">
          <div className="min-w-0">
            <h3 className="text-[14px] font-medium leading-5">
              {t("coach.settings.prompt")}
            </h3>
            <p
              className="text-[12.5px] leading-[18px] text-ink-3 mt-0.5"
              data-coach-prompt-state
            >
              {[
                own
                  ? t("coach.settings.promptOwn")
                  : t("coach.settings.promptSokki"),
                by && t("coach.settings.changedBy", { who: by, when: at }),
              ]
                .filter(Boolean)
                .join(" · ")}
            </p>
          </div>
          <button
            type="button"
            onClick={() => setOpen((o) => !o)}
            aria-expanded={open}
            className="shrink-0 inline-flex items-center gap-1 text-[13px] text-logo-primary cursor-pointer hover:underline focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary rounded"
            data-coach-prompt-toggle
          >
            {open ? t("coach.settings.hide") : t("coach.settings.show")}
            {open ? (
              <ChevronDown width={14} height={14} />
            ) : (
              <ChevronRight width={14} height={14} />
            )}
          </button>
        </div>
        {open && (
          <textarea
            className="w-full min-h-[260px] rounded-[8px] border border-line bg-wash px-3 py-2 font-mono text-[12px] leading-[18px] resize-y focus:outline-none focus:border-logo-primary"
            value={draft ?? prompt}
            spellCheck={false}
            aria-label={t("coach.settings.prompt")}
            onChange={(e) => setDraft(e.target.value)}
            onBlur={() => {
              if (draft !== null) savePrompt(draft);
              setDraft(null);
            }}
            data-coach-prompt-text
          />
        )}
        <p className="flex flex-wrap items-center gap-1.5 text-[12.5px] leading-[18px] text-ink-3">
          <SquareTerminal width={13} height={13} aria-hidden="true" />
          {t("coach.settings.cli")}
          <code className="font-mono text-[11.5px] text-text bg-wash border border-line rounded-[5px] px-1.5">
            {PROMPT_COMMAND}
          </code>
        </p>
        {own && (
          <button
            type="button"
            onClick={() => {
              setDraft(null);
              void save({
                coach_profile_prompt: "",
                coach_profile_prompt_by: "app",
                coach_profile_prompt_at_ms: Date.now(),
              });
            }}
            className="self-start text-[12.5px] text-ink-2 cursor-pointer hover:text-text hover:underline focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary rounded"
            data-coach-prompt-reset
          >
            {t("coach.settings.reset")}
          </button>
        )}
      </div>
    </SettingsGroup>
  );
};
