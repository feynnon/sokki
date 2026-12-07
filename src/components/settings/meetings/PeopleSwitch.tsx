import React from "react";
import { useTranslation } from "react-i18next";
import { Segmented } from "../sokki/parts";

/** "Meetings | Personen" over the list: the voices of all meetings live in
 * Meetings since the Sprecher entry left the sidebar (Leiste A, Robin
 * 2026-12-07). The page's title stays an h1 for screen readers. */
export const PeopleSwitch: React.FC<{
  current: "meetings" | "speakers";
  title: string;
}> = ({ current, title }) => {
  const { t } = useTranslation();
  return (
    <>
      <h1 className="sr-only">{title}</h1>
      <Segmented
        value={current}
        label={t("sidebar.meetings")}
        options={[
          { value: "meetings", label: t("sidebar.meetings") },
          { value: "speakers", label: t("speakers.people") },
        ]}
        onChange={(v) => {
          if (v === current) return;
          window.dispatchEvent(
            new CustomEvent("sokki-open-section", { detail: v }),
          );
        }}
      />
    </>
  );
};
