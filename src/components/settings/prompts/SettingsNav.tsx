import { hasMeetings } from "@/lib/platform";
import React from "react";
import { useTranslation } from "react-i18next";
import {
  AudioLines,
  BookOpen,
  Lightbulb,
  MessageSquareText,
  Mic,
  Shield,
  SlidersHorizontal,
  Terminal,
  Users,
  type LucideIcon,
} from "lucide-react";
import { useOsType } from "@/hooks/useOsType";
import type { SettingsPageName } from "../sokki/settingsPages";

/** One entry of Einstellungen's own sidebar: a part of the long page
 * (`anchor`, the element it scrolls to) or a page of its own (`page`). */
type NavEntry = {
  id: string;
  label: string;
  icon: LucideIcon;
  macOnly?: boolean;
} & ({ anchor: string } | { page: SettingsPageName });

/** Leiste 1 (Robin 8.12.2026, "ok passt"): nine entries with icons, the
 * same icons as the Sokki sidebar where they mean the same thing.
 * Darstellung, Ton and App are "Allgemein"; Diktat and Tippen "Diktat";
 * Teilen and Deine Daten "Daten & Teilen"; KI-Programme and Entwicklermodus
 * "Entwickler"; the three prompts sit behind "Prompts". */
export const SETTINGS_NAV: NavEntry[] = [
  {
    id: "general",
    label: "sokki.settings.nav.general",
    icon: SlidersHorizontal,
    anchor: "settings-part-general",
  },
  {
    id: "dictation",
    label: "sokki.settings.dictation",
    icon: AudioLines,
    anchor: "settings-part-dictation",
  },
  {
    id: "vocabulary",
    label: "sokki.nav.vocabulary",
    icon: BookOpen,
    page: "vocabulary",
  },
  {
    id: "meetings",
    label: "sokki.settings.meetings",
    icon: Mic,
    anchor: "settings-part-meetings",
    macOnly: true,
  },
  {
    id: "people",
    label: "speakers.people",
    icon: Users,
    page: "people",
    macOnly: true,
  },
  {
    id: "coach",
    label: "coach.settings.group",
    icon: Lightbulb,
    anchor: "settings-part-coach",
    macOnly: true,
  },
  {
    id: "data",
    label: "sokki.settings.nav.data",
    icon: Shield,
    anchor: "settings-part-data",
  },
  {
    id: "prompts",
    label: "prompts.group",
    icon: MessageSquareText,
    page: "prompts",
    macOnly: true,
  },
  {
    id: "developer",
    label: "sokki.settings.nav.developer",
    icon: Terminal,
    anchor: "settings-part-developer",
  },
];

/** The parts of the long page, in its order: what the scroll marks. */
export const SETTINGS_PARTS = SETTINGS_NAV.flatMap((e) =>
  "anchor" in e ? [e.anchor] : [],
);

const entry = (on: boolean) =>
  `flex w-full cursor-pointer items-center gap-2.5 truncate rounded-[6px] px-2.5 py-[5px] text-start text-[13px] focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary ${
    on ? "bg-line text-text" : "text-ink-2 hover:bg-wash hover:text-text"
  }`;

/** Einstellungen's own sidebar: every entry looks the same, whether it
 * scrolls the long page or opens a page (Robin 8.12.2026: "All the same"). */
export const SettingsNav: React.FC<{
  /** The part of the long page in view, or null on a page. */
  section: string | null;
  page: SettingsPageName | null;
  onSection: (anchor: string) => void;
  onPage: (page: SettingsPageName) => void;
}> = ({ section, page, onSection, onPage }) => {
  const { t } = useTranslation();
  // Meetings, Personen, the coach and the prompts come with meetings
  // (macOS and Windows).
  const mac = hasMeetings(useOsType());
  return (
    <nav
      className="flex w-[200px] shrink-0 flex-col gap-px overflow-y-auto border-e border-line px-2 py-4"
      aria-label={t("sokki.settings.title")}
      data-settings-nav
    >
      {SETTINGS_NAV.filter((e) => mac || !e.macOnly).map((e) => {
        const on =
          "page" in e ? page === e.page : !page && section === e.anchor;
        const Icon = e.icon;
        return (
          <button
            key={e.id}
            type="button"
            className={entry(on)}
            aria-current={on ? "page" : undefined}
            onClick={() => ("page" in e ? onPage(e.page) : onSection(e.anchor))}
            data-settings-section={e.id}
          >
            <Icon width={15} height={15} aria-hidden="true" />
            <span className="truncate">{t(e.label)}</span>
          </button>
        );
      })}
    </nav>
  );
};
