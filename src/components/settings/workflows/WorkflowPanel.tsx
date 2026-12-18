import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, ChevronDown, Loader2, Trash2, X } from "lucide-react";
import {
  commands,
  type HookRow,
  type MeetingSettings,
  type RunRow,
  type WorkflowsView,
} from "@/bindings";
import { notify } from "@/stores/noticeStore";
import { Switch } from "../../ui/Switch";
import { HookDetails, TasksDetails } from "./WorkflowDetails";
import { ChatPanel } from "./WorkflowChat";
import { TASKS_ID } from "@/lib/openWorkflow";
import { useFormatLocale } from "../meetings/useFormatLocale";

/** A workflow's panel on the right (Robin 17.12.2026, 2A: a click on the
 * row opens it; the gear is gone). Top to bottom: what it does in plain
 * words (for "Aufgaben abarbeiten lassen" its settings, for an own hook its
 * hooks.toml entry), "Verlauf" with each run's log (3A), "Löschen" for an
 * own hook, and the chat with the person's agent about this workflow. */

/** "heute 11:42", "gestern 15:31", "11. Dez.": a run's time, short. */
export function shortTime(ms: number, locale: string): string {
  const d = new Date(ms);
  const day = new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const now = new Date();
  const today = new Date(
    now.getFullYear(),
    now.getMonth(),
    now.getDate(),
  ).getTime();
  const days = Math.round((day - today) / 86400e3);
  const clock = d.toLocaleTimeString(locale, {
    hour: "2-digit",
    minute: "2-digit",
  });
  if (days === 0 || days === -1) {
    const word = new Intl.RelativeTimeFormat(locale, {
      numeric: "auto",
    }).format(days, "day");
    return `${word} ${clock}`;
  }
  return d.toLocaleDateString(locale, { day: "numeric", month: "short" });
}

/** The last run on the row: a tick or a cross and when (3A). */
export const LastRun: React.FC<{
  status: string | null;
  at: number | null;
}> = ({ status, at }) => {
  const { t } = useTranslation();
  const locale = useFormatLocale();
  if (!status || at == null) return null;
  const when = shortTime(at, locale);
  if (status === "running")
    return (
      <span
        className="text-[12px] text-ink-3 inline-flex items-center gap-1 whitespace-nowrap"
        data-workflow-last="running"
      >
        <Loader2 size={12} className="animate-spin" aria-hidden="true" />
        {t("workflows.running")}
      </span>
    );
  const ok = status === "ok";
  return (
    <span
      className={`text-[12px] inline-flex items-center gap-1 whitespace-nowrap tabular-nums ${
        ok ? "text-moss" : "text-error"
      }`}
      data-workflow-last={ok ? "ok" : "failed"}
      title={ok ? undefined : t("workflows.lastFailed")}
    >
      {ok ? (
        <Check size={12} aria-hidden="true" />
      ) : (
        <X size={12} aria-hidden="true" />
      )}
      {ok ? when : t("workflows.failedAt", { when })}
    </span>
  );
};

/** One of Sokki's own steps: id, when, what. */
export type BuiltIn = {
  id: string;
  title: string;
  when: string;
  what: string;
  /** A line under it, such as what runs after it. */
  note?: string;
};

export const WorkflowPanel: React.FC<{
  /** [`TASKS_ID`], an own hook's name, or a built-in step's id. */
  id: string;
  view: WorkflowsView;
  builtIn: BuiltIn | null;
  icon: React.ReactNode;
  /** When an own hook runs, in words. */
  hookWhen: (h: HookRow) => string;
  /** Its group's heading ("Nach jedem Meeting"). */
  hookGroup: (h: HookRow) => string;
  onClose: () => void;
  onSetHook: (name: string, on: boolean) => void;
  onSetTasks: (on: boolean, agent: string) => void;
  onRemove: (name: string) => void;
  onDraft: (name: string) => void;
  onChanged: (v: WorkflowsView) => void;
}> = ({
  id,
  view,
  builtIn,
  icon,
  hookWhen,
  hookGroup,
  onClose,
  onSetHook,
  onSetTasks,
  onRemove,
  onDraft,
  onChanged,
}) => {
  const { t } = useTranslation();
  const hook = view.hooks.find((h) => h.name === id) ?? null;
  const tasks = id === TASKS_ID;
  const installed = view.agents.filter((a) => a.installed);
  const agentName =
    view.agents.find((a) => a.id === view.tasks.agent)?.label ?? "Claude Code";
  const closeRef = useRef<HTMLButtonElement>(null);
  const [showCommand, setShowCommand] = useState(false);
  useEffect(() => setShowCommand(false), [id]);
  // The panel takes the focus, so Esc and Tab work at once.
  useEffect(() => closeRef.current?.focus({ preventScroll: true }), [id]);

  const title = tasks
    ? t("workflows.tasks")
    : hook
      ? hook.name
      : (builtIn?.title ?? id);
  const sub = tasks
    ? `${t("workflows.afterMeeting")} · ${agentName}`
    : hook
      ? `${t("workflows.ownWorkflow")} · ${hookGroup(hook)}`
      : t("workflows.builtIn");

  const chosenIssue = view.agents.find(
    (a) => a.id === view.tasks.agent,
  )?.known_issue;
  const failed =
    hook?.last_status != null &&
    hook.last_status !== "ok" &&
    hook.last_status !== "running";

  const what = (
    <div className="px-[18px] py-3 border-b border-line flex flex-col gap-2.5">
      <dl
        className="grid grid-cols-[72px_1fr] gap-x-3 gap-y-2 text-[13px] leading-[19px]"
        data-workflow-what
      >
        <dt className="text-ink-3">{t("workflows.when")}</dt>
        <dd>
          {tasks
            ? t("workflows.whenNoteReady")
            : hook
              ? hookWhen(hook)
              : builtIn?.when}
        </dd>
        <dt className="text-ink-3">{t("workflows.then")}</dt>
        <dd className="min-w-0">
          {tasks ? (
            t("workflows.tasksWhat")
          ) : hook ? (
            <code className="font-mono text-[12px] break-all">{hook.run}</code>
          ) : (
            builtIn?.what
          )}
        </dd>
        {tasks && installed.length > 1 && (
          <>
            <dt className="text-ink-3 self-center">{t("workflows.agent")}</dt>
            <dd>
              <div
                role="radiogroup"
                aria-label={t("workflows.agent")}
                className="inline-flex flex-wrap rounded-lg border border-line p-0.5 bg-[var(--vb-sidebar)]"
              >
                {installed.map((a) => (
                  <button
                    key={a.id}
                    type="button"
                    role="radio"
                    aria-checked={view.tasks.agent === a.id}
                    onClick={() => onSetTasks(view.tasks.on, a.id)}
                    className={`h-6 px-2.5 rounded-md text-[12px] cursor-pointer ${
                      view.tasks.agent === a.id
                        ? "bg-wash text-text"
                        : "text-ink-3 hover:text-text"
                    }`}
                  >
                    {a.label}
                  </button>
                ))}
              </div>
            </dd>
          </>
        )}
      </dl>
      {tasks && chosenIssue && (
        <p className="text-[12px] text-error">
          {t(`workflows.knownIssue.${chosenIssue}`)}
        </p>
      )}
      {tasks && installed.length === 0 && (
        <p className="text-[12px] text-ink-3">{t("workflows.tasksNoAgent")}</p>
      )}
      {builtIn?.note && (
        <p className="text-[12px] leading-[18px] text-ink-3">{builtIn.note}</p>
      )}
      {tasks && <TasksDetails view={view} />}
      {hook && (
        <>
          <button
            type="button"
            aria-expanded={showCommand}
            onClick={() => setShowCommand((s) => !s)}
            data-workflow-command
            className="self-start inline-flex items-center gap-1 text-[12px] text-logo-primary cursor-pointer hover:underline focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary rounded"
          >
            {t("workflows.showCommand")}
            <ChevronDown
              size={13}
              className={
                showCommand
                  ? "rotate-180 transition-transform"
                  : "transition-transform"
              }
            />
          </button>
          {showCommand && <HookDetails hook={hook} file={view.hooks_file} />}
        </>
      )}
    </div>
  );

  const head = (
    <>
      {what}
      {(tasks || hook) && (
        <History
          name={id}
          // A new run shows when the page's view has it.
          lastAt={tasks ? view.tasks.last_at : (hook?.last_at ?? null)}
          // …and when the running one ends (its start time stays).
          lastStatus={
            tasks ? view.tasks.last_status : (hook?.last_status ?? null)
          }
          tasks={tasks}
        />
      )}
      {hook && (
        <div className="px-[18px] py-2 border-b border-line">
          <button
            type="button"
            onClick={() => onRemove(hook.name)}
            data-workflow-remove={hook.name}
            className="inline-flex items-center gap-1.5 h-7 px-2.5 -ms-2.5 rounded-md text-[12.5px] text-error cursor-pointer hover:bg-error/10 focus:outline-none focus-visible:ring-1 focus-visible:ring-error"
          >
            <Trash2 size={13} />
            {t("workflows.remove")}
          </button>
        </div>
      )}
    </>
  );

  const suggestions = tasks
    ? [t("workflows.suggestMine"), t("workflows.suggestMails")]
    : [
        ...(failed ? [t("workflows.suggestWhy")] : []),
        t("workflows.suggestExplain"),
      ];

  return (
    <aside
      className="w-[400px] shrink-0 border-s border-line flex flex-col"
      style={{ background: "var(--vb-sidebar)" }}
      data-testid="workflow-panel"
      data-workflow-panel={id}
      aria-label={title}
    >
      <div className="flex items-start gap-2.5 px-[18px] pt-4 pb-3 border-b border-line">
        <span className="size-7 shrink-0 rounded-lg bg-wash grid place-items-center text-ink-2">
          {icon}
        </span>
        <div className="flex-1 min-w-0">
          <h2 className="text-[15px] font-semibold leading-7 truncate">
            {title}
          </h2>
          <p className="text-[12px] text-ink-3 truncate">{sub}</p>
        </div>
        {tasks && (
          <span className="pt-0.5">
            <Switch
              checked={view.tasks.on}
              disabled={installed.length === 0}
              onChange={(v) => onSetTasks(v, view.tasks.agent)}
              ariaLabel={title}
            />
          </span>
        )}
        {hook && (
          <span className="pt-0.5">
            <Switch
              checked={hook.enabled}
              onChange={(v) => onSetHook(hook.name, v)}
              ariaLabel={title}
            />
          </span>
        )}
        <button
          ref={closeRef}
          type="button"
          aria-label={t("workflows.close")}
          className="size-7 grid place-items-center rounded-md text-ink-3 hover:text-text hover:bg-wash cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
          onClick={onClose}
        >
          <X size={15} />
        </button>
      </div>
      {tasks || hook ? (
        <ChatPanel
          key={id}
          view={view}
          about={id}
          head={head}
          suggestions={suggestions}
          onDraft={onDraft}
          onChanged={onChanged}
        />
      ) : (
        <div className="flex-1 min-h-0 overflow-y-auto">{head}</div>
      )}
    </aside>
  );
};

/** "Verlauf": the workflow's last runs, each with its log (3A). */
const History: React.FC<{
  name: string;
  lastAt: number | null;
  lastStatus: string | null;
  tasks: boolean;
}> = ({ name, lastAt, lastStatus, tasks }) => {
  const { t } = useTranslation();
  const locale = useFormatLocale();
  const [runs, setRuns] = useState<RunRow[] | null>(null);
  useEffect(() => {
    let live = true;
    commands
      .workflowsRuns(name)
      .then((r) => {
        if (live && r.status === "ok") setRuns(r.data);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [name, lastAt, lastStatus]);
  const openLog = async (run: RunRow) => {
    const r = await commands.workflowsOpenLog(name, run.id);
    if (r.status === "error") notify({ title: r.error, level: "error" });
  };
  if (runs === null) return null;
  return (
    <section
      className="px-[18px] py-3 border-b border-line"
      data-workflow-history
    >
      <h3 className="mb-2 text-[11px] font-semibold tracking-[.04em] uppercase text-ink-3">
        {t("workflows.history")}
      </h3>
      {runs.length === 0 ? (
        <p className="text-[12.5px] text-ink-3">
          {t("workflows.historyEmpty")}
        </p>
      ) : (
        <ul className="flex flex-col gap-2">
          {runs.map((r) => {
            const ok = r.status === "ok";
            const running = r.status === "running";
            const why = r.last_line ?? r.error;
            return (
              <li
                key={r.id}
                className="grid grid-cols-[14px_92px_1fr] gap-x-2 text-[12.5px] leading-[18px]"
                data-run={ok ? "ok" : running ? "running" : "failed"}
              >
                <span className="pt-[3px] text-ink-3">
                  {running ? (
                    <Loader2 size={12} className="animate-spin" />
                  ) : ok ? (
                    <Check size={12} aria-label={t("workflows.runOk")} />
                  ) : (
                    <X
                      size={12}
                      className="text-error"
                      aria-label={t("workflows.lastFailed")}
                    />
                  )}
                </span>
                <span className="text-ink-3 tabular-nums whitespace-nowrap">
                  {shortTime(r.started_ms, locale)}
                </span>
                <span className="min-w-0 break-words">
                  <span className="text-text">
                    {r.meeting ??
                      (r.trigger === "test"
                        ? t("workflows.test")
                        : r.trigger === "manual"
                          ? t("workflows.byHand")
                          : "")}
                  </span>
                  {tasks && r.prepared != null && ok && (
                    <span className="text-ink-3">
                      {" · "}
                      {t("workflows.historyPrepared", { count: r.prepared })}
                    </span>
                  )}
                  {!ok && !running && why && (
                    <span className="text-error">
                      {" · "}
                      {why}
                    </span>
                  )}
                  {!ok && !running && r.has_log && (
                    <>
                      {" · "}
                      <button
                        type="button"
                        className="text-logo-primary cursor-pointer hover:underline"
                        onClick={() => void openLog(r)}
                      >
                        {t("workflows.log")}
                      </button>
                    </>
                  )}
                </span>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
};
