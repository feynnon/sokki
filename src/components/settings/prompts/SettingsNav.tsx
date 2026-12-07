import React from "react";
import { useTranslation } from "react-i18next";
import { useOsType } from "@/hooks/useOsType";
import { PROMPT_NAMES, usePromptTitle, type PromptName } from "./prompts";

/** The groups of the Einstellungen page the sub-sidebar jumps to, in the
 * page's order: element id and label. */
export const SETTINGS_SECTIONS = [
  ["sokki-settings-sharing", "sokki.settings.sharing"],
  ["sokki-settings-data", "sokki.voice.title"],
  ["sokki-settings-appearance", "sokki.settings.appearance"],
  ["sokki-settings-dictation", "sokki.settings.dictation"],
  ["sokki-settings-typing", "sokki.settings.typing"],
  ["sokki-settings-meetings", "sokki.settings.meetings"],
  ["sokki-settings-coach", "coach.settings.group"],
  ["sokki-settings-sound", "sokki.sound.title"],
  ["sokki-settings-application", "sokki.settings.application"],
  ["sokki-settings-ai", "aiPrograms.title"],
  ["sokki-settings-developer", "sokki.developer.title"],
] as const;

/** Groups the page only shows on a Mac. */
const MAC_ONLY: string[] = [
  "sokki-settings-typing",
  "sokki-settings-coach",
  "sokki-settings-developer",
];

const entry = (on: boolean) =>
  `w-full cursor-pointer truncate rounded-[6px] px-2.5 py-[5px] text-start text-[13px] focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary ${
    on ? "bg-line text-text" : "text-ink-2 hover:bg-wash hover:text-text"
  }`;

const PromptEntry: React.FC<{
  name: PromptName;
  on: boolean;
  onOpen: () => void;
}> = ({ name, on, onOpen }) => {
  const title = usePromptTitle(name);
  return (
    <button
      type="button"
      className={entry(on)}
      aria-current={on ? "page" : undefined}
      onClick={onOpen}
      title={title}
      data-prompt-entry={name}
    >
      {title}
    </button>
  );
};

/** Einstellungen's own sidebar (design A, Robin 7.12.2026): the page's
 * groups, then "Prompts", each on a page of its own. */
export const SettingsNav: React.FC<{
  section: string;
  prompt: PromptName | null;
  onSection: (id: string) => void;
  onPrompt: (name: PromptName) => void;
}> = ({ section, prompt, onSection, onPrompt }) => {
  const { t } = useTranslation();
  // Meetings and the coach, and so their prompts, are macOS only.
  const mac = useOsType() === "macos";
  return (
    <nav
      className="flex w-[210px] shrink-0 flex-col gap-px overflow-y-auto border-e border-line px-2 py-4"
      aria-label={t("sokki.settings.title")}
      data-settings-nav
    >
      {SETTINGS_SECTIONS.filter(([id]) => mac || !MAC_ONLY.includes(id)).map(
        ([id, label]) => (
          <button
            key={id}
            type="button"
            className={entry(!prompt && section === id)}
            onClick={() => onSection(id)}
            data-settings-section={id}
          >
            {t(label)}
          </button>
        ),
      )}
      {mac && (
        <>
          <p className="px-2.5 pt-4 pb-1 text-[11px] font-semibold uppercase tracking-[0.06em] text-ink-3">
            {t("prompts.group")}
          </p>
          {PROMPT_NAMES.map((name) => (
            <PromptEntry
              key={name}
              name={name}
              on={prompt === name}
              onOpen={() => onPrompt(name)}
            />
          ))}
        </>
      )}
    </nav>
  );
};
