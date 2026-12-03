import React from "react";

interface SettingsGroupProps {
  title?: string;
  description?: string;
  children: React.ReactNode;
  /** An id another page can scroll to (`settingsFocus.ts`). */
  anchor?: string;
  /** Extra classes on the card, e.g. the arrival glow. */
  cardClassName?: string;
}

export const SettingsGroup: React.FC<SettingsGroupProps> = ({
  title,
  description,
  children,
  anchor,
  cardClassName = "",
}) => {
  // Superwhisper-like: a plain heading over a soft card.
  return (
    <section id={anchor} className="space-y-2 scroll-mt-14">
      {title && (
        <div className="px-1">
          <h2 className="text-[13px] font-semibold text-ink-2">{title}</h2>
          {description && (
            <p className="text-xs text-ink-3 mt-0.5">{description}</p>
          )}
        </div>
      )}
      <div className={`vb-card overflow-visible ${cardClassName}`}>
        <div className="divide-y divide-line">{children}</div>
      </div>
    </section>
  );
};
