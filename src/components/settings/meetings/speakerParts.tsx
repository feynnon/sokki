import React, { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { ChevronRight, Users } from "lucide-react";
import { openSettingsPage } from "../sokki/settingsPages";

/** Pieces the speaker chips' cards share (SpeakerChips, SpeakerCard). */

/** Someone Sokki knows, offered while a name is typed. */
export type Person = { name: string; emails: string[]; me: boolean };

/** Where a card hangs: under the clicked chip, kept inside the column. */
export type CardAt = { top: number; left: number; arrow: number };

export const PANEL_W = 300;
/** The named speaker's card (design B) is a little wider. */
export const CARD_W = 320;

export const FIELD =
  "w-full h-8 px-2.5 rounded-md bg-wash border border-line text-[13px] text-text placeholder:text-ink-3 focus:outline-none focus:border-logo-primary";

export const initials = (n: string) =>
  n
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((w) => w[0]?.toUpperCase() ?? "")
    .join("");

/** Closes a card on Esc or a click outside it (not on a chip, which
 * toggles the card itself). */
export function useDismiss(
  card: React.RefObject<HTMLDivElement>,
  close: () => void,
) {
  const closeRef = useRef(close);
  closeRef.current = close;
  useEffect(() => {
    const down = (e: MouseEvent) => {
      const target = e.target as Node;
      const chip = (target as Element).closest?.("[aria-expanded]");
      if (card.current && !card.current.contains(target) && !chip)
        closeRef.current();
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") closeRef.current();
    };
    document.addEventListener("mousedown", down);
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("mousedown", down);
      document.removeEventListener("keydown", key);
    };
  }, []);
}

export const CardShell: React.FC<{
  label: string;
  at: CardAt;
  card: React.RefObject<HTMLDivElement>;
  width?: number;
  /** Extra classes, e.g. a tighter line height. */
  className?: string;
  children: React.ReactNode;
}> = ({ label, at, card, width = PANEL_W, className = "", children }) => (
  <div
    ref={card}
    role="dialog"
    aria-label={label}
    style={{ top: at.top, left: at.left, width }}
    className={`vb-card p-3 flex flex-col gap-2.5 absolute z-20 border border-line-strong shadow-[0_16px_40px_rgba(0,0,0,0.45)] ${className}`}
  >
    <span
      aria-hidden="true"
      style={{ left: at.arrow }}
      className="absolute -top-[6px] size-[10px] rotate-45 bg-[var(--vb-card)] border-l border-t border-line-strong"
    />
    {children}
  </div>
);

/** "Alle Personen" at the foot of a person's card (Robin 8.12.2026: "Was
 * wenn ich dort auf ‚alle Personen‘ gehen kann"): Einstellungen › Personen
 * with this person shown, breadcrumbs back to the meeting. */
export const AllPeopleRow: React.FC<{
  person?: string;
  meeting: { id: string; title: string };
  /** Closes the card first, which keeps what was typed. */
  onLeave: () => void;
}> = ({ person, meeting, onLeave }) => {
  const { t } = useTranslation();
  return (
    <div className="-mx-1 flex flex-col border-t border-line pt-2">
      <button
        type="button"
        onClick={() => {
          onLeave();
          openSettingsPage({ page: "people", person, meeting });
        }}
        className="flex h-8 cursor-pointer items-center gap-2 rounded-md px-1.5 text-start text-[13px] font-medium text-accent-ink hover:bg-wash focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
        data-all-people
      >
        <Users width={14} height={14} aria-hidden="true" />
        <span className="flex-1">{t("speakers.allPeople")}</span>
        <ChevronRight width={14} height={14} aria-hidden="true" />
      </button>
    </div>
  );
};
