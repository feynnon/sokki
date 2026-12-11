import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { CircleCheck, Loader2 } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { commands, type GoogleCalendarStatus } from "@/bindings";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { Button } from "../../ui/Button";
import { useFormatLocale } from "./useFormatLocale";
import { useOsType } from "@/hooks/useOsType";

/** Windows' calendar app: a product name, not text. */
const OUTLOOK = "Outlook";

/**
 * Settings › Meetings › Calendar (canvas "Kalender A", Robin's pick
 * 2026-11-30): where events come from, for the reminder, the guests and the
 * agenda. Google Calendar read directly (`meeting/gcal_account.rs`) and the
 * computer's calendar (the Mac's EventKit, Windows' classic Outlook), each a
 * row with its state and one button. The Google row shows only where Google
 * is offered (its review, or a test user's computer). Linux has no computer
 * calendar: Google only, and no group at all without it.
 */
export const CalendarSources: React.FC = () => {
  const { t } = useTranslation();
  const google = useGoogleCalendar();
  const os = useOsType();
  const onMac = os === "macos";
  const onWindows = os === "windows";
  const local = onMac || onWindows;
  const [mac, setMac] = useState<string | null>(null);
  const checkMac = (ask: boolean) =>
    commands
      .meetingCalendarAccess(ask)
      .then((r) => setMac(r.status === "ok" ? r.data : null))
      .catch(() => setMac(null));
  useEffect(() => {
    if (local) void checkMac(false);
  }, [local]);

  if (!local && !google.status?.available) return null;
  const text = onWindows
    ? mac === "allowed"
      ? t("meetings.settings.calendarOutlookOn")
      : mac === "restricted"
        ? t("meetings.settings.calendarOutlookMissing")
        : t("meetings.settings.calendarOutlookOff")
    : mac === "allowed"
      ? t("meetings.settings.calendarMacOn")
      : mac === "denied"
        ? t("meetings.settings.remindersDenied")
        : t("meetings.settings.calendarMacOff");
  return (
    <SettingsGroup title={t("meetings.settings.calendarTitle")}>
      {google.status?.available && <GoogleRows google={google} />}
      {local && (
        <div className="flex items-center gap-8 px-4 py-3">
          <div className="min-w-0 flex-1">
            <h3 className="text-[14px] font-medium leading-5">
              {onWindows ? OUTLOOK : t("meetings.settings.calendarMac")}
            </h3>
            <p className="mt-0.5 text-[12.5px] leading-[18px] text-ink-3">
              {text}
            </p>
          </div>
          {mac === "allowed" ? (
            <span className="inline-flex shrink-0 items-center gap-1.5 text-[12.5px] font-semibold text-moss">
              <CircleCheck width={15} height={15} aria-hidden="true" />
              {t("meetings.settings.calendarConnected")}
            </span>
          ) : mac === "not_determined" ? (
            <Button
              size="sm"
              variant="secondary"
              onClick={() => void checkMac(true)}
            >
              {t("meetings.settings.remindersAllow")}
            </Button>
          ) : onMac ? (
            <Button
              size="sm"
              variant="secondary"
              onClick={() =>
                void openUrl(
                  "x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars",
                )
              }
            >
              {t("meetings.settings.remindersOpenSettings")}
            </Button>
          ) : null}
        </div>
      )}
    </SettingsGroup>
  );
};

/** Google Calendar's state and actions, shared by Settings and setup. */
export function useGoogleCalendar() {
  const [status, setStatus] = useState<GoogleCalendarStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const refresh = useCallback(
    () =>
      commands
        .googleCalendarStatus()
        .then(setStatus)
        .catch(() => setStatus(null)),
    [],
  );
  useEffect(() => {
    void refresh();
    // The first read comes a moment after connecting.
    const id = window.setInterval(() => void refresh(), 15_000);
    return () => window.clearInterval(id);
  }, [refresh]);
  const connect = useCallback(async () => {
    setBusy(true);
    setError(null);
    const r = await commands.googleCalendarConnect();
    setBusy(false);
    if (r.status === "error") setError(r.error);
    await refresh();
    window.setTimeout(() => void refresh(), 3000);
  }, [refresh]);
  const disconnect = useCallback(
    async (email: string) => {
      await commands.googleCalendarDisconnect(email);
      await refresh();
    },
    [refresh],
  );
  return { status, busy, error, connect, disconnect };
}

const GoogleRows: React.FC<{
  google: ReturnType<typeof useGoogleCalendar>;
}> = ({ google }) => {
  const { t } = useTranslation();
  const locale = useFormatLocale();
  const accounts = google.status?.accounts ?? [];
  const ago = (unix: number) => {
    const min = Math.max(0, Math.round((Date.now() / 1000 - unix) / 60));
    if (min < 1) return t("meetings.settings.calendarReadNow");
    if (min < 60) return t("meetings.settings.calendarReadMin", { count: min });
    return new Date(unix * 1000).toLocaleTimeString(locale, {
      hour: "2-digit",
      minute: "2-digit",
    });
  };
  const connectButton = google.busy ? (
    <span className="inline-flex shrink-0 items-center gap-1.5 text-[12.5px] text-ink-3">
      <Loader2 width={14} height={14} className="animate-spin" />
      {t("meetings.settings.calendarWaiting")}
    </span>
  ) : (
    <Button
      size="sm"
      variant={accounts.length ? "secondary" : "primary"}
      onClick={() => void google.connect()}
    >
      {accounts.length
        ? t("meetings.settings.calendarAddAccount")
        : t("meetings.settings.calendarConnect")}
    </Button>
  );
  const failed =
    google.error &&
    (google.error.startsWith("cancelled")
      ? t("meetings.settings.calendarCancelled")
      : google.error === "no_calendar_scope"
        ? t("meetings.settings.calendarNoScope")
        : t("meetings.settings.calendarFailed", { error: google.error }));
  return (
    <>
      {accounts.map((a) => (
        <div
          key={a.email}
          className="flex items-center gap-3 px-4 py-3"
          data-testid="google-calendar-account"
        >
          <span
            aria-hidden="true"
            className="grid h-[26px] w-[26px] shrink-0 place-items-center rounded-full bg-background-ui text-[12px] font-bold text-white uppercase"
          >
            {a.email.slice(0, 1)}
          </span>
          <div className="min-w-0 flex-1">
            <h3 className="text-[14px] font-medium leading-5">
              {t("meetings.settings.calendarGoogle")}
            </h3>
            <p
              className={`mt-0.5 truncate text-[12.5px] leading-[18px] ${
                a.error ? "text-warning" : "text-ink-3"
              }`}
            >
              {a.sign_in_again
                ? t("meetings.settings.calendarExpired", { email: a.email })
                : a.error
                  ? t("meetings.settings.calendarError", { email: a.email })
                  : a.read_at
                    ? t("meetings.settings.calendarRead", {
                        email: a.email,
                        when: ago(a.read_at),
                        count: a.events,
                      })
                    : a.email}
            </p>
          </div>
          {a.sign_in_again ? (
            <Button
              size="sm"
              variant="primary"
              onClick={() => void google.connect()}
            >
              {t("meetings.settings.calendarReconnect")}
            </Button>
          ) : (
            <Button
              size="sm"
              variant="secondary"
              onClick={() => void google.disconnect(a.email)}
            >
              {t("meetings.settings.calendarDisconnect")}
            </Button>
          )}
        </div>
      ))}
      <div className="flex items-center gap-8 px-4 py-3">
        <div className="min-w-0 flex-1">
          {accounts.length === 0 && (
            <h3 className="text-[14px] font-medium leading-5">
              {t("meetings.settings.calendarGoogle")}
            </h3>
          )}
          <p className="mt-0.5 text-[12.5px] leading-[18px] text-ink-3">
            {accounts.length === 0
              ? t("meetings.settings.calendarGoogleDescription")
              : t("meetings.settings.calendarAnotherDescription")}
          </p>
          {failed && (
            <p className="mt-1 text-[12.5px] leading-[18px] text-warning">
              {failed}
            </p>
          )}
        </div>
        {connectButton}
      </div>
    </>
  );
};
