import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Lock } from "lucide-react";
import {
  commands,
  events,
  type CoachProfilePage,
  type CoachState,
  type MeetingSettings,
  type ProfileKind,
} from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { useFormatLocale } from "../meetings/useFormatLocale";
import {
  lastProfilePage,
  peekCoachTarget,
  rememberProfilePage,
  takeCoachTarget,
} from "./open";
import { ProfileDetail } from "./ProfileView";

/** The Coach: "Wer du bist" (every four weeks) and "Diese Woche" (every
 * Monday), the pages the language model writes as free HTML
 * (`ProfileView.tsx`; the prototype of 3 Dec Robin picked on 6 Dec). Robin,
 * 8 Dec 2026: "keep only who you are, this week, remove the rest", so the
 * patterns ("Belege"), "Noch zu wenig gesehen" and "you and one person"
 * are gone (docs/research/coach-2026-11.md, "Only the two pages"). Nothing
 * here waits for a model: the page reads what the coach already wrote. */

const PAGES: ProfileKind[] = ["who", "week"];
const DAY_MS = 86_400_000;

const ListItem: React.FC<{
  on: boolean;
  title: string;
  sub: string;
  data: Record<string, string>;
  onClick: () => void;
}> = ({ on, title, sub, data: attrs, onClick }) => (
  <button
    type="button"
    onClick={onClick}
    {...attrs}
    aria-current={on ? "true" : undefined}
    className={`flex flex-col w-full px-2.5 py-2 rounded-lg text-start cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary ${on ? "bg-line" : "hover:bg-wash"}`}
  >
    <span className="text-[13px] font-semibold truncate">{title}</span>
    <span className="text-[12px] text-ink-3 truncate">{sub}</span>
  </button>
);

export const CoachPage: React.FC = () => {
  const { t } = useTranslation();
  const [data, setData] = useState<CoachState | null>(null);
  const [pages, setPages] = useState<
    Record<ProfileKind, CoachProfilePage | null>
  >({ who: null, week: null });
  const locale = useFormatLocale();
  const shortDay = (ms: number, weekday = false) =>
    new Intl.DateTimeFormat(locale, {
      ...(weekday ? { weekday: "short" } : {}),
      day: "numeric",
      month: "short",
    }).format(new Date(ms));
  const [sel, setSel] = useState<ProfileKind | null>(
    () => peekCoachTarget()?.page ?? null,
  );

  const load = useCallback(() => {
    void commands.coachState().then(setData);
    for (const kind of PAGES) {
      void commands.coachProfile(kind).then((r) => {
        if (r.status === "ok") setPages((ps) => ({ ...ps, [kind]: r.data }));
      });
    }
  }, []);
  const rewrite = (kind: ProfileKind) => {
    // The button turns to "Wird geschrieben …" at once.
    setPages((ps) => {
      const p = ps[kind];
      return { ...ps, [kind]: p ? { ...p, running: true, error: null } : p };
    });
    void commands.coachProfileRewrite(kind).then((r) => {
      if (r.status === "ok") setPages((ps) => ({ ...ps, [kind]: r.data }));
    });
  };

  useEffect(() => {
    load();
    takeCoachTarget();
    const unlisten = events.coachChanged.listen(load);
    const open = () => {
      const p = takeCoachTarget();
      if (p) setSel(p.page ?? lastProfilePage());
    };
    window.addEventListener("sokki-coach-open", open);
    return () => {
      void unlisten.then((fn) => fn());
      window.removeEventListener("sokki-coach-open", open);
    };
  }, [load]);

  // While a page is written, the page follows along.
  const writing = !!pages.who?.running || !!pages.week?.running;
  useEffect(() => {
    if (!writing) return;
    const id = window.setInterval(load, 2000);
    return () => window.clearInterval(id);
  }, [writing, load]);

  const openPage: ProfileKind = sel ?? lastProfilePage();
  useEffect(() => {
    rememberProfilePage(openPage);
  }, [openPage]);
  const nexts = PAGES.map((k) => pages[k]?.next_ms).filter(
    (v): v is number => v != null,
  );
  const nextMs = nexts.length ? Math.min(...nexts) : null;
  const pageSub = (kind: ProfileKind) => {
    const p = pages[kind];
    if (p?.running) return t("coach.profile.writing");
    if (!p?.profile) return t("coach.profile.none");
    const { created_ms: made, from_ms: from, to_ms: to } = p.profile;
    return kind === "who"
      ? t("coach.profile.whoSub", { count: p.profile.meetings })
      : t("coach.profile.weekSub", {
          range:
            from != null && to != null
              ? `${shortDay(from)}–${shortDay(to)}`
              : `${shortDay(made - 7 * DAY_MS)}–${shortDay(made)}`,
        });
  };

  const { settings, refreshSettings } = useSettings();
  const turnOn = async () => {
    const meetings = settings?.meetings as MeetingSettings | undefined;
    if (!meetings) return;
    setData((d) => (d ? { ...d, enabled: true } : d));
    await commands.setMeetingSettings({ ...meetings, coach_enabled: true });
    await refreshSettings();
    load();
  };

  return (
    <div className="flex-1 min-h-0 flex" data-coach-page>
      <div
        className="w-72 shrink-0 flex flex-col border-e border-line"
        style={{ background: "var(--vb-list)" }}
      >
        <div className="h-[52px] shrink-0 flex items-center ps-4 pe-4">
          <h1 className="font-display text-[17px] font-[650]">
            {t("coach.title")}
          </h1>
        </div>
        <div className="flex-1 min-h-0 overflow-y-auto px-2 pb-3">
          {data && !data.enabled && (
            <div className="px-2 py-3 flex flex-col items-start gap-2 text-[13px] text-ink-2">
              <p>{t("coach.off")}</p>
              <button
                type="button"
                onClick={() => void turnOn()}
                className="text-accent-ink cursor-pointer hover:underline"
              >
                {t("coach.turnOn")}
              </button>
            </div>
          )}
          {(data?.enabled || pages.who?.profile || pages.week?.profile) && (
            <section aria-label={t("coach.profile.title")} data-coach-profiles>
              <h2 className="px-2 pt-3 pb-1 text-[12px] font-medium text-ink-3">
                {t("coach.profile.title")}
              </h2>
              {PAGES.map((kind) => (
                <ListItem
                  key={kind}
                  on={openPage === kind}
                  title={
                    kind === "who"
                      ? t("coach.profile.whoTitle")
                      : t("coach.profile.weekTitle")
                  }
                  sub={pageSub(kind)}
                  data={{ "data-coach-profile-item": kind }}
                  onClick={() => setSel(kind)}
                />
              ))}
            </section>
          )}
          <div className="px-2 pt-5 flex flex-col gap-1.5 text-[12px] text-ink-3">
            {nextMs != null && data?.enabled && (
              <span data-coach-profile-next>
                {t("coach.profile.next", {
                  date: shortDay(Math.max(nextMs, Date.now()), true),
                })}
              </span>
            )}
          </div>
          <p
            className="flex items-start gap-1.5 px-2 pt-4 text-[12px] text-ink-3"
            data-coach-privacy
          >
            <Lock width={12} height={12} className="shrink-0 mt-0.5" />
            {data?.sends_to
              ? t("coach.privacyCloud", { provider: data.sends_to })
              : t("coach.privacy")}
          </p>
        </div>
      </div>
      <div className="flex-1 min-w-0 overflow-y-auto px-12 pt-[52px] pb-6">
        <ProfileDetail
          key={openPage}
          kind={openPage}
          page={pages[openPage]}
          onRewrite={() => rewrite(openPage)}
        />
      </div>
    </div>
  );
};
