import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Lock } from "lucide-react";
import {
  commands,
  events,
  type CoachMoment,
  type CoachPage as CoachPageData,
  type CoachProfilePage,
  type CoachPattern,
  type CoachPersonView,
  type MeetingSettings,
  type ProfileKind,
} from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { openMeetingAt } from "@/stores/meetingStore";
import { formatStamp } from "../meetings/MeetingDetails";
import { useFormatLocale } from "../meetings/useFormatLocale";
import {
  lastProfilePage,
  peekCoachTarget,
  rememberProfilePage,
  takeCoachTarget,
  type CoachTarget,
} from "./open";
import { ProfileDetail } from "./ProfileView";

/** The Coach (designs A and B, Robin 2026-11-30; the profile, design
 * "Profil A", 2026-12-02; two pages, the prototype of 3 Dec Robin picked
 * on 6 Dec): first "Profil" with "Wer du bist" (every four weeks) and
 * "Diese Woche" (every Monday), the pages the language model writes as
 * free HTML (`ProfileView.tsx`), then the
 * patterns from the person's meetings over 30 days as "Belege", each with
 * quoted moments, and "you and one person". Text only; every quote was
 * checked against the transcript (`sokki_engine::coach`, `::profile`).
 * Nothing here waits for a model: the page reads what the coach already
 * wrote. */

const DAYS = 30;
const PAGES: ProfileKind[] = ["who", "week"];
const DAY_MS = 86_400_000;

type Selection = CoachTarget;

/** Feedback given on this page, shown at once (the index follows). */
const momentKey = (m: { meeting_id?: string; at_ms: number; code: string }) =>
  `${m.meeting_id ?? ""}|${m.at_ms}|${m.code}`;

const ListItem: React.FC<{
  on: boolean;
  title: string;
  sub: string;
  data: Record<string, string>;
  onClick: () => void;
  muted?: boolean;
}> = ({ on, title, sub, data: attrs, onClick, muted }) => (
  <button
    type="button"
    onClick={onClick}
    {...attrs}
    aria-current={on ? "true" : undefined}
    className={`flex flex-col w-full px-2.5 py-2 rounded-lg text-start cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary ${on ? "bg-line" : "hover:bg-wash"}`}
  >
    <span
      className={`text-[13px] font-semibold truncate ${muted ? "text-ink-2" : ""}`}
    >
      {title}
    </span>
    <span className="text-[12px] text-ink-3 truncate">{sub}</span>
  </button>
);

export const CoachPage: React.FC = () => {
  const { t } = useTranslation();
  const [data, setData] = useState<CoachPageData | null>(null);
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
  const [sel, setSel] = useState<Selection | null>(peekCoachTarget);
  const [person, setPerson] = useState<CoachPersonView | null>(null);
  const [feedback, setFeedback] = useState<Record<string, string>>({});

  const load = useCallback(() => {
    void commands.coachOverview(DAYS).then((r) => {
      if (r.status === "ok") setData(r.data);
    });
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
      if (p) setSel(p);
    };
    window.addEventListener("sokki-coach-open", open);
    return () => {
      void unlisten.then((fn) => fn());
      window.removeEventListener("sokki-coach-open", open);
    };
  }, [load]);

  // While older meetings are read or a page is written, the page follows
  // along.
  const writing = !!pages.who?.running || !!pages.week?.running;
  useEffect(() => {
    if (!data?.backfill.running && !writing) return;
    const id = window.setInterval(load, 2000);
    return () => window.clearInterval(id);
  }, [data?.backfill.running, writing, load]);

  const personId = sel?.kind === "person" ? sel.id : null;
  useEffect(() => {
    if (!personId) return setPerson(null);
    let live = true;
    void commands.coachPerson(personId, DAYS).then((r) => {
      if (live && r.status === "ok") setPerson(r.data);
    });
    return () => {
      live = false;
    };
  }, [personId, data]);

  const patterns = data?.overview.patterns ?? [];
  const shown = patterns.filter((p) => p.shown);
  const weak = shown.filter((p) => !p.positive);
  const strong = shown.filter((p) => p.positive);
  const few = patterns.filter((p) => !p.shown);
  const people = data?.overview.people ?? [];
  // A page of yours (or else the first pattern) is open until the person
  // picks something.
  const hasProfile = PAGES.some((k) => pages[k]?.profile || pages[k]?.running);
  const current: Selection | null =
    sel ??
    (hasProfile
      ? { kind: "profile", page: lastProfilePage() }
      : shown[0]
        ? { kind: "pattern", code: shown[0].code }
        : null);
  const openPage: ProfileKind | null =
    current?.kind === "profile" ? (current.page ?? lastProfilePage()) : null;
  useEffect(() => {
    if (openPage) rememberProfilePage(openPage);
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
  const pattern =
    current?.kind === "pattern"
      ? (patterns.find((p) => p.code === current.code) ?? null)
      : null;

  const give = (m: CoachMoment, value: string | null) => {
    setFeedback((f) => ({ ...f, [momentKey(m)]: value ?? "" }));
    void commands
      .coachFeedback(m.meeting_id, m.at_ms, m.code, value)
      .then((r) => {
        if (r.status !== "ok") console.error(r.error);
      });
  };
  const visible = (m: CoachMoment) =>
    (feedback[momentKey(m)] ?? m.feedback) !== "wrong";
  const fb = { feedback, give, visible };

  const countLine = (p: CoachPattern) =>
    `${p.positive ? `${t("coach.strength")} · ` : ""}${t("coach.moments", { count: p.count })} ${t("coach.inMeetings", { count: p.meetings })}`;

  const patternItem = (p: CoachPattern, muted = false) => (
    <ListItem
      key={p.code}
      on={current?.kind === "pattern" && current.code === p.code}
      title={t(`coach.codes.${p.code}.you`)}
      sub={countLine(p)}
      data={{ "data-coach-pattern": p.code }}
      muted={muted}
      onClick={() => setSel({ kind: "pattern", code: p.code })}
    />
  );

  const { settings, refreshSettings } = useSettings();
  const turnOn = async () => {
    const meetings = settings?.meetings as MeetingSettings | undefined;
    if (!meetings) return;
    setData((d) => (d ? { ...d, enabled: true } : d));
    await commands.setMeetingSettings({ ...meetings, coach_enabled: true });
    await refreshSettings();
    load();
  };

  const backfill = data?.backfill;
  const unread = data?.overview.unread ?? 0;

  return (
    <div className="flex-1 min-h-0 flex" data-coach-page>
      <div
        className="w-72 shrink-0 flex flex-col border-e border-line"
        style={{ background: "var(--vb-list)" }}
      >
        <div className="h-[52px] shrink-0 flex items-center justify-between ps-4 pe-4">
          <h1 className="font-display text-[17px] font-[650]">
            {t("coach.title")}
          </h1>
          <span className="text-[12px] text-ink-3">{t("coach.range")}</span>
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
                  onClick={() => setSel({ kind: "profile", page: kind })}
                />
              ))}
            </section>
          )}
          {shown.length > 0 && (
            <section aria-label={t("coach.evidence")} data-coach-evidence>
              <h2 className="px-2 pt-4 pb-1 text-[12px] font-medium text-ink-3">
                {t("coach.evidence")}
              </h2>
              {weak.map((p) => patternItem(p))}
              {strong.map((p) => patternItem(p))}
            </section>
          )}
          {few.length > 0 && (
            <section aria-label={t("coach.tooFew")} data-coach-few>
              <h2 className="px-2 pt-3 pb-1 text-[12px] font-medium text-ink-3">
                {t("coach.tooFew")}
              </h2>
              {few.map((p) => patternItem(p, true))}
            </section>
          )}
          {people.length > 0 && (
            <section aria-label={t("coach.people")}>
              <h2 className="px-2 pt-4 pb-1 text-[12px] font-medium text-ink-3">
                {t("coach.people")}
              </h2>
              {people.map((p) => (
                <ListItem
                  key={p.person_id}
                  on={current?.kind === "person" && current.id === p.person_id}
                  title={p.name}
                  sub={t("coach.shared", { count: p.shared })}
                  data={{ "data-coach-person": p.person_id }}
                  onClick={() => setSel({ kind: "person", id: p.person_id })}
                />
              ))}
            </section>
          )}
          <div className="px-2 pt-5 flex flex-col gap-1.5 text-[12px] text-ink-3">
            {data && (
              <span data-coach-read>
                {t("coach.read", { count: data.overview.meetings_read })}
              </span>
            )}
            {nextMs != null && data?.enabled && (
              <span data-coach-profile-next>
                {t("coach.profile.next", {
                  date: shortDay(Math.max(nextMs, Date.now()), true),
                })}
              </span>
            )}
            {backfill?.running ? (
              <span data-coach-backfill-progress>
                {t("coach.backfillRunning", {
                  done: backfill.done,
                  total: backfill.total,
                })}
              </span>
            ) : (
              unread > 0 &&
              data?.enabled && (
                <span className="flex flex-col items-start gap-0.5">
                  <span>{t("coach.unread", { count: unread })}</span>
                  <button
                    type="button"
                    data-coach-backfill
                    className="text-ink-2 underline decoration-line-strong underline-offset-2 cursor-pointer hover:text-text"
                    onClick={() => {
                      void commands
                        .coachBackfill()
                        .then((p) =>
                          setData((d) => (d ? { ...d, backfill: p } : d)),
                        );
                    }}
                  >
                    {t("coach.backfill")}
                  </button>
                </span>
              )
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
        {openPage ? (
          <ProfileDetail
            key={openPage}
            kind={openPage}
            page={pages[openPage]}
            onRewrite={() => rewrite(openPage)}
          />
        ) : current?.kind === "person" ? (
          person && person.person_id === current.id ? (
            <PersonDetail view={person} fb={fb} />
          ) : null
        ) : pattern ? (
          <PatternDetail key={pattern.code} pattern={pattern} fb={fb} />
        ) : (
          data && (
            <div className="max-w-[560px] flex flex-col gap-2" data-coach-empty>
              <h2 className="font-display text-[22px] font-[650]">
                {patterns.length ? t("coach.tooFew") : t("coach.title")}
              </h2>
              <p className="text-[15px] text-ink-2">
                {patterns.length ? t("coach.tooFewHint") : t("coach.empty")}
              </p>
              {patterns.length > 0 && people.length > 0 && (
                <p className="text-[15px] text-ink-2">{t("coach.pick")}</p>
              )}
            </div>
          )
        )}
      </div>
    </div>
  );
};

type Feedback = {
  feedback: Record<string, string>;
  give: (m: CoachMoment, value: string | null) => void;
  visible: (m: CoachMoment) => boolean;
};

/** A quoted moment: the meeting, when, what came before, what was said. */
export const MomentCard: React.FC<{ m: CoachMoment; fb: Feedback }> = ({
  m,
  fb,
}) => {
  const { t } = useTranslation();
  const locale = useFormatLocale();
  const day =
    m.meeting_started_ms !== null
      ? new Intl.DateTimeFormat(locale, {
          weekday: "short",
          day: "numeric",
          month: "short",
        }).format(new Date(m.meeting_started_ms))
      : "";
  const who = (name: string | null, id?: string | null) =>
    id === "me" ? t("coach.you") : (name ?? "?");
  const given = fb.feedback[momentKey(m)] ?? m.feedback ?? "";
  return (
    <div
      className="vb-card p-3.5 flex flex-col gap-1.5"
      data-coach-moment={`${m.meeting_id}@${m.at_ms}`}
    >
      <div className="flex items-baseline justify-between gap-3 text-[12px] text-ink-3">
        <span className="truncate">
          {[m.meeting_title, day].filter(Boolean).join(" · ")}
        </span>
        <button
          type="button"
          title={t("coach.openInMeeting")}
          onClick={() => openMeetingAt(m.meeting_id, m.at_ms)}
          className="font-mono text-accent-ink cursor-pointer hover:underline"
          data-coach-open
        >
          {formatStamp(m.at_ms / 1000)}
        </button>
      </div>
      {m.before_text && (
        <p className="text-[13px] text-ink-2 line-clamp-2">
          <b className="font-semibold">{m.before_speaker}:</b> {m.before_text}
        </p>
      )}
      <p className="text-[14px] text-text">
        <b className="font-semibold">{who(m.speaker, m.person_id)}:</b>{" "}
        {t("coach.quoted", { quote: m.quote })}
      </p>
      <div className="flex gap-3 pt-0.5 text-[12px]">
        {(["fits", "wrong"] as const).map((v) => (
          <button
            key={v}
            type="button"
            aria-pressed={given === v}
            data-coach-feedback={v}
            onClick={() => fb.give(m, given === v ? null : v)}
            className={`cursor-pointer hover:text-text ${given === v ? "text-text font-medium" : "text-ink-3"}`}
          >
            {t(`coach.${v}`)}
          </button>
        ))}
      </div>
    </div>
  );
};

const PatternDetail: React.FC<{ pattern: CoachPattern; fb: Feedback }> = ({
  pattern: p,
  fb,
}) => {
  const { t } = useTranslation();
  const examples = p.examples.filter(fb.visible);
  const counter = p.counter && fb.visible(p.counter) ? p.counter : null;
  return (
    <div
      className="max-w-[640px] flex flex-col gap-6"
      data-coach-detail={p.code}
    >
      <div className="flex flex-col gap-1">
        <h2 className="font-display text-[26px] font-[650] leading-tight">
          {t(`coach.codes.${p.code}.you`)}
        </h2>
        <span className="text-[13px] text-ink-2">
          {p.positive ? `${t("coach.strength")} · ` : ""}
          {t("coach.moments", { count: p.count })}{" "}
          {t("coach.inMeetings", { count: p.meetings })}
        </span>
      </div>
      {!p.shown && (
        <p className="text-[13px] text-ink-3" data-coach-too-few>
          {t("coach.tooFewHint")}
        </p>
      )}
      <section className="flex flex-col gap-2">
        <h3 className="text-[12px] font-medium text-ink-3">
          {t("coach.soundedLike")}
        </h3>
        {examples.map((m) => (
          <MomentCard key={momentKey(m)} m={m} fb={fb} />
        ))}
      </section>
      {!p.positive && (
        <section className="flex flex-col gap-2">
          <h3 className="text-[12px] font-medium text-ink-3">
            {t("coach.otherWay")}
          </h3>
          {counter ? (
            <MomentCard m={counter} fb={fb} />
          ) : (
            <p className="text-[13px] text-ink-3">{t("coach.noOtherWay")}</p>
          )}
        </section>
      )}
      <p
        className="rounded-xl px-4 py-3 text-[14px] text-text bg-[color-mix(in_srgb,var(--color-logo-primary)_10%,transparent)]"
        data-coach-tip
      >
        <b className="font-semibold">{t("coach.tryThis")}:</b>{" "}
        {t(`coach.codes.${p.code}.tip`)}
      </p>
      <p className="text-[12px] text-ink-3">{t("coach.feedbackHint")}</p>
    </div>
  );
};

const PersonDetail: React.FC<{ view: CoachPersonView; fb: Feedback }> = ({
  view: v,
  fb,
}) => {
  const { t } = useTranslation();
  const [open, setOpen] = useState<string | null>(null);
  const name = v.name;
  const side = (count: number, meetings: number) =>
    count
      ? t("coach.count", {
          count,
          meetings: t("coach.nMeetings", { count: meetings }),
        })
      : t("coach.notSeen");
  return (
    <div
      className="max-w-[640px] flex flex-col gap-6"
      data-coach-person-view={v.person_id}
    >
      <div className="flex flex-col gap-1">
        <h2 className="font-display text-[26px] font-[650] leading-tight">
          {t("coach.personTitle", { name })}
        </h2>
        <span className="text-[13px] text-ink-2">
          {t("coach.shared", { count: v.shared_meetings })} ·{" "}
          {t("coach.personSub", { name })}
        </span>
      </div>
      <section className="flex flex-col gap-2">
        <h3 className="text-[12px] font-medium text-ink-3">
          {t("coach.personMine", { name })}
        </h3>
        {v.mine.length === 0 && (
          <p className="text-[13px] text-ink-3">{t("coach.personNothing")}</p>
        )}
        {v.mine.map((p) => (
          <div key={p.code} className="flex flex-col gap-2">
            <button
              type="button"
              data-coach-pair={p.code}
              aria-expanded={open === p.code}
              onClick={() => setOpen(open === p.code ? null : p.code)}
              className="vb-card px-3.5 py-3 grid grid-cols-[1fr_auto] gap-x-4 gap-y-0.5 text-start cursor-pointer hover:bg-wash"
            >
              <span className="text-[14px] font-semibold">
                {t(`coach.codes.${p.code}.you`)}
                {p.positive && (
                  <span className="ms-2 text-[12px] font-normal text-ink-3">
                    {t("coach.strength")}
                  </span>
                )}
              </span>
              <span
                className="text-[13px] text-text text-end"
                data-coach-with={p.with_count}
              >
                {t("coach.withName", { name })}:{" "}
                {side(p.with_count, p.with_meetings)}
              </span>
              <span />
              <span
                className="text-[12px] text-ink-3 text-end"
                data-coach-else={p.else_count}
              >
                {t("coach.otherwise")}: {side(p.else_count, p.else_meetings)}
              </span>
            </button>
            {open === p.code &&
              p.examples
                .filter(fb.visible)
                .map((m) => <MomentCard key={momentKey(m)} m={m} fb={fb} />)}
          </div>
        ))}
      </section>
      <section className="flex flex-col gap-2" data-coach-theirs>
        <h3 className="text-[12px] font-medium text-ink-3">
          {t("coach.personTheirs", { name })} · {t("coach.personTheirsSub")}
        </h3>
        {v.theirs.length === 0 && (
          <p className="text-[13px] text-ink-3">{t("coach.personNothing")}</p>
        )}
        {v.theirs.map((p) => (
          <div key={p.code} className="flex flex-col gap-2">
            <span className="text-[14px] font-semibold">
              {t(`coach.codes.${p.code}.short`)}
              <span className="ms-2 text-[12px] font-normal text-ink-3">
                {t("coach.moments", { count: p.count })}{" "}
                {t("coach.inMeetings", { count: p.meetings })}
              </span>
            </span>
            {p.examples.filter(fb.visible).map((m) => (
              <MomentCard key={momentKey(m)} m={m} fb={fb} />
            ))}
          </div>
        ))}
      </section>
      <p className="text-[12px] text-ink-3">{t("coach.personHint")}</p>
    </div>
  );
};
