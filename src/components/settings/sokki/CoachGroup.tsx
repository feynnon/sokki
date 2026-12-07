import React from "react";
import { useTranslation } from "react-i18next";
import { ChevronRight } from "lucide-react";
import { commands, type MeetingSettings } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import { SettingContainer } from "@/components/ui/SettingContainer";
import { ToggleSwitch } from "@/components/ui/ToggleSwitch";
import { Dropdown } from "@/components/ui/Dropdown";
import { openPrompt, usePrompt } from "../prompts/prompts";
import {
  BUILTIN_MODEL,
  languageModelName,
  selectedLanguageModel,
} from "../models/LanguageModels";
import { CLI_INFO, useFoundClis } from "../models/CliModels";
import { SETTINGS_ANCHOR } from "./settingsFocus";

/** One of the coach's prompts: whose it is, and its page. */
const PromptLink: React.FC<{ name: "coach" | "coach-week" }> = ({ name }) => {
  const { t } = useTranslation();
  const { state } = usePrompt(name);
  return (
    <button
      type="button"
      onClick={() => openPrompt({ name })}
      className="flex w-full cursor-pointer items-center justify-between gap-6 px-4 py-3 text-start hover:bg-wash focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
      data-coach-prompt={name === "coach" ? "who" : "week"}
    >
      <span className="min-w-0">
        <span className="block text-[14px] font-medium leading-5">
          {t(
            name === "coach"
              ? "coach.settings.promptWho"
              : "coach.settings.promptWeek",
          )}
        </span>
        <span
          className="mt-0.5 block text-[12.5px] leading-[18px] text-ink-3"
          data-coach-prompt-state
        >
          {state}
        </span>
      </span>
      <ChevronRight width={16} height={16} className="shrink-0 text-ink-3" />
    </button>
  );
};

/** Einstellungen › Coach: the margin notes, the pages written on their own,
 * the model that writes them and their two prompts, each on its page under
 * Einstellungen › Prompts. `glow`: just arrived from the coach's gear. */
export const CoachGroup: React.FC<{ glow?: boolean }> = ({ glow }) => {
  const { t } = useTranslation();
  const { settings, refreshSettings } = useSettings();
  const m = settings?.meetings as MeetingSettings | undefined;
  const { found } = useFoundClis();

  if (!m) return null;
  const save = async (patch: Partial<MeetingSettings>) => {
    await commands.setMeetingSettings({ ...m, ...patch });
    await refreshSettings();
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
        label={t("coach.settings.autoPages")}
        description={t("coach.settings.autoPagesDescription")}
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
      <PromptLink name="coach" />
      <PromptLink name="coach-week" />
    </SettingsGroup>
  );
};
