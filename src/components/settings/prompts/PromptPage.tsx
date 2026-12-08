import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Bot, Check, ChevronRight, Copy, RotateCw } from "lucide-react";
import { commands } from "@/bindings";
import { Button } from "../../ui/Button";
import { copyToClipboard } from "../history/clipboard";
import {
  backToSummary,
  usePrompt,
  usePromptTitle,
  type PromptTarget,
} from "./prompts";

/** Where the `sokki` command is when it isn't on the PATH (CLI.md). */
const SOKKI_BINARY =
  "/Applications/Sokki.app/Contents/Resources/resources/bin/sokki";

const LINK =
  "cursor-pointer rounded text-accent-ink hover:underline focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary";

/** One prompt on its own page (design A, Robin 7.12.2026): breadcrumbs back
 * to where the person came from, the whole text to edit, a prompt to copy
 * for their own LLM, and, coming from a meeting, "Neu zusammenfassen". */
export const PromptPage: React.FC<{
  target: PromptTarget;
  /** The first crumb when no meeting led here: back to Einstellungen. */
  onBack: () => void;
  /** A step between Einstellungen and the prompt (the list of prompts). */
  via?: { label: string; onClick: () => void };
}> = ({ target, onBack, via }) => {
  const { t } = useTranslation();
  const { name, meeting } = target;
  const title = usePromptTitle(name);
  const { text, own, state, save, ready } = usePrompt(name);
  const [draft, setDraft] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  // The last save, so "Neu zusammenfassen" writes with the new text.
  const saving = useRef<Promise<void>>(Promise.resolve());
  const latest = useRef({ draft, save });
  latest.current = { draft, save };
  const flush = () => {
    const { draft, save } = latest.current;
    if (draft !== null) {
      latest.current.draft = null;
      saving.current = save(draft).then(() => setDraft(null));
    }
    return saving.current;
  };
  // Leaving the page (the sidebar) keeps what was typed.
  useEffect(() => () => void flush(), [name]);

  if (!ready) return null;
  const rewrite = async () => {
    if (!meeting) return;
    await flush();
    // The meeting says "being written" as soon as it is shown again.
    await commands.rewriteMeetingSummary(meeting.id);
    backToSummary(meeting.id);
  };
  const copy = async () => {
    await copyToClipboard(
      t("prompts.copyText", {
        title,
        get: `sokki prompt get ${name}`,
        set: `sokki prompt set ${name}`,
        path: SOKKI_BINARY,
        fields: "{{…}}",
      }),
    );
    setCopied(true);
    window.setTimeout(() => setCopied(false), 2000);
  };

  return (
    <div
      className="flex w-full max-w-[720px] flex-col gap-3 pt-3 pb-8"
      data-prompt-page={name}
    >
      <nav
        className="flex min-w-0 items-center gap-1.5 text-[12.5px] text-ink-3"
        data-crumbs
      >
        <button
          type="button"
          className={`${LINK} truncate`}
          onClick={() => (meeting ? backToSummary(meeting.id) : onBack())}
        >
          {meeting ? meeting.title : t("sokki.settings.title")}
        </button>
        {via && (
          <>
            <ChevronRight width={13} height={13} aria-hidden="true" />
            <button
              type="button"
              className={`${LINK} truncate`}
              onClick={via.onClick}
            >
              {via.label}
            </button>
          </>
        )}
        <ChevronRight width={13} height={13} aria-hidden="true" />
        <span className="shrink-0 text-text" aria-current="page">
          {title}
        </span>
      </nav>
      <header>
        <h1 className="font-display text-[20px] font-[650] leading-tight">
          {title}
        </h1>
        {name === "summary" && (
          <p className="mt-0.5 text-[12.5px] text-ink-3">
            {t("prompts.forAll")}
          </p>
        )}
      </header>
      <textarea
        className="h-[300px] w-full resize-y rounded-[8px] border border-line bg-wash px-3 py-2 font-mono text-[12px] leading-[19px] focus:border-logo-primary focus:outline-none"
        value={draft ?? text}
        spellCheck={false}
        aria-label={title}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={() => void flush()}
        data-prompt-text
      />
      {name === "summary" && (
        <p className="text-[12px] text-ink-3">
          {t("prompts.fields", { fields: "{{…}}" })}
        </p>
      )}
      <p className="flex flex-wrap items-center gap-x-2 gap-y-1 text-[12.5px] text-ink-2">
        <Bot width={14} height={14} aria-hidden="true" />
        {t("prompts.llm")}
        <button
          type="button"
          onClick={() => void copy()}
          className={`${LINK} inline-flex items-center gap-1`}
          data-prompt-copy
        >
          {copied ? (
            <Check width={13} height={13} />
          ) : (
            <Copy width={13} height={13} />
          )}
          {copied ? t("meetings.details.copied") : t("prompts.copy")}
        </button>
      </p>
      {/* The button keeps its place while the text to its left changes: it
          is clicked straight from typing, and the save on blur must not move
          it away from under the mouse. */}
      <div className="flex items-start gap-3 text-[12px] text-ink-3">
        <div className="flex min-h-[28px] min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-1">
          <span data-prompt-state>{state}</span>
          {own && (
            <button
              type="button"
              // Keeps the field's blur from saving over the reset.
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => {
                latest.current.draft = null;
                setDraft(null);
                saving.current = save("");
              }}
              className="cursor-pointer rounded text-ink-2 hover:text-text hover:underline focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
              data-prompt-reset
            >
              {t("prompts.reset")}
            </button>
          )}
        </div>
        {meeting && (
          <Button
            variant="primary"
            size="sm"
            className="inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap"
            onClick={() => void rewrite()}
            data-prompt-rewrite
          >
            <RotateCw width={12} height={12} />
            {t("prompts.rewrite")}
          </Button>
        )}
      </div>
    </div>
  );
};
