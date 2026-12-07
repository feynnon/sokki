import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type MeetingSettings } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { openMeetingAt } from "@/stores/meetingStore";
import { useFormatLocale } from "../meetings/useFormatLocale";

/** The prompts the person can read and replace: Einstellungen › Prompts,
 * and `sokki prompt …` (CLI.md) under the same names. */
export type PromptName = "summary" | "coach" | "coach-week";
export const PROMPT_NAMES: PromptName[] = ["summary", "coach", "coach-week"];

/** The settings keys of one prompt; "" in `text` is Sokki's. */
const KEYS = {
  summary: ["summary_prompt", "summary_prompt_by", "summary_prompt_at_ms"],
  coach: [
    "coach_profile_prompt",
    "coach_profile_prompt_by",
    "coach_profile_prompt_at_ms",
  ],
  "coach-week": [
    "coach_week_prompt",
    "coach_week_prompt_by",
    "coach_week_prompt_at_ms",
  ],
} as const;

export function usePromptTitle(name: PromptName): string {
  const { t } = useTranslation();
  if (name === "summary") return t("prompts.summary");
  return `${t("coach.title")}: ${t(name === "coach" ? "coach.profile.whoTitle" : "coach.profile.weekTitle")}`;
}

/** One prompt: its text, whose it is, who changed it last, and saving. */
export function usePrompt(name: PromptName) {
  const { t } = useTranslation();
  const locale = useFormatLocale();
  const { settings, refreshSettings } = useSettings();
  const m = settings?.meetings as MeetingSettings | undefined;
  const [fallback, setFallback] = useState("");
  useEffect(() => {
    const load =
      name === "summary"
        ? commands.summaryDefaultPrompt()
        : commands.coachDefaultPrompt(name === "coach" ? "who" : "week");
    void load.then(setFallback);
  }, [name]);
  const [textKey, byKey, atKey] = KEYS[name];
  const own = ((m?.[textKey] ?? "") as string).trim() !== "";
  const by = (m?.[byKey] ?? "") as string;
  const atMs = (m?.[atKey] ?? 0) as number;
  const when = atMs
    ? new Date(atMs).toLocaleString(locale, {
        day: "numeric",
        month: "short",
        hour: "2-digit",
        minute: "2-digit",
      })
    : "";
  const state = [
    own ? t("prompts.own") : t("prompts.sokki"),
    by &&
      t("prompts.changedBy", {
        who: by === "app" ? t("prompts.byYou") : by,
        when,
      }),
  ]
    .filter(Boolean)
    .join(" · ");

  /** Saves `text` as the person's; Sokki's own text (or "") is Sokki's. */
  const save = async (text: string) => {
    if (!m) return;
    const next = text.trim() === fallback.trim() ? "" : text;
    if (next === ((m[textKey] ?? "") as string)) return;
    await commands.setMeetingSettings({
      ...m,
      [textKey]: next,
      [byKey]: "app",
      [atKey]: Date.now(),
    } as MeetingSettings);
    await refreshSettings();
  };

  return {
    text: own ? ((m?.[textKey] ?? "") as string) : fallback,
    own,
    state,
    save,
    ready: !!m,
  };
}

/** Where a prompt page was opened from, for its breadcrumbs. */
export interface PromptTarget {
  name: PromptName;
  /** The meeting whose summary led here. */
  meeting?: { id: string; title: string };
}

let pending: PromptTarget | null = null;

/** The prompt page asked for, without taking it. */
export const peekPrompt = () => pending;
export function takePrompt(): PromptTarget | null {
  const p = pending;
  pending = null;
  return p;
}

/** Opens a prompt's page under Einstellungen. */
export function openPrompt(target: PromptTarget) {
  pending = target;
  window.dispatchEvent(
    new CustomEvent("sokki-open-section", { detail: "settings" }),
  );
  window.dispatchEvent(new CustomEvent("sokki-settings-prompt"));
}

/** Back to a meeting's summary. */
export const backToSummary = (id: string) => openMeetingAt(id, null, "summary");
