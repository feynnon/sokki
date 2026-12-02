import React, { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { Lock, RefreshCw } from "lucide-react";
import type { CoachProfilePage } from "@/bindings";
import { openMeetingAt } from "@/stores/meetingStore";
import { Button } from "@/components/ui/Button";
import { parseCite, sanitizeProfile } from "@/lib/profileHtml";
import { useFormatLocale } from "../meetings/useFormatLocale";

/** The theme as the profile's CSS sees it (DEFAULT_PROMPT names these):
 * the app's colours, so light and dark both work. */
const THEME: React.CSSProperties & Record<string, string> = {
  "--sk-text": "var(--color-text)",
  "--sk-muted": "var(--color-ink-2)",
  "--sk-faint": "var(--color-ink-3)",
  "--sk-line": "var(--color-line)",
  "--sk-card": "var(--vb-card)",
  "--sk-wash": "var(--color-wash)",
  "--sk-accent": "var(--color-logo-primary)",
  "--sk-accent-ink": "var(--color-accent-ink)",
  "--sk-good": "var(--color-moss)",
  "--sk-warn": "var(--color-warning)",
  "--sk-bad": "var(--color-error)",
  // The fragment can't reach out of its box: fixed or huge elements are
  // clipped to it (outer styles win over the fragment's `:host`).
  display: "block",
  position: "relative",
  contain: "layout paint",
  isolation: "isolate",
  overflow: "hidden",
};

/** Defaults under the fragment's own CSS (which comes after). */
const BASE = `
:host { color: var(--sk-text); font-size: 14px; line-height: 1.55; }
* { box-sizing: border-box; max-width: 100%; }
h1, h2, h3, h4 { font-weight: 650; line-height: 1.25; margin: 1.4em 0 .5em; }
h2 { font-size: 18px; } h3 { font-size: 13px; color: var(--sk-muted); }
p { margin: .5em 0; }
:is(div, section, article, li) > :first-child { margin-top: 0; }
svg { display: block; overflow: hidden; }
a[data-cite] { color: inherit; cursor: pointer; text-decoration: none;
  border-bottom: 1px solid color-mix(in srgb, var(--sk-accent) 45%, transparent); }
a[data-cite]:hover, a[data-cite]:focus-visible { outline: none;
  background: color-mix(in srgb, var(--sk-accent) 12%, transparent); }
a[data-cite]::after { content: " · " attr(data-label); font-size: 11px;
  color: var(--sk-accent-ink); white-space: nowrap; }
[data-unverified] { color: var(--sk-faint); text-decoration: line-through; }
`;

/** One profile fragment, cleaned, in its own shadow root; citations open
 * the meeting at that time. */
export const ProfileFragment: React.FC<{ html: string }> = ({ html }) => {
  const { t } = useTranslation();
  const host = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const root = el.shadowRoot ?? el.attachShadow({ mode: "open" });
    root.innerHTML = `<style>${BASE}</style><div part="body">${sanitizeProfile(html)}</div>`;
    for (const u of root.querySelectorAll("[data-unverified]"))
      u.setAttribute("title", t("coach.profile.unverifiedTitle"));
    const open = (e: Event) => {
      const a = (e.target as Element | null)?.closest?.("a[data-cite]");
      if (!a) return;
      if (e instanceof KeyboardEvent && e.key !== "Enter" && e.key !== " ")
        return;
      e.preventDefault();
      const c = parseCite(a.getAttribute("data-cite") ?? "");
      if (c) openMeetingAt(c.meetingId, c.atMs);
    };
    root.addEventListener("click", open);
    root.addEventListener("keydown", open);
    return () => {
      root.removeEventListener("click", open);
      root.removeEventListener("keydown", open);
    };
  }, [html, t]);
  return <div ref={host} style={THEME} data-coach-profile-html />;
};

const day = (ms: number, locale: string, weekday = false) =>
  new Intl.DateTimeFormat(locale, {
    ...(weekday ? { weekday: "short" } : {}),
    day: "numeric",
    month: "short",
  }).format(new Date(ms));

/** "Profil · Du": the person's profile, "Neu schreiben", the privacy line. */
export const ProfileDetail: React.FC<{
  page: CoachProfilePage | null;
  onRewrite: () => void;
}> = ({ page, onRewrite }) => {
  const { t } = useTranslation();
  const locale = useFormatLocale();
  const p = page?.profile ?? null;
  const running = page?.running ?? false;
  const range =
    p?.from_ms != null && p.to_ms != null
      ? `${day(p.from_ms, locale)}–${day(p.to_ms, locale)}`
      : "";
  return (
    <div className="max-w-[640px] flex flex-col gap-4" data-coach-profile>
      <div className="flex items-start justify-between gap-4">
        <div className="flex flex-col gap-1 min-w-0">
          <h2 className="font-display text-[26px] font-[650] leading-tight">
            {t("coach.profile.heading")}
          </h2>
          {p && (
            <span className="text-[13px] text-ink-2" data-coach-profile-meta>
              {t("coach.profile.meta", {
                count: p.meetings,
                range,
                model: p.model,
                date: day(p.created_ms, locale, true),
              })}
            </span>
          )}
        </div>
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
            {running ? t("coach.profile.writing") : t("coach.profile.rewrite")}
          </Button>
        )}
      </div>
      {page?.error && !running && (
        <p className="text-[13px] text-warning" data-coach-profile-error>
          {t("coach.profile.error", { error: page.error })}
        </p>
      )}
      {p ? (
        <>
          <ProfileFragment html={p.html} />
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
              : t("coach.profile.empty")}
          </p>
          {!running &&
            (page?.can_write ? (
              <Button
                type="button"
                data-coach-profile-write
                onClick={onRewrite}
              >
                {t("coach.profile.write")}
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
