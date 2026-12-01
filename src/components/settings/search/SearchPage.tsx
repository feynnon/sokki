import React, { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Search } from "lucide-react";
import {
  commands,
  type Passage,
  type Passages,
  type PersonOption,
  type Thread,
} from "@/bindings";
import { Dropdown } from "@/components/ui/Dropdown";
import { Kbd, useKeyNames } from "@/components/ui/Kbd";
import { openMeetingAt } from "@/stores/meetingStore";
import { openDictation } from "../history/HistorySettings";
import { Page, PageHeader, Segmented } from "../sokki/parts";
import { formatStamp } from "../meetings/MeetingDetails";
import { PlayFrom } from "../meetings/PlayFrom";
import { useFormatLocale } from "../meetings/useFormatLocale";

/** Search over meetings, own notes and dictations (card ask-meetings,
 * Robin picked design C on 2026-11-30): its own page. Every result is a
 * passage with where and when it was said; no language model. */

type Kind = "all" | "meeting" | "notes" | "dictation";
type Range = "all" | "week" | "month" | "year";
type Tab = "passages" | "thread";

const DAYS: Record<Range, number | null> = {
  all: null,
  week: 7,
  month: 31,
  year: 365,
};
/** Results per list; the count line says how many there are in all. */
const LIMIT = 50;

/** The page reads this on mount: ⌘K or a link put a query here. */
let pendingQuery: string | null = null;

/** Opens Search, with the field focused (⌘K). */
export function openSearch(query?: string) {
  if (query !== undefined) pendingQuery = query;
  window.dispatchEvent(
    new CustomEvent("sokki-open-section", { detail: "search" }),
  );
  window.dispatchEvent(new CustomEvent("sokki-focus-search"));
}

/** Opens a passage where it was said. */
export function openPassage(p: Passage) {
  if (p.kind === "dictation") {
    openDictation(Number(p.source_ref));
  } else if (p.kind === "notes") {
    openMeetingAt(p.source_ref, null, "notes");
  } else if (p.cite.includes("#")) {
    // A decision or task with no turn found: its line in the summary.
    openMeetingAt(p.source_ref, null, "summary");
  } else {
    openMeetingAt(p.source_ref, p.start_ms);
  }
}

export const SearchPage: React.FC = () => {
  const { t } = useTranslation();
  const keys = useKeyNames();
  const [query, setQuery] = useState(() => {
    const q = pendingQuery ?? "";
    pendingQuery = null;
    return q;
  });
  const [kind, setKind] = useState<Kind>("all");
  const [range, setRange] = useState<Range>("all");
  const [person, setPerson] = useState<string>("");
  const [tab, setTab] = useState<Tab>("passages");
  const [people, setPeople] = useState<PersonOption[]>([]);
  const [result, setResult] = useState<Passages | null>(null);
  const [thread, setThread] = useState<Thread | null>(null);
  const [sel, setSel] = useState(0);
  const [failed, setFailed] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  const root = useRef<HTMLDivElement>(null);
  const seq = useRef(0);

  useEffect(() => {
    field.current?.focus();
    // Search by meaning needs the embedding model; it loads in ~1 s.
    void commands.searchWarm();
    const focus = () => {
      void commands.searchWarm();
      field.current?.focus();
      field.current?.select();
      if (pendingQuery !== null) {
        setQuery(pendingQuery);
        pendingQuery = null;
      }
    };
    window.addEventListener("sokki-focus-search", focus);
    void commands.searchPeople().then((r) => {
      if (r.status === "ok") setPeople(r.data);
    });
    return () => window.removeEventListener("sokki-focus-search", focus);
  }, []);

  // Every keystroke searches; only the newest answer is shown. The time
  // from the keystroke to results on screen goes on the page
  // (`data-search-ms`) and into the log, as every action's should.
  const q = query.trim();
  useEffect(() => {
    const n = ++seq.current;
    if (q.length < 2) {
      setResult(null);
      setThread(null);
      return;
    }
    const t0 = performance.now();
    const days = DAYS[range];
    const since = days === null ? null : Date.now() - days * 86_400_000;
    const who = person || null;
    const done = () =>
      requestAnimationFrame(() => {
        if (n !== seq.current) return;
        const ms = Math.round(performance.now() - t0);
        root.current?.setAttribute("data-search-ms", String(ms));
        console.debug(`Search: results on screen after ${ms} ms`);
      });
    if (tab === "thread") {
      void commands.searchThread(q, since, null, who).then((r) => {
        if (n !== seq.current) return;
        setFailed(r.status !== "ok");
        setThread(r.status === "ok" ? r.data : null);
        done();
      });
    } else {
      const kinds = kind === "all" ? [] : [kind];
      void commands
        .searchPassages(q, kinds, since, null, who, LIMIT)
        .then((r) => {
          if (n !== seq.current) return;
          setFailed(r.status !== "ok");
          setResult(r.status === "ok" ? r.data : null);
          setSel(0);
          done();
        });
    }
  }, [q, kind, range, person, tab]);

  const list = tab === "passages" ? (result?.passages ?? []) : [];
  const steps = tab === "thread" ? (thread?.steps ?? []) : [];
  const count = tab === "passages" ? list.length : steps.length;

  // ↑ ↓ move, ↩ opens; the field keeps the focus.
  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (!count) return;
      e.preventDefault();
      const next =
        e.key === "ArrowDown"
          ? Math.min(count - 1, sel + 1)
          : Math.max(0, sel - 1);
      setSel(next);
      root.current
        ?.querySelector(`[data-hit="${next}"]`)
        ?.scrollIntoView({ block: "nearest" });
    } else if (e.key === "Enter") {
      const p = tab === "passages" ? list[sel] : steps[sel]?.passage;
      if (p) {
        e.preventDefault();
        openPassage(p);
      }
    } else if (e.key === "Escape" && query) {
      e.preventDefault();
      setQuery("");
    }
  };
  useEffect(() => setSel(0), [tab]);

  const personOptions = useMemo(
    () => [
      { value: "", label: t("search.anyone") },
      ...people.map((p) => ({
        value: p.person_id,
        label: p.is_me ? t("search.me") : p.name,
      })),
    ],
    [people, t],
  );

  return (
    <div ref={root} data-search-page className="w-full">
      <Page>
        <PageHeader
          title={t("search.title")}
          description={t("search.description")}
        >
          <div className="shrink-0 pt-1">
            <Segmented<Tab>
              label={t("search.view")}
              value={tab}
              onChange={setTab}
              options={[
                { value: "passages", label: t("search.passages") },
                { value: "thread", label: t("search.thread") },
              ]}
            />
          </div>
        </PageHeader>
        <div className="flex flex-col gap-3 -mt-3">
          <label className="flex items-center gap-2.5 h-11 px-3.5 rounded-[10px] bg-wash border border-line focus-within:border-logo-primary transition-colors">
            <Search width={17} height={17} className="shrink-0 text-ink-3" />
            <input
              ref={field}
              data-search-field
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={onKey}
              placeholder={t("search.placeholder")}
              aria-label={t("search.title")}
              spellCheck={false}
              className="flex-1 min-w-0 bg-transparent text-[16px] text-text placeholder:text-ink-3 focus:outline-none select-text"
            />
            {query && <Kbd>{keys.esc}</Kbd>}
          </label>
          <div
            className="flex flex-wrap items-center gap-2"
            style={{ "--vb-control-w": "140px" } as React.CSSProperties}
          >
            {tab === "passages" && (
              <Segmented<Kind>
                label={t("search.kind")}
                value={kind}
                onChange={setKind}
                options={[
                  { value: "all", label: t("search.kinds.all") },
                  { value: "meeting", label: t("search.kinds.meeting") },
                  { value: "notes", label: t("search.kinds.notes") },
                  { value: "dictation", label: t("search.kinds.dictation") },
                ]}
              />
            )}
            <Dropdown
              tone="neutral"
              selectedValue={range}
              onSelect={(v) => setRange(v as Range)}
              options={(["all", "week", "month", "year"] as Range[]).map(
                (r) => ({ value: r, label: t(`search.range.${r}`) }),
              )}
            />
            {people.length > 0 && (
              <Dropdown
                tone="neutral"
                selectedValue={person}
                onSelect={setPerson}
                options={personOptions}
              />
            )}
          </div>
        </div>
        {q.length < 2 ? (
          <Intro />
        ) : failed ? (
          <p className="text-[13px] text-ink-2">{t("search.failed")}</p>
        ) : tab === "passages" ? (
          result && (
            <PassageList
              result={result}
              sel={sel}
              onHover={setSel}
              onRelax={(what) => {
                if (what === "person") setPerson("");
                if (what === "date") setRange("all");
                if (what === "kind") setKind("all");
              }}
            />
          )
        ) : (
          thread && <ThreadView thread={thread} sel={sel} onHover={setSel} />
        )}
        {count > 0 && (
          <div className="flex gap-4 text-[12px] text-ink-3">
            <span className="flex items-center gap-1.5">
              <Kbd>{keys.enter}</Kbd>
              {t("search.openHint")}
            </span>
            <span className="flex items-center gap-1.5">
              <Kbd>↑</Kbd>
              <Kbd>↓</Kbd>
              {t("search.moveHint")}
            </span>
          </div>
        )}
      </Page>
    </div>
  );
};

/** Before anything is typed: what this searches and what it can't. */
const Intro: React.FC = () => {
  const { t } = useTranslation();
  return (
    <div className="flex flex-col gap-1.5 text-[13px] text-ink-2 max-w-[60ch]">
      <p>{t("search.introWords")}</p>
      <p>{t("search.introThread")}</p>
    </div>
  );
};

const PassageList: React.FC<{
  result: Passages;
  sel: number;
  onHover: (i: number) => void;
  onRelax: (what: "person" | "date" | "kind") => void;
}> = ({ result, sel, onHover, onRelax }) => {
  const { t } = useTranslation();
  if (!result.passages.length)
    return <NoHits hint={result.hint} onRelax={onRelax} />;
  return (
    <div className="flex flex-col gap-2.5">
      <p className="text-[12px] text-ink-3" data-search-count>
        {result.total > result.passages.length
          ? t("search.countMore", {
              n: result.total,
              shown: result.passages.length,
            })
          : t("search.count", { count: result.total })}
      </p>
      {result.passages.map((p, i) => (
        <PassageCard
          key={p.cite + i}
          p={p}
          index={i}
          selected={i === sel}
          onHover={() => onHover(i)}
        />
      ))}
    </div>
  );
};

/** No passage: which filter hides some, as one click each. */
const NoHits: React.FC<{
  hint: string | null;
  onRelax: (what: "person" | "date" | "kind") => void;
}> = ({ hint, onRelax }) => {
  const { t } = useTranslation();
  const tips = (hint ?? "")
    .replace(/^relax /, "")
    .split(" ")
    .map((x) => x.split(":"))
    .filter(
      (x): x is ["person" | "date" | "kind", string] =>
        x.length === 2 && ["person", "date", "kind"].includes(x[0]),
    );
  return (
    <div className="flex flex-col gap-2 text-[13px]" data-search-empty>
      <p className="text-ink-2">{t("search.none")}</p>
      <div className="flex flex-wrap gap-2">
        {tips.map(([what, n]) => (
          <button
            key={what}
            type="button"
            onClick={() => onRelax(what)}
            className="h-7 px-3 rounded-lg bg-wash hover:bg-line text-text cursor-pointer"
          >
            {t(`search.relax.${what}`, { n })}
          </button>
        ))}
      </div>
      {!tips.length && <p className="text-ink-3">{t("search.noneTip")}</p>}
    </div>
  );
};

/** "Mi, 19. Nov." in the Mac's region. */
function useDay() {
  const locale = useFormatLocale();
  return (p: Passage) => {
    const ms = p.started_ms ?? (p.date ? Date.parse(p.date) : NaN);
    if (!Number.isFinite(ms)) return "";
    const d = new Date(ms);
    const sameYear = d.getFullYear() === new Date().getFullYear();
    return d.toLocaleDateString(locale, {
      weekday: "short",
      day: "numeric",
      month: "short",
      ...(sameYear ? {} : { year: "numeric" }),
    });
  };
}

function useSourceName() {
  const { t } = useTranslation();
  return (p: Passage) =>
    p.kind === "dictation"
      ? p.app
        ? t("search.dictationIn", { app: p.app })
        : t("search.kinds.oneDictation")
      : p.kind === "notes"
        ? t("search.ownNotes", { title: p.title || t("search.untitled") })
        : p.title || t("search.untitled");
}

const Quote: React.FC<{ p: Passage; className?: string }> = ({
  p,
  className,
}) => (
  <span className={className}>
    {p.parts.map((x, i) =>
      x.hit ? (
        <mark
          key={i}
          className="rounded-[3px] px-0.5 bg-logo-primary/20 text-text"
        >
          {x.text}
        </mark>
      ) : (
        <React.Fragment key={i}>{x.text}</React.Fragment>
      ),
    )}
  </span>
);

const Context: React.FC<{ near: Passage["before"] }> = ({ near }) =>
  near ? (
    <p className="text-[13px] leading-[19px] text-ink-3 line-clamp-2">
      {near.speaker && <span>{near.speaker}: </span>}
      {near.text}
    </p>
  ) : null;

const PassageCard: React.FC<{
  p: Passage;
  index: number;
  selected: boolean;
  onHover: () => void;
}> = ({ p, index, selected, onHover }) => {
  const { t } = useTranslation();
  const keys = useKeyNames();
  const day = useDay();
  const name = useSourceName();
  const at =
    p.start_ms !== null && p.kind !== "dictation"
      ? formatStamp(p.start_ms / 1000)
      : null;
  const meta = [day(p), at, p.speaker].filter(Boolean).join(" · ");
  const canPlay = p.kind === "meeting" && p.has_audio && p.start_ms !== null;
  return (
    <div
      data-hit={index}
      data-cite={p.cite}
      onMouseEnter={onHover}
      onClick={(e) => {
        // The buttons inside act on their own.
        if ((e.target as HTMLElement).closest("button")) return;
        openPassage(p);
      }}
      className={`flex flex-col gap-1.5 rounded-[10px] border px-3.5 py-3 cursor-pointer transition-colors ${
        selected ? "border-logo-primary/50 bg-wash" : "border-line"
      }`}
    >
      <div className="flex items-baseline gap-2 min-w-0">
        <span className="text-[13px] font-semibold truncate">{name(p)}</span>
        <span className="text-[12px] text-ink-3 truncate">{meta}</span>
        {p.approx_time && (
          <span
            className="text-[11px] text-ink-3"
            title={t("search.approxTip")}
          >
            {t("search.approx")}
          </span>
        )}
        <span className="flex-1" />
        {canPlay && (
          <PlayFrom
            meetingId={p.source_ref}
            startS={p.start_ms! / 1000}
            className="h-7 text-[12px] self-center shrink-0"
          />
        )}
        <button
          type="button"
          onClick={() => openPassage(p)}
          className="h-7 inline-flex items-center gap-1.5 rounded-lg bg-wash px-2.5 text-[12px] font-medium text-text hover:bg-line cursor-pointer self-center shrink-0 focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
        >
          {t("search.open")}
          {selected && <Kbd>{keys.enter}</Kbd>}
        </button>
      </div>
      <Context near={p.before} />
      <Quote
        p={p}
        className="text-[15px] leading-[22px] text-text select-text"
      />
      <Context near={p.after} />
    </div>
  );
};

/** One topic across meetings, oldest first: where it came up, what was
 * decided, each with its passage. Roles come from the meeting's lists
 * (decisions, tasks), never from guessing; a step found only by word
 * matching says so (KNOWN_ISSUES IX1). */
const ThreadView: React.FC<{
  thread: Thread;
  sel: number;
  onHover: (i: number) => void;
}> = ({ thread, sel, onHover }) => {
  const { t } = useTranslation();
  const keys = useKeyNames();
  const day = useDay();
  const name = useSourceName();
  if (!thread.steps.length)
    return (
      <p className="text-[13px] text-ink-2" data-search-empty>
        {t("search.none")}
      </p>
    );
  const dates = thread.steps.map((s) => day(s.passage));
  return (
    <div className="flex flex-col gap-3">
      <p className="text-[12px] text-ink-3" data-search-count>
        {t("search.threadCount", {
          count: thread.meetings,
          from: dates[0],
          to: dates[dates.length - 1],
        })}
      </p>
      <ol className="flex flex-col">
        {thread.steps.map((s, i) => {
          const p = s.passage;
          const at =
            p.start_ms !== null ? formatStamp(p.start_ms / 1000) : null;
          const strong = s.role === "decision";
          const last = i === thread.steps.length - 1;
          return (
            <li
              key={p.cite + s.role + i}
              data-hit={i}
              data-role={s.role}
              data-cite={p.cite}
              onMouseEnter={() => onHover(i)}
              onClick={() => openPassage(p)}
              className={`grid grid-cols-[18px_1fr] gap-3 rounded-lg px-2 cursor-pointer ${i === sel ? "bg-wash" : ""}`}
            >
              <div className="flex flex-col items-center">
                <span
                  className={`mt-[9px] size-2.5 rounded-full ${strong ? "bg-logo-primary" : "bg-ink-3"}`}
                />
                {!last && <span className="flex-1 w-0.5 bg-line mt-1" />}
              </div>
              <div className="flex flex-col gap-1 pt-1.5 pb-4 min-w-0">
                <span
                  className={`text-[11px] font-semibold uppercase tracking-[0.04em] ${strong ? "text-accent-ink" : "text-ink-3"}`}
                >
                  {t(`search.roles.${s.role}`)}
                </span>
                {s.item && (
                  <span className="text-[15px] leading-[22px] font-medium">
                    {s.item}
                  </span>
                )}
                {(!s.item ||
                  p.parts.map((x) => x.text).join("") !== s.item) && (
                  <Quote
                    p={p}
                    className={`leading-[22px] select-text ${s.item ? "text-[13px] text-ink-2" : "text-[15px] text-text"}`}
                  />
                )}
                <span className="text-[12px] text-ink-3 flex flex-wrap items-center gap-x-1.5">
                  {[name(p), day(p), at, p.speaker].filter(Boolean).join(" · ")}
                  {s.pointer && (
                    <span title={t("search.pointerTip")}>
                      · {t("search.pointer")}
                    </span>
                  )}
                  {i === sel && <Kbd>{keys.enter}</Kbd>}
                </span>
              </div>
            </li>
          );
        })}
      </ol>
    </div>
  );
};
