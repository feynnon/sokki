import React, {
  useCallback,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import {
  Check,
  ChevronDown,
  Loader2,
  Lock,
  RotateCcw,
  Sparkles,
} from "lucide-react";
import {
  commands,
  type MeetingSettings,
  type TaskRow,
  type WaitingItem,
  type WorkflowsView,
} from "@/bindings";
import { notify } from "@/stores/noticeStore";
import {
  openMeeting,
  openMeetingAt,
  useMeetingStore,
} from "@/stores/meetingStore";
import { countOpenedOncePerDay, patchMeetings } from "./patchMeetings";
import { useSettings } from "@/hooks/useSettings";
import { Button } from "../../ui/Button";
import { Switch } from "../../ui/Switch";
import { useFormatLocale } from "../meetings/useFormatLocale";
import { ContinueButton } from "../meetings/MeetingWorkflows";

/** Aufgaben: every task from every meeting, newest meeting first (design 1
 * "Liste + Erledigen lassen", standard A "Neue Aufgaben: Nichts tun ⌄",
 * Robin 2026-12-10). Ticking writes the box into the meeting's note.
 * "Erledigen lassen" hands one task to Claude Code or Codex; what it
 * prepared waits at the task itself, so nobody has to look for it in
 * Workflows (user feedback, 10 Dec: "rechts geht nochmal eine Sidebar
 * auf"). Out of the box nothing happens to new tasks.
 *
 * Round two (Robin, 14.12.2026, V1 "Ruhige Zeile + Neu anfangen"): one
 * quiet line per task; time and quote show on hover or focus, the time
 * jumps into the transcript. "Neu anfangen" hides every open task of the
 * meetings so far (`meetings.tasks_since`), at once and without touching a
 * note. A handed-over task counts as done. The switch on top takes the
 * page out of the sidebar (`meetings.tasks_page`). */

const POLL_MS = 4000;
// "Neu anfangen" keeps the tasks of a meeting still running, unless it has
// run this long (stuck). Off (no real case yet, AGENTS.md "As few rules as
// possible"); a stuck meeting only makes the button hide less.
const STUCK_AFTER_S = Infinity;
type Filter = "open" | "all" | "done";

/** "angebot prüfen!" and "Angebot prüfen" are the same task. */
const norm = (s: string) =>
  s
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim();
const key = (meeting: string, text: string) => `${meeting}\u0000${norm(text)}`;

const mmss = (ms: number) => {
  const s = Math.floor(ms / 1000);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = String(s % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${sec}` : `${m}:${sec}`;
};

interface HandOffDone {
  meeting_id: string;
  text: string;
  ok: boolean;
  error: string | null;
}

export const TasksPage: React.FC = () => {
  const { t } = useTranslation();
  const locale = useFormatLocale();
  const [tasks, setTasks] = useState<TaskRow[] | null>(null);
  const [view, setView] = useState<WorkflowsView | null>(null);
  const [filter, setFilterState] = useState<Filter>("open");
  // Ticked here: stays (struck through) under "Offen" so a slip can be
  // undone, until the view changes.
  const [justTicked, setJustTicked] = useState<Set<string>>(new Set());
  const setFilter = (f: Filter) => {
    setJustTicked(new Set());
    setFilterState(f);
  };
  // Tasks handed over and still running, by key.
  const [running, setRunning] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState<string | null>(null);
  const { settings, refreshSettings } = useSettings();
  const m = settings?.meetings as MeetingSettings | undefined;
  // Set here at once; the setting follows.
  const [sinceHere, setSinceHere] = useState<number | null>(null);
  const since = sinceHere ?? m?.tasks_since ?? 0;
  // A write that fails says so, with the retry as its button, and the
  // page goes back to what is saved.
  const saveMeetings = async (
    patch: Partial<MeetingSettings>,
    retry: () => void = () => void saveMeetings(patch),
  ): Promise<boolean> => {
    try {
      await patchMeetings(patch);
    } catch (e) {
      console.warn("Tasks: settings not saved", e);
      setSinceHere(null);
      notify({
        title: t("tasks.saveFailed"),
        level: "error",
        action: {
          label: t("meetings.tryAgain"),
          onClick: retry,
        },
      });
      await refreshSettings();
      return false;
    }
    await refreshSettings();
    return true;
  };
  // Once the setting has it, the setting leads again (an edit through
  // `sokki config` then shows).
  useEffect(() => {
    if (sinceHere !== null && m?.tasks_since === sinceHere) setSinceHere(null);
  }, [m?.tasks_since, sinceHere]);
  useEffect(() => {
    countOpenedOncePerDay();
  }, []);

  const load = useCallback(async () => {
    const [a, b] = await Promise.all([
      commands.tasksList(),
      commands.workflowsView(),
    ]);
    if (a.status === "ok") setTasks(a.data);
    if (b.status === "ok") setView(b.data);
  }, []);
  useEffect(() => {
    void load();
    const id = window.setInterval(() => void load(), POLL_MS);
    return () => window.clearInterval(id);
  }, [load]);
  useEffect(() => {
    const un = listen<HandOffDone>("task-hand-off-done", (e) => {
      const k = key(e.payload.meeting_id, e.payload.text);
      setRunning((r) => {
        const { [k]: _, ...rest } = r;
        return rest;
      });
      if (!e.payload.ok)
        notify({
          title: t("tasks.handOffFailed"),
          detail: e.payload.error ?? undefined,
          level: "error",
        });
      void load();
    });
    return () => void un.then((f) => f());
  }, [load, t]);

  const installed = view?.agents.filter((a) => a.installed) ?? [];
  const agentLabel = (id: string) =>
    view?.agents.find((a) => a.id === id)?.label ?? id;

  // What waits, at the task it was prepared for.
  const waitingAt = useMemo(() => {
    const m = new Map<string, WaitingItem[]>();
    for (const w of view?.waiting ?? []) {
      const k = key(w.meeting_id, w.task);
      m.set(k, [...(m.get(k) ?? []), w]);
    }
    return m;
  }, [view]);

  const tick = async (row: TaskRow, done: boolean) => {
    setJustTicked((j) => new Set(j).add(key(row.meeting_id, row.text)));
    // At once; the note follows.
    setTasks((ts) =>
      (ts ?? []).map((x) =>
        x.meeting_id === row.meeting_id && x.text === row.text
          ? { ...x, done }
          : x,
      ),
    );
    const r = await commands.taskSetDone(row.meeting_id, row.text, done);
    if (r.status === "error") {
      notify({ title: r.error, level: "error" });
      void load();
      return;
    }
    // Ticked: what the agent prepared for it in a session is done too.
    const going = (waitingAt.get(key(row.meeting_id, row.text)) ?? []).filter(
      inSession,
    );
    if (done && going.length) void settle(going, "done");
  };

  // Handed over is done for the list (Robin, 14.12.2026): ticked at once,
  // as the backend ticks it in the note; it stays in view while it runs.
  const handOff = async (row: TaskRow, agent: string) => {
    const k = key(row.meeting_id, row.text);
    setRunning((r) => ({ ...r, [k]: agent }));
    setJustTicked((j) => new Set(j).add(k));
    setTasks((ts) =>
      (ts ?? []).map((x) =>
        x.meeting_id === row.meeting_id && x.text === row.text
          ? { ...x, done: true }
          : x,
      ),
    );
    const r = await commands.taskHandOff(row.meeting_id, row.text, agent);
    if (r.status === "error") {
      setRunning(({ [k]: _, ...rest }) => rest);
      notify({ title: r.error, level: "error" });
      void load();
    }
  };

  // Now, or just before a meeting that is still recording or being
  // processed: its tasks arrive after the click and must stay in "Offen"
  // (second review, 16.12.2026).
  const cleanSlateAt = () => {
    const now = Math.floor(Date.now() / 1000);
    // A meeting "running" for more than half a day is stuck, not running:
    // it doesn't pull the cut back (second review, 16.12.).
    const running = useMeetingStore
      .getState()
      .meetings.filter(
        (x) => x.status.kind === "recording" || x.status.kind === "processing",
      )
      .map((x) => Math.floor(Date.parse(x.started_at) / 1000) - 1)
      .filter((x) => Number.isFinite(x) && x > now - STUCK_AFTER_S);
    return Math.min(now, ...running);
  };

  const cleanSlate = (at: number) => {
    setSinceHere(at);
    setJustTicked(new Set());
    if (at > 0) void commands.tasksCount("clean_slate");
    void saveMeetings({ tasks_since: at });
  };

  // A local write (milliseconds); only once it is saved does the page go
  // and say so, and only then is it counted.
  const turnOff = async () => {
    if (!(await saveMeetings({ tasks_page: false }, () => void turnOff())))
      return;
    void commands.tasksCount("turned_off");
    // The way back in one click (docs/design/fix-in-place.md); later it
    // is in Einstellungen › Meetings.
    notify({
      title: t("tasks.turnedOff"),
      level: "warning",
      action: {
        label: t("tasks.turnBackOn"),
        onClick: async () => {
          if (!(await saveMeetings({ tasks_page: true }))) return;
          window.dispatchEvent(
            new CustomEvent("sokki-open-section", { detail: "tasks" }),
          );
        },
      },
    });
    window.dispatchEvent(
      new CustomEvent("sokki-open-section", { detail: "meetings" }),
    );
  };

  const act = async (w: WaitingItem, action: string) => {
    setBusy(`${w.meeting_id}/${w.item_id}`);
    const r = await commands.workflowsItem(w.meeting_id, w.item_id, action);
    setBusy(null);
    if (r.status === "ok") {
      setView(r.data);
      if (action === "send") notify({ title: t("workflows.sent") });
    } else notify({ title: r.error, level: "error" });
  };

  // Erledigt / Verwerfen for work prepared in a session: it continues in
  // the agent's app, so Sokki only needs to hear it is settled, else it
  // waits for good.
  const settle = async (items: WaitingItem[], action: "done" | "drop") => {
    for (const w of items) {
      // Busy while it goes: a second click doesn't decide it twice.
      setBusy(`${w.meeting_id}/${w.item_id}`);
      const r = await commands.workflowsItem(w.meeting_id, w.item_id, action);
      setBusy(null);
      if (r.status === "ok") setView(r.data);
      else {
        notify({ title: r.error, level: "error" });
        return;
      }
    }
  };

  const setStandard = async (on: boolean, agent: string) => {
    const changed =
      on !== view?.tasks.on || (on && agent !== view?.tasks.agent);
    setView((v) => (v ? { ...v, tasks: { ...v.tasks, on, agent } } : v));
    const r = await commands.workflowsSetTasks(on, agent);
    if (r.status === "ok") {
      setView(r.data);
      // Counted once it took, and only when it changed.
      if (changed)
        void commands.tasksCount(on ? `new_${agent}` : "new_nothing");
    } else notify({ title: r.error, level: "error" });
  };

  if (!tasks || !view) return null;

  // Still needs the person: not done, or something prepared waits.
  const needsYou = (x: TaskRow) => {
    const k = key(x.meeting_id, x.text);
    return !x.done || waitingAt.has(k) || k in running;
  };
  // Before "Neu anfangen": out of "Offen", unless something waits.
  const before = (x: TaskRow) => {
    if (since <= 0 || x.done) return false;
    const k = key(x.meeting_id, x.text);
    if (waitingAt.has(k) || k in running) return false;
    const at = Date.parse(x.date);
    return Number.isFinite(at) && at / 1000 < since;
  };
  const hidden = tasks.filter(before).length;
  const counts = {
    open: tasks.filter((x) => needsYou(x) && !before(x)).length,
    all: tasks.length,
    done: tasks.filter((x) => x.done).length,
  };
  const shown = tasks.filter((x) =>
    filter === "all"
      ? true
      : filter === "open"
        ? (needsYou(x) || justTicked.has(key(x.meeting_id, x.text))) &&
          !before(x)
        : x.done || justTicked.has(key(x.meeting_id, x.text)),
  );
  // By meeting, in the index's order (newest first).
  const groups: { id: string; title: string; date: string; rows: TaskRow[] }[] =
    [];
  for (const row of shown) {
    const g = groups.find((x) => x.id === row.meeting_id);
    if (g) g.rows.push(row);
    else
      groups.push({
        id: row.meeting_id,
        title: row.meeting_title,
        date: row.date,
        rows: [row],
      });
  }
  // Within a meeting, by person: yours first, then by name, nobody's last
  // (Robin, 16.12.2026: "innerhalb eines Termins sortiert nach Person").
  // Same person: the note's order.
  const rank = (r: TaskRow) => (r.mine ? 0 : r.owner ? 1 : 2);
  for (const g of groups)
    g.rows.sort(
      (a, b) =>
        rank(a) - rank(b) ||
        (a.owner ?? "").localeCompare(b.owner ?? "", locale),
    );
  // Prepared for a task the list doesn't show under that name: at its
  // meeting, so nothing that waits gets lost.
  const shownKeys = new Set(tasks.map((x) => key(x.meeting_id, x.text)));
  const strays = (view.waiting ?? []).filter(
    (w) => !shownKeys.has(key(w.meeting_id, w.task)),
  );
  // A meeting whose prepared work waits gets its heading (and its "Weiter
  // in" button) even when none of its tasks show: under "Offen" and
  // "Alle", not under "Erledigt" (waiting isn't done). In date order,
  // newest first, like the rest.
  if (filter !== "done") {
    for (const w of view.waiting ?? [])
      if (!groups.some((g) => g.id === w.meeting_id))
        groups.push({
          id: w.meeting_id,
          title: w.meeting_title,
          date: tasks.find((x) => x.meeting_id === w.meeting_id)?.date ?? w.at,
          rows: [],
        });
    const time = (iso: string) => {
      const n = Date.parse(iso);
      return Number.isFinite(n) ? n : 0;
    };
    groups.sort((a, b) => time(b.date) - time(a.date));
  }

  const day = (iso: string) => {
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return "";
    return new Intl.DateTimeFormat(locale, {
      weekday: "short",
      day: "numeric",
      month: "short",
      hour: "2-digit",
      minute: "2-digit",
    }).format(d);
  };

  return (
    <div
      className="max-w-3xl w-full mx-auto flex flex-col gap-4 pb-10"
      data-testid="tasks-page"
    >
      <div className="flex items-start gap-3">
        <div>
          <h1 className="text-[22px] font-semibold">{t("tasks.title")}</h1>
          <p className="text-[13px] text-ink-3">{t("tasks.subtitle")}</p>
        </div>
        <div
          className="ms-auto mt-1 flex items-center gap-2 text-[12.5px] text-ink-2"
          data-testid="tasks-page-switch"
        >
          <span id="tasks-in-sidebar">{t("tasks.inSidebar")}</span>
          <Switch
            checked={m?.tasks_page ?? true}
            ariaLabelledBy="tasks-in-sidebar"
            onChange={(on) => {
              // Off here; on again when the page was opened while hidden
              // (Workflows' "prüfen" leads here, prepared work waits here).
              if (on) void saveMeetings({ tasks_page: true });
              else void turnOff();
            }}
          />
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-3">
        <div role="tablist" className="flex gap-1">
          {(["open", "all", "done"] as Filter[]).map((f) => (
            <button
              key={f}
              type="button"
              role="tab"
              aria-selected={filter === f}
              data-testid={`tasks-filter-${f}`}
              onClick={() => setFilter(f)}
              className={`h-7 px-2.5 rounded-lg text-[12.5px] cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary ${
                filter === f
                  ? "bg-line text-text font-medium"
                  : "text-ink-2 hover:bg-wash"
              }`}
            >
              {t(`tasks.filter.${f}`)}{" "}
              <span className="text-ink-3 tabular-nums">{counts[f]}</span>
            </button>
          ))}
        </div>
        <span className="ms-auto" />
        {filter === "open" && counts.open > 0 && (
          <button
            type="button"
            data-testid="tasks-clean-slate"
            title={t("tasks.cleanSlateTitle")}
            onClick={() => cleanSlate(cleanSlateAt())}
            className="h-7 px-2.5 rounded-lg border border-line text-[12.5px] text-ink-2 inline-flex items-center gap-1.5 cursor-pointer hover:bg-wash hover:text-text focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
          >
            <RotateCcw size={12} />
            {t("tasks.cleanSlate")}
          </button>
        )}
        <Standard
          view={view}
          installed={installed.map((a) => a.id)}
          label={agentLabel}
          onChange={setStandard}
        />
      </div>

      {groups.length === 0 && (
        <p
          className="text-[13px] text-ink-3 py-10 text-center"
          data-testid="tasks-empty"
        >
          {filter === "done" ? t("tasks.noneDone") : t("tasks.none")}
        </p>
      )}

      {groups.map((g) => {
        // One agent session works through all of a meeting's tasks, so
        // "Weiter in …" is the meeting's (Robin 17.12.2026, 4A).
        const going = (view.waiting ?? []).filter(
          (w) => w.meeting_id === g.id && inSession(w),
        );
        return (
          <section
            key={g.id}
            className="flex flex-col"
            data-testid="tasks-group"
            data-meeting-date={g.date}
          >
            <div className="flex items-center gap-2 px-1 pb-1.5 min-h-9 border-b border-line">
              <h2 className="text-[13px] font-semibold truncate">
                {g.title || t("tasks.untitled")}
              </h2>
              <span className="text-[12px] text-ink-3 shrink-0">
                {day(g.date)}
              </span>
              <span className="ms-auto" />
              {going.length > 0 && (
                <>
                  <span
                    className="text-[12px] text-ink-2 truncate"
                    data-testid="tasks-group-prepared"
                  >
                    {t("tasks.preparedBy", {
                      agent: going[0].agent,
                      count: going.length,
                    })}
                  </span>
                  <ContinueButton
                    meetingId={g.id}
                    app={going[0].continue_in ?? ""}
                    className="!h-6 !px-2.5 !text-[12px]"
                  />
                </>
              )}
              <button
                type="button"
                onClick={() => openMeeting(g.id)}
                className="text-[12px] text-ink-3 hover:text-text cursor-pointer shrink-0"
              >
                {t("tasks.openNote")} ›
              </button>
            </div>
            {g.rows.map((row) => {
              const k = key(row.meeting_id, row.text);
              return (
                <Row
                  key={k}
                  row={row}
                  waiting={waitingAt.get(k) ?? []}
                  running={running[k] ? agentLabel(running[k]) : null}
                  installed={installed.map((a) => ({
                    id: a.id,
                    label: a.label,
                  }))}
                  busy={busy}
                  onTick={(d) => void tick(row, d)}
                  onHandOff={(a) => void handOff(row, a)}
                  onAct={(w, a) => void act(w, a)}
                  onSettle={(items, a) => void settle(items, a)}
                />
              );
            })}
            {strays
              .filter((w) => w.meeting_id === g.id)
              .map((w) =>
                inSession(w) ? (
                  <div
                    key={w.item_id}
                    className="group flex items-center gap-2 ps-8 py-2 border-b border-line/60 text-[13px] text-ink-2"
                    data-testid="waiting-stray"
                  >
                    <span className="truncate">{w.title}</span>
                    <PreparedMark />
                    <SettleActions
                      onSettle={(a) => void settle([w], a)}
                      busy={busy === `${w.meeting_id}/${w.item_id}`}
                    />
                  </div>
                ) : (
                  <div key={w.item_id} className="ps-9 pt-2">
                    <Prepared w={w} busy={busy} onAct={(a) => void act(w, a)} />
                  </div>
                ),
              )}
          </section>
        );
      })}
      {filter === "open" && hidden > 0 && (
        <p
          className="text-[12px] text-ink-3 text-center pt-2"
          data-testid="tasks-hidden"
        >
          {t("tasks.hidden", {
            count: hidden,
            date: new Intl.DateTimeFormat(locale, {
              day: "numeric",
              month: "short",
            }).format(new Date(since * 1000)),
          })}{" "}
          ·{" "}
          <button
            type="button"
            data-testid="tasks-show-again"
            onClick={() => cleanSlate(0)}
            className="text-ink-2 underline underline-offset-2 hover:text-text cursor-pointer"
          >
            {t("tasks.showAgain")}
          </button>
        </p>
      )}
    </div>
  );
};

/** "Neue Aufgaben: Nichts tun ⌄", always on top of the page (standard A).
 * The same switch as Workflows › "Aufgaben abarbeiten lassen". */
const Standard: React.FC<{
  view: WorkflowsView;
  installed: string[];
  label: (id: string) => string;
  onChange: (on: boolean, agent: string) => void;
}> = ({ view, installed, label, onChange }) => {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => {
      if (!ref.current?.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [open]);
  const current = view.tasks.on
    ? t("tasks.standard.prepareWith", { agent: label(view.tasks.agent) })
    : t("tasks.standard.nothing");
  const options: {
    on: boolean;
    agent: string;
    title: string;
    sub: string;
    ok: boolean;
  }[] = [
    {
      on: false,
      agent: view.tasks.agent,
      title: t("tasks.standard.nothing"),
      sub: t("tasks.standard.nothingSub"),
      ok: true,
    },
    ...(["claude", "codex"] as const).map((id) => ({
      on: true,
      agent: id,
      title: t("tasks.standard.prepareWith", { agent: label(id) }),
      sub: installed.includes(id)
        ? t("tasks.standard.prepareSub", {
            cmd: id === "codex" ? "codex exec" : "claude -p",
          })
        : t("tasks.standard.notInstalled"),
      ok: installed.includes(id),
    })),
  ];
  return (
    <div ref={ref} className="relative flex items-center gap-2 text-[12.5px]">
      <span className="text-ink-3">{t("tasks.standard.label")}</span>
      <button
        type="button"
        data-testid="tasks-standard"
        title={t("tasks.standard.footnote")}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
        className="h-7 px-2.5 rounded-lg bg-wash border border-line inline-flex items-center gap-1.5 cursor-pointer hover:bg-line focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
      >
        {current}
        <ChevronDown size={13} className="text-ink-3" />
      </button>
      {open && (
        <div
          role="menu"
          className="absolute end-0 top-9 z-20 w-[320px] rounded-xl border border-line bg-[var(--vb-sidebar)] shadow-xl p-1.5"
        >
          <div className="px-2.5 pt-1.5 pb-1 text-[11.5px] text-ink-3">
            {t("tasks.standard.question")}
          </div>
          {options.map((o) => {
            const on =
              o.on === view.tasks.on && (!o.on || o.agent === view.tasks.agent);
            return (
              <button
                key={o.on ? o.agent : "none"}
                type="button"
                role="menuitemradio"
                aria-checked={on}
                disabled={!o.ok}
                data-testid={`tasks-standard-${o.on ? o.agent : "none"}`}
                onClick={() => {
                  setOpen(false);
                  onChange(o.on, o.agent);
                }}
                className="w-full flex items-start gap-2 px-2.5 py-2 rounded-lg text-start cursor-pointer hover:bg-wash disabled:opacity-50 disabled:cursor-default"
              >
                <span className="size-4 mt-0.5 shrink-0 text-logo-primary">
                  {on && <Check size={15} />}
                </span>
                <span className="flex flex-col">
                  <span className="text-[13px] text-text">{o.title}</span>
                  <span className="text-[11.5px] leading-4 text-ink-3">
                    {o.sub}
                  </span>
                </span>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
};

/** One quiet line: box, task, who and when. Time and quote wait for
 * hover or focus (Robin, 14.12.2026: "makes it appear quite cluttered");
 * the time is the one click into the transcript. */
const Row: React.FC<{
  row: TaskRow;
  waiting: WaitingItem[];
  running: string | null;
  installed: { id: string; label: string }[];
  busy: string | null;
  onTick: (done: boolean) => void;
  onHandOff: (agent: string) => void;
  onAct: (w: WaitingItem, action: string) => void;
  onSettle: (items: WaitingItem[], action: "done" | "drop") => void;
}> = ({
  row,
  waiting,
  running,
  installed,
  busy,
  onTick,
  onHandOff,
  onAct,
  onSettle,
}) => {
  const { t } = useTranslation();
  const [menu, setMenu] = useState(false);
  const quoteId = useId();
  const owner = row.mine ? t("tasks.me") : row.owner;
  // Prepared in an agent session: it continues from the meeting's heading.
  const going = waiting.filter(inSession);
  const canHandOff =
    !row.done && !running && waiting.length === 0 && installed.length > 0;
  const reveal =
    "hidden group-hover:inline-flex group-focus-within:inline-flex";
  return (
    <div
      className="group relative flex gap-3 px-1 py-2 border-b border-line/60 hover:bg-wash focus-within:bg-wash rounded-md"
      data-testid="task-row"
      onMouseLeave={() => setMenu(false)}
    >
      <input
        type="checkbox"
        checked={row.done}
        onChange={(e) => onTick(e.target.checked)}
        aria-label={row.text}
        className="mt-[3px] size-4 shrink-0 cursor-pointer accent-[var(--color-logo-primary)]"
      />
      <div className="flex-1 min-w-0 flex flex-col gap-1">
        <div className="flex items-start gap-2">
          <span
            aria-describedby={row.quote ? quoteId : undefined}
            className={`text-[13.5px] leading-5 select-text ${row.done ? "line-through text-ink-3" : ""}`}
          >
            {row.text}
          </span>
          {going.length > 0 && <PreparedMark title={going[0].title} />}
          {going.length > 0 && (
            <SettleActions
              onSettle={(a) => onSettle(going, a)}
              busy={going.some((w) => busy === `${w.meeting_id}/${w.item_id}`)}
            />
          )}
          <span className="ms-auto flex items-center gap-1.5 shrink-0">
            {row.at_ms != null && (
              <button
                type="button"
                data-testid="task-jump"
                onClick={() => openMeetingAt(row.meeting_id, row.at_ms)}
                className={`${reveal} h-5 items-center px-1 rounded text-[12px] tabular-nums text-logo-primary hover:underline underline-offset-2 cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary`}
                title={t("tasks.jump")}
              >
                {mmss(row.at_ms)} ›
              </button>
            )}
            {canHandOff && (
              <span className={`${reveal} relative`}>
                <Button
                  size="sm"
                  variant="secondary"
                  data-testid="task-hand-off"
                  className="!py-0 !px-2 !h-5 !text-[12px] inline-flex items-center gap-1"
                  onClick={() =>
                    installed.length === 1
                      ? onHandOff(installed[0].id)
                      : setMenu((m) => !m)
                  }
                >
                  <Sparkles size={12} />
                  {t("tasks.handOff")}
                </Button>
                {menu && (
                  <div
                    role="menu"
                    className="absolute end-0 top-7 z-30 w-[260px] rounded-xl border border-line bg-[var(--vb-sidebar)] shadow-xl p-1.5"
                  >
                    {installed.map((a) => (
                      <button
                        key={a.id}
                        type="button"
                        role="menuitem"
                        onClick={() => {
                          setMenu(false);
                          onHandOff(a.id);
                        }}
                        className="w-full flex flex-col px-2.5 py-2 rounded-lg text-start cursor-pointer hover:bg-wash"
                      >
                        <span className="text-[13px]">
                          {t("tasks.prepareWith", { agent: a.label })}
                        </span>
                        <span className="text-[11.5px] leading-4 text-ink-3">
                          {t("tasks.prepareWithSub")}
                        </span>
                      </button>
                    ))}
                  </div>
                )}
              </span>
            )}
            {owner && (
              <span
                className={`text-[11.5px] px-1.5 h-5 inline-flex items-center rounded-md ${row.mine ? "bg-logo-primary/15 text-text" : "bg-wash text-ink-2"}`}
              >
                {owner}
              </span>
            )}
            {row.due_text && (
              <span className="text-[11.5px] px-1.5 h-5 inline-flex items-center rounded-md bg-wash text-ink-2">
                {row.due_text}
              </span>
            )}
          </span>
        </div>
        {running && (
          <div
            className="text-[12px] text-ink-2 inline-flex items-center gap-1.5"
            data-testid="task-running"
          >
            <Loader2 size={12} className="animate-spin" />
            {t("tasks.running", { agent: running })}
          </div>
        )}
        {waiting
          .filter((w) => !inSession(w))
          .map((w) => (
            <Prepared
              key={w.item_id}
              w={w}
              busy={busy}
              onAct={(a) => onAct(w, a)}
            />
          ))}
      </div>
      {row.quote && (
        // Over the rows below, not between them: the list doesn't jump.
        <div
          id={quoteId}
          data-testid="task-quote"
          role="tooltip"
          className="invisible opacity-0 group-hover:visible group-hover:opacity-100 group-hover:delay-300 group-focus-within:visible group-focus-within:opacity-100 transition-opacity pointer-events-none absolute start-8 top-full -mt-1 z-20 max-w-[480px] rounded-lg border border-line bg-[var(--vb-sidebar)] shadow-xl px-3 py-2 text-[12px] leading-[17px] text-ink-2"
        >
          „{row.quote}“
        </div>
      )}
    </div>
  );
};

/** Prepared in an agent session, continued in the agent's app: a quiet
 * marker. A mail with a recipient keeps its card with Senden even then:
 * Sokki sends it, the session can't (AGENTS.md "Sokki does the step
 * itself"; second review 17.12.2026). */
const inSession = (w: WaitingItem) =>
  !!w.continue_in && !(w.kind === "mail" && w.to.length > 0);

/** The quiet marker at a task the agent prepared in a session; the
 * meeting's heading continues it (Robin 17.12.2026, 4A). */
const PreparedMark: React.FC<{ title?: string }> = ({ title }) => {
  const { t } = useTranslation();
  return (
    <span
      className="shrink-0 inline-flex items-center h-[18px] px-1.5 rounded-full border border-logo-primary/50 text-[11px] text-accent-ink"
      title={title}
      data-testid="prepared-mark"
    >
      {t("tasks.preparedMark")}
    </span>
  );
};

/** Erledigt / Verwerfen next to the marker, on hover or focus: the work
 * continues in the agent's app, and this tells Sokki it is settled. */
const SettleActions: React.FC<{
  onSettle: (action: "done" | "drop") => void;
  busy?: boolean;
}> = ({ onSettle, busy }) => {
  const { t } = useTranslation();
  const btn =
    "h-5 items-center px-1 rounded text-[12px] text-ink-2 hover:text-text hover:underline underline-offset-2 cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary disabled:opacity-50";
  return (
    <span
      className="hidden group-hover:inline-flex group-focus-within:inline-flex items-center gap-1 shrink-0"
      data-testid="prepared-settle"
    >
      <button
        type="button"
        className={`${btn} inline-flex`}
        disabled={busy}
        onClick={() => onSettle("done")}
        data-testid="prepared-done"
      >
        {t("workflows.done")}
      </button>
      <button
        type="button"
        className={`${btn} inline-flex`}
        disabled={busy}
        onClick={() => onSettle("drop")}
        data-testid="prepared-drop"
      >
        {t("workflows.drop")}
      </button>
    </span>
  );
};

/** What the agent prepared without a session to continue (runs from
 * before 14.12., or the agent is gone), with Senden / Öffnen / Erledigt /
 * Verwerfen: the same actions Workflows had (`workflows_item`). */
const Prepared: React.FC<{
  w: WaitingItem;
  busy: string | null;
  onAct: (action: string) => void;
}> = ({ w, busy, onAct }) => {
  const { t } = useTranslation();
  const b = busy === `${w.meeting_id}/${w.item_id}`;
  return (
    <div
      className="mt-1 rounded-xl border border-logo-primary/40 bg-logo-primary/5 p-3 flex flex-col gap-2"
      data-testid="waiting-item"
    >
      <div className="text-[11.5px] text-ink-3">
        {t("tasks.prepared", { agent: w.agent })}
      </div>
      <div className="text-[13px] font-semibold">{w.title}</div>
      {w.summary && (
        <p className="text-[12.5px] leading-[18px] text-ink-2 select-text">
          {w.summary}
        </p>
      )}
      {w.kind === "mail" && (
        <div className="rounded-lg bg-wash px-3 py-2 text-[12.5px] leading-[18px] select-text">
          <div className="text-ink-3">
            {t("workflows.mailTo")}{" "}
            <span className="text-text">
              {w.to.length ? w.to.join(", ") : t("workflows.noRecipient")}
            </span>
          </div>
          <div className="text-ink-3">
            {t("workflows.mailSubject")}{" "}
            <span className="text-text">{w.subject}</span>
          </div>
          <div className="mt-2 whitespace-pre-wrap">{w.body}</div>
        </div>
      )}
      <div className="flex items-center gap-2">
        <span className="text-[11px] text-ink-3 inline-flex items-center gap-1">
          <Lock size={11} />
          {t("workflows.onlyYouSend")}
        </span>
        <span className="ms-auto flex gap-2">
          <Button
            size="sm"
            variant="ghost"
            disabled={b}
            onClick={() => onAct("drop")}
          >
            {t("workflows.drop")}
          </Button>
          {w.kind === "file" && (
            <Button
              size="sm"
              variant="secondary"
              disabled={b}
              onClick={() => onAct("open")}
            >
              {t("workflows.open")}
            </Button>
          )}
          {w.kind === "mail" && w.to.length > 0 ? (
            <Button size="sm" disabled={b} onClick={() => onAct("send")}>
              {b ? (
                <Loader2 size={13} className="animate-spin" />
              ) : (
                t("workflows.sendMail")
              )}
            </Button>
          ) : (
            <Button size="sm" disabled={b} onClick={() => onAct("done")}>
              {t("workflows.done")}
            </Button>
          )}
        </span>
      </div>
    </div>
  );
};
