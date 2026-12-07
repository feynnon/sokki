import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ChevronDown, ChevronRight, SquareTerminal } from "lucide-react";
import { commands, type MeetingSettings, type ProfileKind } from "@/bindings";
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

/** The setting fields of one page's prompt. */
const PROMPT_FIELDS = {
  who: {
    text: "coach_profile_prompt",
    by: "coach_profile_prompt_by",
    at: "coach_profile_prompt_at_ms",
  },
  week: {
    text: "coach_week_prompt",
    by: "coach_week_prompt_by",
    at: "coach_week_prompt_at_ms",
  },
} as const;

/** One page's prompt, folded: Sokki's or the person's own, who changed it
 * last (also through `sokki coach prompt`), the terminal command, and
 * "Sokkis Prompt wiederherstellen". */
const PromptBlock: React.FC<{
  kind: ProfileKind;
  m: MeetingSettings;
  save: (patch: Partial<MeetingSettings>) => Promise<void>;
}> = ({ kind, m, save }) => {
  const { t } = useTranslation();
  const locale = useFormatLocale();
  const [open, setOpen] = useState(false);
  const [fallback, setFallback] = useState("");
  const [draft, setDraft] = useState<string | null>(null);
  useEffect(() => {
    void commands.coachDefaultPrompt(kind).then(setFallback);
  }, [kind]);
  const f = PROMPT_FIELDS[kind];
  const mine = (m[f.text] ?? "") as string;
  const own = mine.trim() !== "";
  const prompt = own ? mine : fallback;
  const title =
    kind === "who"
      ? t("coach.settings.promptWho")
      : t("coach.settings.promptWeek");
  const command = kind === "who" ? PROMPT_COMMAND : `${PROMPT_COMMAND} --week`;
  const write = (text: string) =>
    void save({
      [f.text]: text,
      [f.by]: "app",
      [f.at]: Date.now(),
    } as Partial<MeetingSettings>);
  const savePrompt = (text: string) => {
    const next = text.trim() === fallback.trim() ? "" : text;
    if (next === mine) return;
    write(next);
  };
  const by = changedBy((m[f.by] ?? "") as string, t("coach.settings.byYou"));
  const atMs = (m[f.at] ?? 0) as number;
  const at = atMs
    ? new Date(atMs).toLocaleString(locale, {
        day: "numeric",
        month: "short",
        hour: "2-digit",
        minute: "2-digit",
      })
    : "";
  return (
    <div className="px-4 py-3 flex flex-col gap-2" data-coach-prompt={kind}>
      <div className="flex items-start justify-between gap-6">
        <div className="min-w-0">
          <h3 className="text-[14px] font-medium leading-5">{title}</h3>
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
          aria-label={title}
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
          {command}
        </code>
      </p>
      {own && (
        <button
          type="button"
          onClick={() => {
            setDraft(null);
            write("");
          }}
          className="self-start text-[12.5px] text-ink-2 cursor-pointer hover:text-text hover:underline focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary rounded"
          data-coach-prompt-reset
        >
          {t("coach.settings.reset")}
        </button>
      )}
    </div>
  );
};

/** Einstellungen › Coach: the margin notes, the pages written on their own,
 * the model that writes them and their two prompts (folded; who changed
 * each last, also through `sokki coach prompt [--week]`). `glow`: just
 * arrived from the coach's gear. */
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
      <PromptBlock kind="who" m={m} save={save} />
      <PromptBlock kind="week" m={m} save={save} />
    </SettingsGroup>
  );
};
