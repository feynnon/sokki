import React, { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Lock, RefreshCw, Settings } from "lucide-react";
import { commands, type CoachProfilePage, type ProfileKind } from "@/bindings";
import { openMeetingAt } from "@/stores/meetingStore";
import { Button } from "@/components/ui/Button";
import {
  PROFILE_SANDBOX,
  currentTheme,
  profileDocument,
  profileMessage,
  themeCss,
} from "@/lib/profileHtml";
import { useFormatLocale } from "../meetings/useFormatLocale";
import { openSettingsAt } from "../sokki/settingsFocus";

/** One page, the model's HTML as it wrote it, in a sandboxed frame (see
 * `lib/profileHtml.ts`): it may run scripts and load from the web, but
 * can't reach the app. Citations open the meeting at that time; "read
 * more" links and the Claude/ChatGPT chips ask the app, which checks them
 * and opens the browser or a new chat; the frame grows with its page and
 * follows the app's theme. */
export const ProfileFragment: React.FC<{ html: string; title: string }> = ({
  html,
  title,
}) => {
  const { t } = useTranslation();
  const frame = useRef<HTMLIFrameElement>(null);
  const [height, setHeight] = useState(200);
  const unverifiedTitle = t("coach.profile.unverifiedTitle");
  // The theme as it is when the page is built; later changes are sent in.
  const srcDoc = useMemo(
    () =>
      profileDocument(html, {
        theme: currentTheme(),
        css: themeCss(),
        unverifiedTitle,
      }),
    [html, unverifiedTitle],
  );

  useEffect(() => {
    const onMessage = (e: MessageEvent) => {
      const win = frame.current?.contentWindow;
      if (!win || e.source !== win) return;
      const m = profileMessage(e.data);
      if (!m) return;
      if (m.type === "cite") openMeetingAt(m.meetingId, m.atMs);
      else if (m.type === "link")
        void commands.coachOpenLink(m.url).then((r) => {
          if (r.status !== "ok") console.warn("coach link:", r.error);
        });
      else if (m.type === "ask")
        void commands.coachAsk(m.chat, m.question).then((r) => {
          if (r.status !== "ok") console.warn("coach ask:", r.error);
        });
      else setHeight(m.height);
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, []);

  useEffect(() => {
    const send = () =>
      frame.current?.contentWindow?.postMessage(
        { type: "sokki-theme", theme: currentTheme(), css: themeCss() },
        "*",
      );
    const obs = new MutationObserver(send);
    obs.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["data-theme"],
    });
    return () => obs.disconnect();
  }, []);

  return (
    <iframe
      ref={frame}
      title={title}
      sandbox={PROFILE_SANDBOX}
      srcDoc={srcDoc}
      data-coach-profile-html
      className="block w-full border-0 bg-transparent"
      style={{ height }}
    />
  );
};

const day = (ms: number, locale: string, weekday = false) =>
  new Intl.DateTimeFormat(locale, {
    ...(weekday ? { weekday: "short" } : {}),
    day: "numeric",
    month: "short",
  }).format(new Date(ms));

const WEEK_MS = 7 * 86_400_000;

/** "Wer du bist" or "Diese Woche": the page, "Neu schreiben", the gear,
 * the privacy line. */
export const ProfileDetail: React.FC<{
  kind: ProfileKind;
  page: CoachProfilePage | null;
  onRewrite: () => void;
}> = ({ kind, page, onRewrite }) => {
  const { t } = useTranslation();
  const locale = useFormatLocale();
  const p = page?.profile ?? null;
  const running = page?.running ?? false;
  // The days of the first and the last meeting it read ("Diese Woche"
  // reads the seven days before it was written).
  const range = !p
    ? ""
    : p.from_ms != null && p.to_ms != null
      ? `${day(p.from_ms, locale)}–${day(p.to_ms, locale)}`
      : kind === "week"
        ? `${day(p.created_ms - WEEK_MS, locale)}–${day(p.created_ms, locale)}`
        : "";
  const who = kind === "who";
  return (
    <div
      className="max-w-[640px] flex flex-col gap-4"
      data-coach-profile={kind}
    >
      <div className="flex items-start justify-between gap-4">
        <div className="flex flex-col gap-1 min-w-0">
          <h2 className="font-display text-[26px] font-[650] leading-tight">
            {who ? t("coach.profile.whoTitle") : t("coach.profile.weekTitle")}
          </h2>
          {p && (
            <span className="text-[13px] text-ink-2" data-coach-profile-meta>
              {t(who ? "coach.profile.whoMeta" : "coach.profile.weekMeta", {
                count: p.meetings,
                range,
                model: p.model,
                date: day(p.created_ms, locale, true),
              })}
            </span>
          )}
        </div>
        <div className="flex shrink-0 items-center gap-2">
          <Button
            type="button"
            variant="secondary"
            aria-label={t("coach.profile.settings")}
            title={t("coach.profile.settings")}
            onClick={() => openSettingsAt({ group: "coach", from: "coach" })}
            className="inline-flex items-center justify-center !px-2"
            data-coach-profile-settings
          >
            <Settings width={14} height={14} />
          </Button>
          {(p || running) && (
            <Button
              type="button"
              variant="secondary"
              data-coach-profile-rewrite
              disabled={running || !page?.can_write}
              onClick={onRewrite}
              className="shrink-0 inline-flex items-center gap-1.5"
            >
              <RefreshCw
                width={13}
                height={13}
                className={running ? "animate-spin" : ""}
              />
              {running
                ? t("coach.profile.writing")
                : t("coach.profile.rewrite")}
            </Button>
          )}
        </div>
      </div>
      {page?.error && !running && (
        <p className="text-[13px] text-warning" data-coach-profile-error>
          {t("coach.profile.error", { error: page.error })}
        </p>
      )}
      {p ? (
        <>
          <ProfileFragment
            html={p.html}
            title={
              who ? t("coach.profile.whoTitle") : t("coach.profile.weekTitle")
            }
          />
          {p.cites_unverified > 0 && (
            <p className="text-[12px] text-ink-3">
              {t("coach.profile.unverified", { count: p.cites_unverified })}
            </p>
          )}
        </>
      ) : (
        <div
          className="flex flex-col items-start gap-3"
          data-coach-profile-empty
        >
          <p className="text-[15px] text-ink-2">
            {running
              ? t("coach.profile.writingLong")
              : who
                ? t("coach.profile.whoEmpty")
                : t("coach.profile.weekEmpty")}
          </p>
          {!running &&
            (page?.can_write ? (
              <Button
                type="button"
                data-coach-profile-write
                onClick={onRewrite}
              >
                {t("coach.profile.writeNow")}
              </Button>
            ) : (
              <p className="text-[13px] text-ink-3">
                {t("coach.profile.cannot")}
              </p>
            ))}
        </div>
      )}
      <p
        className="flex items-start gap-1.5 pt-2 text-[12px] text-ink-3"
        data-coach-profile-privacy
      >
        <Lock width={12} height={12} className="shrink-0 mt-0.5" />
        {page?.sends_to
          ? t("coach.profile.privacyCloud", { provider: page.sends_to })
          : t("coach.profile.privacy")}
      </p>
    </div>
  );
};
