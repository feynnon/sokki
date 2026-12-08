import React from "react";
import { useTranslation } from "react-i18next";
import { ChevronRight } from "lucide-react";
import { openMeeting } from "@/stores/meetingStore";

/** Einstellungen's own pages, beside the long page of groups (Leiste 1,
 * Robin 8.12.2026: Personen and Wörterbuch moved into Einstellungen). */
export type SettingsPageName = "people" | "vocabulary" | "prompts";

export interface SettingsPageTarget {
  page: SettingsPageName;
  /** Personen: the person to show first (the card's "Alle Personen"). */
  person?: string;
  /** The meeting that led here, for the breadcrumbs. */
  meeting?: { id: string; title: string };
}

let pending: SettingsPageTarget | null = null;

/** The page asked for, without taking it (a state initializer may run twice
 * in development). */
export const peekSettingsPage = () => pending;
export function takeSettingsPage(): SettingsPageTarget | null {
  const p = pending;
  pending = null;
  return p;
}

export const SETTINGS_PAGE_EVENT = "sokki-settings-page";

/** Opens Einstellungen at one of its pages. */
export function openSettingsPage(target: SettingsPageTarget) {
  pending = target;
  window.dispatchEvent(
    new CustomEvent("sokki-open-section", { detail: "settings" }),
  );
  window.dispatchEvent(new CustomEvent(SETTINGS_PAGE_EVENT));
}

const LINK =
  "cursor-pointer truncate rounded text-accent-ink hover:underline focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary";

/** The breadcrumbs on top of an Einstellungen page (docs/design/navigation.md):
 * the meeting that led here, else Einstellungen; then the steps between. */
export const SettingsCrumbs: React.FC<{
  meeting?: { id: string; title: string };
  onSettings: () => void;
  steps?: { label: string; onClick: () => void }[];
  current: string;
}> = ({ meeting, onSettings, steps = [], current }) => {
  const { t } = useTranslation();
  return (
    <nav
      className="flex min-w-0 items-center gap-1.5 text-[12.5px] text-ink-3"
      data-crumbs
    >
      <button
        type="button"
        className={LINK}
        onClick={() => (meeting ? openMeeting(meeting.id) : onSettings())}
      >
        {meeting ? meeting.title : t("sokki.settings.title")}
      </button>
      {steps.map((s) => (
        <React.Fragment key={s.label}>
          <ChevronRight width={13} height={13} aria-hidden="true" />
          <button type="button" className={LINK} onClick={s.onClick}>
            {s.label}
          </button>
        </React.Fragment>
      ))}
      <ChevronRight width={13} height={13} aria-hidden="true" />
      <span className="shrink-0 text-text" aria-current="page">
        {current}
      </span>
    </nav>
  );
};
