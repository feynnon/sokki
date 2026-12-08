import React from "react";
import { useTranslation } from "react-i18next";
import { ChevronRight } from "lucide-react";
import { Page, PageHeader } from "../sokki/parts";
import {
  PROMPT_NAMES,
  usePrompt,
  usePromptTitle,
  type PromptName,
} from "./prompts";

const Row: React.FC<{ name: PromptName; onOpen: () => void }> = ({
  name,
  onOpen,
}) => {
  const { t } = useTranslation();
  const title = usePromptTitle(name);
  const { own, ready } = usePrompt(name);
  return (
    <button
      type="button"
      onClick={onOpen}
      className="flex min-h-[52px] w-full cursor-pointer items-center justify-between gap-3 px-4 text-start hover:bg-wash focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
      data-prompt-entry={name}
    >
      <span className="flex min-w-0 flex-col">
        <span className="truncate text-[14px] font-medium">{title}</span>
        {ready && (
          <span className="text-[12px] text-ink-3">
            {own ? t("prompts.own") : t("prompts.sokki")}
          </span>
        )}
      </span>
      <ChevronRight
        width={16}
        height={16}
        className="shrink-0 text-ink-3"
        aria-hidden="true"
      />
    </button>
  );
};

/** Einstellungen › Prompts (Leiste 1, Robin 8.12.2026): the three prompts
 * behind one entry, each opening its own page. */
export const PromptsIndex: React.FC<{
  crumbs: React.ReactNode;
  onOpen: (name: PromptName) => void;
}> = ({ crumbs, onOpen }) => {
  const { t } = useTranslation();
  return (
    <Page>
      {crumbs}
      <PageHeader title={t("prompts.group")} />
      <div className="vb-card divide-y divide-line overflow-hidden">
        {PROMPT_NAMES.map((name) => (
          <Row key={name} name={name} onOpen={() => onOpen(name)} />
        ))}
      </div>
    </Page>
  );
};
