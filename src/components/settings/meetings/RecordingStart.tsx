import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  commands,
  type AutoStart,
  type MeetingSettings as MeetingSettingsType,
} from "@/bindings";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { ToggleSwitch } from "../../ui/ToggleSwitch";
import { useFormatLocale } from "./useFormatLocale";
import { REMINDER_LEADS } from "../workflows/WorkflowsPage";
import { useOsType } from "@/hooks/useOsType";

/**
 * Settings › Meetings, first group: the two ways a recording starts
 * without a click (canvas version C, Robin's pick 2026-11-26): asking
 * when a call starts, and conversations that start by themselves
 * (`meeting/auto.rs`), with the last three of those ("but at most 3").
 */
export const RecordingStart: React.FC<{
  meetingSettings: MeetingSettingsType;
  save: (patch: Partial<MeetingSettingsType>) => Promise<void>;
}> = ({ meetingSettings, save }) => {
  const { t } = useTranslation();
  const [recent, setRecent] = useState<AutoStart[]>([]);
  useEffect(() => {
    commands
      .autoMeetingRecent()
      .then((r) => setRecent(r ?? []))
      .catch(() => setRecent([]));
  }, []);

  return (
    <SettingsGroup title={t("meetings.settings.startTitle")}>
      <ToggleSwitch
        checked={meetingSettings.detection_enabled}
        onChange={(v) => void save({ detection_enabled: v })}
        label={t("meetings.settings.detection")}
        description={t("meetings.settings.detectionDescription")}
        grouped
      />
      <ToggleSwitch
        checked={meetingSettings.auto_start_enabled}
        onChange={(v) =>
          void save({ auto_start_enabled: v, auto_start_set: true })
        }
        label={t("meetings.settings.autoStart")}
        description={t("meetings.settings.autoStartDescription")}
        grouped
      />
      {recent.length > 0 && <Recent recent={recent} />}
      <Reminders meetingSettings={meetingSettings} save={save} />
    </SettingsGroup>
  );
};

/** Where the reminder's gear lands (meeting/reminder.rs). */
export const REMINDERS_ANCHOR = "meeting-reminders-setting";

/**
 * "Remind me before meetings" (canvas 1N): on by default, but it works only
 * with a calendar: the Mac's, Windows' classic Outlook, or Google. Turning
 * it on asks macOS once (on Windows it connects Outlook); without access a
 * line says so, with the one button that fixes it. Windows without classic
 * Outlook has no button: only Google is left, in the calendar group below.
 */
const Reminders: React.FC<{
  meetingSettings: MeetingSettingsType;
  save: (patch: Partial<MeetingSettingsType>) => Promise<void>;
}> = ({ meetingSettings, save }) => {
  const { t } = useTranslation();
  const windows = useOsType() === "windows";
  const [access, setAccess] = useState<string | null>(null);
  const [flash, setFlash] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const check = (ask: boolean) =>
    commands
      .meetingCalendarAccess(ask)
      .then((r) => setAccess(r.status === "ok" ? r.data : null))
      .catch(() => setAccess(null));
  useEffect(() => {
    void check(false);
  }, []);
  // Arrived from the reminder's gear: scroll to the switch and mark it,
  // whether this page was open already ("sokki-focus-reminders") or opens
  // for it (the hash).
  useEffect(() => {
    const focus = () => {
      ref.current?.scrollIntoView({ block: "center" });
      setFlash(true);
      if (window.location.hash)
        history.replaceState(null, "", window.location.pathname);
    };
    if (window.location.hash.includes(REMINDERS_ANCHOR)) focus();
    window.addEventListener("sokki-focus-reminders", focus);
    return () => window.removeEventListener("sokki-focus-reminders", focus);
  }, []);
  useEffect(() => {
    if (!flash) return;
    const id = window.setTimeout(() => setFlash(false), 1800);
    return () => window.clearTimeout(id);
  }, [flash]);
  const on = meetingSettings.reminders_enabled;
  const google = (meetingSettings.google_calendars ?? []).length > 0;
  const missing = on && !google && access !== null && access !== "allowed";
  return (
    <div
      ref={ref}
      id={REMINDERS_ANCHOR}
      className={`rounded-lg transition-shadow duration-500 ${
        flash ? "ring-2 ring-logo-primary ring-inset" : ""
      }`}
    >
      <ToggleSwitch
        checked={on}
        onChange={(v) => {
          void save({ reminders_enabled: v });
          if (v) void check(true);
        }}
        label={t("meetings.settings.reminders")}
        description={t("meetings.settings.remindersDescription")}
        grouped
      />
      {on && (
        <div className="flex items-center gap-3 px-4 pb-3 text-[13px]">
          <label htmlFor="reminder-lead" className="min-w-0 flex-1 text-ink-2">
            {t("meetings.settings.reminderLead")}
          </label>
          <select
            id="reminder-lead"
            className="h-7 rounded-md bg-wash px-2 text-[13px] cursor-pointer"
            value={
              REMINDER_LEADS.includes(meetingSettings.reminder_lead_s)
                ? meetingSettings.reminder_lead_s
                : 180
            }
            onChange={(e) =>
              void save({ reminder_lead_s: Number(e.target.value) })
            }
          >
            {REMINDER_LEADS.map((s) => (
              <option key={s} value={s}>
                {t("meetings.settings.reminderLeadOption", { n: s / 60 })}
              </option>
            ))}
          </select>
        </div>
      )}
      {missing && (
        <div className="flex items-center gap-3 px-4 pb-3 text-[12.5px] leading-[18px] text-ink-3">
          <span className="min-w-0 flex-1">
            {windows
              ? access === "not_determined"
                ? t("meetings.settings.remindersNoOutlook")
                : t("meetings.settings.calendarOutlookMissing")
              : access === "denied"
                ? t("meetings.settings.remindersDenied")
                : t("meetings.settings.remindersNoAccess")}
          </span>
          {(!windows || access === "not_determined") && (
            <button
              type="button"
              className="shrink-0 rounded-md px-2 py-1 font-medium text-accent-ink hover:bg-logo-primary/10"
              onClick={() =>
                access === "not_determined"
                  ? void check(true)
                  : void openUrl(
                      "x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars",
                    )
              }
            >
              {access === "not_determined"
                ? t("meetings.settings.remindersAllow")
                : t("meetings.settings.remindersOpenSettings")}
            </button>
          )}
        </div>
      )}
    </div>
  );
};

const Recent: React.FC<{ recent: AutoStart[] }> = ({ recent }) => {
  const { t } = useTranslation();
  const locale = useFormatLocale();
  const when = (iso: string) => {
    const d = new Date(iso);
    const today = new Date();
    const yesterday = new Date();
    yesterday.setDate(today.getDate() - 1);
    const time = d.toLocaleTimeString(locale, {
      hour: "2-digit",
      minute: "2-digit",
    });
    if (d.toDateString() === today.toDateString())
      return t("meetings.settings.autoToday", { time });
    if (d.toDateString() === yesterday.toDateString())
      return t("meetings.settings.autoYesterday", { time });
    return d.toLocaleString(locale, {
      weekday: "short",
      day: "numeric",
      month: "numeric",
      hour: "2-digit",
      minute: "2-digit",
    });
  };
  const what = (e: AutoStart) => {
    const minutes = Math.max(1, Math.round((e.talk_s ?? 0) / 60));
    switch (e.outcome) {
      case "recording":
        return t("meetings.settings.autoRecording");
      case "deleted":
        return t("meetings.settings.autoDeleted");
      case "stopped":
        return t("meetings.settings.autoStopped");
      default:
        return t("meetings.settings.autoMinutes", { count: minutes });
    }
  };
  return (
    <div className="px-4 pt-1 pb-3">
      <h4 className="text-[12px] leading-5 text-ink-3">
        {t("meetings.settings.autoRecent")}
      </h4>
      <ul aria-label={t("meetings.settings.autoRecent")}>
        {recent.slice(0, 3).map((e) => (
          <li
            key={e.meeting_id}
            className="flex items-center gap-3 border-t border-line py-1.5 text-[12.5px] leading-[18px]"
          >
            <span className="w-32 shrink-0 text-ink-3 tabular-nums">
              {when(e.started_at)}
            </span>
            <span className="min-w-0 flex-1 truncate text-ink-2">
              {e.title ?? t("meetings.settings.autoUntitled")}
            </span>
            <span className="shrink-0 text-ink-3">{what(e)}</span>
          </li>
        ))}
      </ul>
    </div>
  );
};
