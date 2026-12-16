import React from "react";
import { useTranslation } from "react-i18next";
import { commands, type MeetingSettings } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { patchMeetings } from "./patchMeetings";
import { notify } from "@/stores/noticeStore";
import { ToggleSwitch } from "@/components/ui/ToggleSwitch";

/** Einstellungen › Meetings: the Aufgaben page in the sidebar
 * (`meetings.tasks_page`). The page has the same switch on top; this one
 * brings it back. */
export const TasksPageToggle: React.FC = () => {
  const { t } = useTranslation();
  const { settings, refreshSettings } = useSettings();
  const m = settings?.meetings as MeetingSettings | undefined;
  if (!m) return null;
  return (
    <ToggleSwitch
      grouped
      descriptionMode="inline"
      label={t("tasks.settingLabel")}
      description={t("tasks.settingDescription")}
      checked={m.tasks_page ?? true}
      onChange={async (on) => {
        try {
          await patchMeetings({ tasks_page: on });
          if (!on) void commands.tasksCount("turned_off");
        } catch (e) {
          console.warn("Tasks: settings not saved", e);
          notify({ title: t("tasks.saveFailed"), level: "error" });
        }
        await refreshSettings();
      }}
    />
  );
};
