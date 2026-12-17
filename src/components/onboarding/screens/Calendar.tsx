import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Monitor, Video } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { commands } from "@/bindings";
import { Button } from "../../ui/Button";
import { Spinner } from "../../ui/Spinner";
import { DoneMark } from "../../shared/DoneMark";
import { SokkiAppIcon } from "../../icons/SokkiLogo";
import { useGoogleCalendar } from "../../settings/meetings/CalendarSources";
import { DesktopBar } from "../DesktopBar";
import { OnboardingShell, ScreenHeader, ScreenMain } from "../OnboardingShell";
import { useOnboardingStore } from "../onboardingStore";
import { useOsType } from "@/hooks/useOsType";

interface CalendarProps {
  progress?: { index: number; count: number };
  onBack?: () => void;
  onContinue: () => void;
}

/** The call service on the drawn reminder: a product name, not text. */
const SERVICE = "Meet";
/** 10:00 and 10:30 today, for the drawn reminder. */
const at = (h: number, m: number) => new Date(2026, 0, 1, h, m);

/**
 * Setup's calendar step (canvas "Einrichtung 4", Robin's pick 2026-11-30):
 * first the reminder a person gets three minutes before each meeting, drawn on a
 * small screen, then the one button that makes it work: Google Calendar
 * read directly (`meeting/gcal_account.rs`), or the computer's calendar (the
 * Mac's; on Windows classic Outlook, when it is there). Only with Meetings,
 * on macOS and Windows. "Later" skips; both are in Settings › Meetings too.
 * Several Google accounts (work and private, Robin 17 Dec 2026: "also for
 * several gmail accounts"): each connected one is listed, and "Weiteres
 * Google-Konto" adds the next.
 */
export const Calendar: React.FC<CalendarProps> = ({
  progress,
  onBack,
  onContinue,
}) => {
  const { t, i18n } = useTranslation();
  const { preview } = useOnboardingStore();
  const google = useGoogleCalendar();
  const os = useOsType();
  const windows = os === "windows";
  const [mac, setMac] = useState<string | null>(null);
  const checkMac = (ask: boolean) =>
    commands
      .meetingCalendarAccess(ask)
      .then((r) => setMac(r.status === "ok" ? r.data : null))
      .catch(() => setMac(null));
  useEffect(() => {
    void checkMac(false);
  }, []);

  const offered = !!google.status?.available;
  const accounts =
    google.status?.accounts.filter((a) => !a.sign_in_again) ?? [];
  const account = accounts[0];
  const macOn = mac === "allowed";
  // Windows without classic Outlook: Google only.
  const localOffered = !(
    windows &&
    mac !== "allowed" &&
    mac !== "not_determined"
  );
  const connected = !!account || macOn;
  const clock = (d: Date) =>
    d.toLocaleTimeString(i18n.language, { hour: "2-digit", minute: "2-digit" });

  const connectGoogle = () => {
    if (!preview) void google.connect();
  };
  const connectMac = () => {
    if (preview) return;
    if (windows) {
      if (mac === "not_determined") void checkMac(true);
      return;
    }
    // Asked before: only System Settings can turn it on now.
    if (mac && mac !== "not_determined")
      void openUrl(
        "x-apple.systempreferences:com.apple.preference.security?Privacy_Calendars",
      );
    else void checkMac(true);
  };
  const failed =
    google.error &&
    (google.error.startsWith("cancelled")
      ? t("meetings.settings.calendarCancelled")
      : google.error === "no_calendar_scope"
        ? t("meetings.settings.calendarNoScope")
        : t("meetings.settings.calendarFailed", { error: google.error }));

  const done = (text: string) => (
    <span className="inline-flex items-center gap-[8px] text-small font-semibold text-moss">
      <DoneMark />
      {text}
    </span>
  );

  return (
    <OnboardingShell
      progress={progress}
      onBack={onBack}
      primary={
        <Button
          variant={connected ? "primary" : "secondary"}
          size="lg"
          onClick={onContinue}
        >
          {connected
            ? t("onboarding.shell.continue")
            : t("onboarding.calendar.later")}
        </Button>
      }
    >
      <ScreenMain
        header={
          <ScreenHeader
            title={t("onboarding.calendar.title")}
            sub={t("onboarding.calendar.sub")}
          />
        }
      >
        {/* The reminder as it shows, top right below the menu bar. */}
        <div
          aria-hidden="true"
          className="relative h-[118px] w-[460px] overflow-hidden rounded-[9px] [background:var(--demo-wallpaper)] shadow-[0_0_0_0.5px_var(--color-line)]"
        >
          <DesktopBar
            os={windows ? "windows" : "macos"}
            size="demo"
            state="idle"
          />
          <div
            className={`absolute end-[10px] ${windows ? "top-[14px]" : "top-[32px]"} flex h-[50px] w-[292px] items-center gap-[9px] rounded-[12px] border border-white/15 bg-[rgba(58,59,64,0.96)] ps-[11px] pe-[9px] text-start text-[#f5f5f7] shadow-[0_10px_26px_rgba(0,0,0,0.32)]`}
          >
            <SokkiAppIcon size={24} />
            <span className="flex min-w-0 flex-1 flex-col leading-[1.25]">
              <b className="text-[13px] font-[650] tabular-nums">
                {`${clock(at(10, 0))} – ${clock(at(10, 30))}`}
              </b>
              <span className="truncate text-[12px] text-[#d5d6d9]">
                {t("onboarding.calendar.sampleTitle")}
              </span>
            </span>
            <span className="flex">
              <span className="inline-flex h-[26px] items-center gap-[6px] rounded-s-[7px] bg-[#3567cc] px-[11px] text-[12.5px] font-semibold text-white">
                <Video width={13} height={13} />
                {SERVICE}
              </span>
              <span className="grid h-[26px] w-[28px] place-items-center rounded-e-[7px] border-s border-white/30 bg-[#3567cc] text-white">
                <Monitor width={13} height={13} />
              </span>
            </span>
          </div>
        </div>

        <div className="mt-[22px] flex min-h-[44px] flex-col items-center gap-[10px]">
          {accounts.map((a) => (
            <React.Fragment key={a.email}>
              {done(
                a.next_start
                  ? t("onboarding.calendar.connectedNext", {
                      email: a.email,
                      time: clock(new Date(a.next_start * 1000)),
                    })
                  : t("onboarding.calendar.connected", { email: a.email }),
              )}
            </React.Fragment>
          ))}
          {account &&
            offered &&
            (google.busy ? (
              <span className="inline-flex h-[32px] items-center gap-[8px] text-small text-ink-3">
                <Spinner className="shrink-0" />
                {t("onboarding.calendar.waiting")}
              </span>
            ) : (
              <Button variant="secondary" size="md" onClick={connectGoogle}>
                {t("onboarding.calendar.addGoogle")}
              </Button>
            ))}
          {macOn &&
            !account &&
            done(
              windows
                ? t("onboarding.calendar.outlookConnected")
                : t("onboarding.calendar.macConnected"),
            )}
          {!account &&
            offered &&
            (google.busy ? (
              <span className="inline-flex h-[40px] items-center gap-[8px] text-small text-ink-3">
                <Spinner className="shrink-0" />
                {t("onboarding.calendar.waiting")}
              </span>
            ) : (
              !(macOn && failed) && (
                <div className="flex items-center gap-[12px]">
                  <Button
                    variant={failed ? "secondary" : "primary"}
                    size="lg"
                    onClick={connectGoogle}
                  >
                    {t("onboarding.calendar.connectGoogle")}
                  </Button>
                  {!macOn && localOffered && (
                    <Button
                      variant={failed ? "primary" : "secondary"}
                      size="lg"
                      onClick={connectMac}
                    >
                      {failed
                        ? windows
                          ? t("onboarding.calendar.outlookInstead")
                          : t("onboarding.calendar.macInstead")
                        : windows
                          ? t("onboarding.calendar.outlook")
                          : t("onboarding.calendar.mac")}
                    </Button>
                  )}
                </div>
              )
            ))}
          {!offered && !macOn && localOffered && (
            <Button variant="primary" size="lg" onClick={connectMac}>
              {windows
                ? t("onboarding.calendar.connectOutlook")
                : t("onboarding.calendar.connectMac")}
            </Button>
          )}
          {failed && (
            <p className="m-0 max-w-[460px] text-small leading-[1.45] text-warning text-pretty">
              {failed}
            </p>
          )}
        </div>
        <p className="mt-[14px] mb-0 max-w-[460px] text-label leading-[1.45] text-ink-3 text-pretty">
          {t("onboarding.calendar.note")}
        </p>
      </ScreenMain>
    </OnboardingShell>
  );
};
