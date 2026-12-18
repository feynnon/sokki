import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  BellRing,
  Bot,
  ChevronRight,
  FileText,
  Mail,
  MessageSquare,
  Plus,
  SquareTerminal,
  X,
} from "lucide-react";
import {
  commands,
  type HookRow,
  type MeetingSettings,
  type WorkflowsView,
} from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { notify } from "@/stores/noticeStore";
import { Button } from "../../ui/Button";
import { Switch } from "../../ui/Switch";
import { ChatNoticeChoice } from "../meetings/ChatNotice";
import { useOsType } from "@/hooks/useOsType";
import { ChatPanel, SkillHint } from "./WorkflowChat";
import { LastRun, WorkflowPanel, type BuiltIn } from "./WorkflowPanel";
import {
  OPEN_WORKFLOW_EVENT,
  TASKS_ID,
  takeRequestedWorkflow,
} from "@/lib/openWorkflow";

/** Workflows (card workflows-page, design E2, Robin 2026-12-02): on the
 * left everything Sokki does by itself, grouped by when, as a flow with a
 * switch per step: the built-in steps (the same meeting settings as
 * Settings › Meetings), "Aufgaben abarbeiten lassen", and the person's own
 * hooks from hooks.toml. On the right, a panel: "Neuer Workflow" (the
 * person's Claude Code or Codex writes a hook, switched off, and tests it;
 * the person switches it on).
 *
 * Robin 17.12.2026 ("1A 2A 3A+B 4A"): a click on a row opens its panel
 * (what it does, its history with the log, "Löschen" for an own hook, the
 * chat about it); the gear is gone. Every row with runs shows its last one,
 * ✓ or ✗ with the time. The built-in step after each meeting is called
 * "Zusammenfassung und Aufgaben schreiben". */

type Panel = { kind: "chat" } | { kind: "workflow"; id: string } | null;

const AFTER_MEETING = [
  "meeting.note_ready",
  "meeting.recorded",
  "meeting.speakers_named",
];
const AT_START = ["meeting.started"];
const BEFORE_MEETING = ["calendar.upcoming"];
/** The reminder's leads, in seconds (`meeting_mail::reminder::LEADS_S`). */
export const REMINDER_LEADS = [60, 180, 300, 600];
const DICTATION = ["dictation.started", "dictation.done"];

const POLL_MS = 4000;

/** One workflow: its title, and on the right its last run, when it runs
 * and its controls. A click on the row opens its panel; the controls work
 * without it (Robin 17.12.2026, 2A). */
const Step: React.FC<{
  draft?: boolean;
  icon: React.ReactNode;
  title: React.ReactNode;
  /** The row's name for assistive tech (the title as text). */
  name: string;
  tag?: React.ReactNode;
  /** A second line, only where it says something the title can't (an
   * error, a missing app). */
  sub?: React.ReactNode;
  /** The last run: ✓ or ✗ and when (3A). */
  last?: React.ReactNode;
  right?: React.ReactNode;
  testId: string;
  /** When it runs ("15 Min. vorher", "montags 5:00"), grey, on the right. */
  time?: string;
  /** Its panel is open. */
  open: boolean;
  onOpen: (id: string) => void;
}> = ({
  draft,
  icon,
  title,
  name,
  tag,
  sub,
  last,
  right,
  testId,
  time,
  open,
  onOpen,
}) => (
  <div className="pb-2 min-w-0" data-workflow={testId}>
    <div
      onClick={() => onOpen(testId)}
      className={`group rounded-xl border cursor-pointer transition-colors ${
        draft
          ? "border-dashed border-logo-primary/70 bg-logo-primary/5"
          : open
            ? "border-logo-primary/70 bg-logo-primary/10"
            : "border-line bg-wash hover:border-line-strong"
      }`}
    >
      <div className="flex items-center gap-3 ps-3 pe-2 py-2 min-h-[44px]">
        <span className="size-7 shrink-0 rounded-lg bg-wash grid place-items-center text-ink-2">
          {icon}
        </span>
        <button
          type="button"
          aria-label={name}
          aria-expanded={open}
          data-workflow-open
          className="flex-1 min-w-0 text-start cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary rounded"
        >
          <span className="flex items-center gap-2 min-w-0">
            <span className="text-[13.5px] font-semibold truncate">
              {title}
            </span>
            {tag}
          </span>
          {sub && (
            <span className="block text-[12px] text-ink-3 truncate">{sub}</span>
          )}
        </button>
        {last}
        {time && (
          <span
            className="text-[12px] text-ink-3 whitespace-nowrap tabular-nums"
            data-workflow-time
          >
            {time}
          </span>
        )}
        {right && (
          // The switch and the choices work without opening the panel.
          <span
            className="flex items-center gap-2 shrink-0 cursor-default"
            onClick={(e) => e.stopPropagation()}
          >
            {right}
          </span>
        )}
        <ChevronRight
          size={15}
          aria-hidden="true"
          className="shrink-0 text-ink-3 group-hover:text-text"
        />
      </div>
    </div>
  </div>
);

const Tag: React.FC<{ blue?: boolean; children: React.ReactNode }> = ({
  blue,
  children,
}) => (
  <span
    className={`inline-flex items-center h-[18px] px-1.5 rounded-full text-[11px] shrink-0 ${
      blue ? "bg-logo-primary/15 text-[#bcd3ff]" : "bg-wash text-ink-2"
    }`}
  >
    {children}
  </span>
);

const GroupHead: React.FC<{ children: React.ReactNode }> = ({ children }) => (
  <div className="mt-4 mb-1.5 text-[11px] font-semibold tracking-[.04em] uppercase text-ink-3">
    {children}
  </div>
);

export const WorkflowsPage: React.FC = () => {
  // The call-chat notice writes into the call app through macOS
  // Accessibility; Windows has no such row (yet).
  const osType = useOsType();
  const mac = osType === "macos";
  const { t, i18n } = useTranslation();
  const { settings, refreshSettings } = useSettings();
  const ms = settings?.meetings as MeetingSettings | undefined;
  const [view, setView] = useState<WorkflowsView | null>(null);
  const [panel, setPanel] = useState<Panel>(null);
  const [draft, setDraft] = useState<string | null>(null);
  const openId = panel?.kind === "workflow" ? panel.id : null;

  const load = useCallback(async () => {
    const r = await commands.workflowsView();
    if (r.status === "ok") setView(r.data);
  }, []);
  useEffect(() => {
    void load();
    const id = window.setInterval(() => void load(), POLL_MS);
    return () => window.clearInterval(id);
  }, [load]);

  // A failed workflow's notice opens its panel (Robin 17.12.2026, 3B).
  useEffect(() => {
    const show = () => {
      const id = takeRequestedWorkflow();
      if (id) setPanel({ kind: "workflow", id });
    };
    show();
    window.addEventListener(OPEN_WORKFLOW_EVENT, show);
    return () => window.removeEventListener(OPEN_WORKFLOW_EVENT, show);
  }, []);

  const openRow = (id: string) =>
    setPanel((p) =>
      p?.kind === "workflow" && p.id === id ? null : { kind: "workflow", id },
    );
  const close = useCallback(() => {
    setPanel((p) => {
      // Back to the row it came from.
      if (p?.kind === "workflow")
        window.setTimeout(() =>
          document
            .querySelector<HTMLButtonElement>(
              `[data-workflow="${CSS.escape(p.id)}"] [data-workflow-open]`,
            )
            ?.focus(),
        );
      return null;
    });
  }, []);
  useEffect(() => {
    if (!panel) return;
    // Not from a field: Esc there ends typing (an IME, a suggestion), and
    // closing would lose the chat (second review 17.12.2026).
    const esc = (e: KeyboardEvent) => {
      const field =
        e.target instanceof HTMLElement &&
        e.target.closest(
          "textarea, select, [contenteditable]:not([contenteditable=false]), input:not([type=checkbox]):not([type=radio]):not([type=button]):not([type=submit]):not([type=range])",
        );
      if (e.key === "Escape" && !e.defaultPrevented && !e.isComposing && !field)
        close();
    };
    window.addEventListener("keydown", esc);
    return () => window.removeEventListener("keydown", esc);
  }, [panel, close]);

  const save = async (patch: Partial<MeetingSettings>) => {
    if (!ms) return;
    await commands.setMeetingSettings({ ...ms, ...patch });
    await refreshSettings();
  };

  const apply = (
    r:
      | { status: "ok"; data: WorkflowsView }
      | { status: "error"; error: string },
  ) => {
    if (r.status === "ok") setView(r.data);
    else notify({ title: r.error, level: "error" });
  };

  const setHook = async (name: string, on: boolean) => {
    // Show it at once; the file follows.
    setView((v) =>
      v
        ? {
            ...v,
            hooks: v.hooks.map((h) =>
              h.name === name ? { ...h, enabled: on } : h,
            ),
          }
        : v,
    );
    apply(await commands.workflowsSetHook(name, on));
  };

  // Gone at once, no question; the toast's "Undo" brings it back
  // (Robin 2026-12-14: "I cannot easily delete a workflow"). Only in its
  // panel since 17.12.
  const removeHook = async (name: string) => {
    setPanel(null);
    setView((v) =>
      v ? { ...v, hooks: v.hooks.filter((h) => h.name !== name) } : v,
    );
    const r = await commands.workflowsRemoveHook(name);
    if (r.status === "error") {
      notify({ title: r.error, level: "error" });
      void load();
      return;
    }
    const [next, entry] = r.data;
    setView(next);
    notify({
      title: t("workflows.deleted", { name }),
      level: "warning",
      action: {
        label: t("workflows.undoDelete"),
        onClick: () => void commands.workflowsRestoreHook(entry).then(apply),
      },
    });
  };

  const setTasks = async (on: boolean, agent: string) => {
    setView((v) => (v ? { ...v, tasks: { ...v.tasks, on, agent } } : v));
    apply(await commands.workflowsSetTasks(on, agent));
  };

  const connectSlack = async () => {
    const r = await commands.slackConnect();
    if (r.status === "ok") {
      await save({ slack_post_huddles: true });
      void load();
    } else if (!r.error.includes("cancelled")) {
      notify({ title: r.error, level: "error" });
    }
  };

  if (!view || !ms) return null;

  const anyAgent = view.agents.some((a) => a.installed);
  // Antigravity: Sokki says at once that it has a known bug (Robin
  // 2026-12-14: "dann melden wir: bekannter Bug bei antigravity").
  const chosenIssue = view.agents.find(
    (a) => a.id === view.tasks.agent,
  )?.known_issue;

  const minutes = (seconds: number) =>
    Number.isInteger(seconds / 60)
      ? seconds / 60
      : Math.round((seconds / 60) * 10) / 10;
  const minusMinutes = (seconds: number) =>
    t("workflows.minusMinutes", {
      n: minutes(seconds).toLocaleString(i18n.language),
    });
  const beforeEvery = (seconds: number) =>
    t("workflows.whenUpcoming", {
      n: minutes(seconds).toLocaleString(i18n.language),
    });

  /** When an own hook runs, in the person's words. */
  const hookWhen = (h: HookRow): string => {
    switch (h.on) {
      case "meeting.note_ready":
        return t("workflows.whenNoteReady");
      case "meeting.recorded":
        return t("workflows.whenRecorded");
      case "meeting.speakers_named":
        return t("workflows.whenSpeakers");
      case "meeting.started":
        return t("workflows.atStart");
      case "calendar.upcoming":
        return beforeEvery(h.before_s ?? 0);
      case "dictation.started":
        return t("workflows.whenDictationStarted");
      case "dictation.done":
        return t("workflows.afterDictation");
      case "schedule":
        return t("workflows.whenSchedule", { cron: h.cron ?? "" });
      default:
        return h.on;
    }
  };
  const hookGroup = (h: HookRow): string =>
    BEFORE_MEETING.includes(h.on)
      ? t("workflows.beforeMeeting")
      : AFTER_MEETING.includes(h.on)
        ? t("workflows.afterMeeting")
        : AT_START.includes(h.on)
          ? t("workflows.atStart")
          : DICTATION.includes(h.on)
            ? t("workflows.afterDictation")
            : h.on === "schedule"
              ? t("workflows.onSchedule")
              : t("workflows.other");

  const lead = REMINDER_LEADS.includes(ms.reminder_lead_s)
    ? ms.reminder_lead_s
    : 180;
  /** Sokki's own steps: what their panel says. Their ids start with
   * "sokki:", which a hook's name can't hold, so an own hook named
   * "reminder" keeps its own row and panel. */
  const builtIns: Record<string, BuiltIn> = {
    "sokki:reminder": {
      id: "sokki:reminder",
      title: t("workflows.reminder"),
      when: beforeEvery(lead),
      what: t("workflows.reminderSub"),
    },
    "sokki:chat_notice": {
      id: "sokki:chat_notice",
      title: t("workflows.chatNotice"),
      when: t("workflows.atStart"),
      what: t("workflows.chatNoticeSub"),
    },
    "sokki:note_ready": {
      id: "sokki:note_ready",
      title: t("workflows.noteReady"),
      when: t("workflows.afterMeeting"),
      what: t("workflows.noteReadySub"),
      note: t("workflows.noteReadyAfter"),
    },
    "sokki:mail_notes": {
      id: "sokki:mail_notes",
      title: t("workflows.mail"),
      when: t("workflows.whenNoteReady"),
      what: t("workflows.mailSub", {
        via: view.gmail ?? (mac ? "Apple Mail" : "Outlook"),
      }),
    },
    "sokki:slack_huddle": {
      id: "sokki:slack_huddle",
      title: t("workflows.slack"),
      when: t("workflows.whenNoteReady"),
      what: t("workflows.slackSub"),
    },
  };
  const ICONS: Record<string, React.ReactNode> = {
    "sokki:reminder": <BellRing size={15} />,
    "sokki:chat_notice": <MessageSquare size={15} />,
    "sokki:note_ready": <FileText size={15} />,
    "sokki:mail_notes": <Mail size={15} />,
    "sokki:slack_huddle": <MessageSquare size={15} />,
    [TASKS_ID]: <Bot size={15} />,
  };
  const row = { open: false, onOpen: openRow };
  const rowOf = (id: string) => ({ ...row, open: openId === id });

  const hookRow = (h: HookRow) => {
    const isDraft = draft === h.name && !h.enabled;
    return (
      <Step
        key={h.name}
        {...rowOf(h.name)}
        testId={h.name}
        name={h.name}
        time={
          h.before_s != null
            ? minusMinutes(h.before_s)
            : h.on === "schedule" && h.cron
              ? h.cron
              : undefined
        }
        draft={isDraft}
        icon={<SquareTerminal size={15} />}
        title={h.name}
        tag={isDraft ? <Tag blue>{t("workflows.draft")}</Tag> : undefined}
        last={<LastRun status={h.last_status} at={h.last_at} />}
        right={
          <Switch
            checked={h.enabled}
            onChange={(v) => void setHook(h.name, v)}
            ariaLabel={h.name}
          />
        }
      />
    );
  };

  const beforeHooks = view.hooks
    .filter((h) => BEFORE_MEETING.includes(h.on))
    .sort((a, b) => (b.before_s ?? 0) - (a.before_s ?? 0));
  const meetingHooks = view.hooks.filter((h) => AFTER_MEETING.includes(h.on));
  const startHooks = view.hooks.filter((h) => AT_START.includes(h.on));
  const dictationHooks = view.hooks.filter((h) => DICTATION.includes(h.on));
  const scheduleHooks = view.hooks.filter((h) => h.on === "schedule");
  const otherHooks = view.hooks.filter(
    (h) =>
      ![
        ...BEFORE_MEETING,
        ...AFTER_MEETING,
        ...AT_START,
        ...DICTATION,
        "schedule",
      ].includes(h.on),
  );
  // A panel whose workflow is gone (deleted elsewhere) closes.
  const shown =
    openId === null ||
    openId === TASKS_ID ||
    openId in builtIns ||
    view.hooks.some((h) => h.name === openId);

  return (
    <div className="flex-1 min-h-0 flex">
      <div className="flex-1 min-w-0 overflow-y-auto">
        <div className="max-w-[760px] mx-auto px-10 pt-6 pb-10">
          <div className="flex items-center gap-4">
            <h1 className="flex-1 min-w-0 font-display text-[26px] font-[650] leading-tight">
              {t("workflows.title")}
            </h1>
            {/* Whole pixels: size="sm" lands on 11.25px text at the 15px
                root and blurs. The plus has 2px of air inside its box, so
                the left padding is 2px less to look even. */}
            <Button
              onClick={() => setPanel({ kind: "chat" })}
              data-testid="workflows-new"
              className="!py-0 !pl-[10px] !pr-[12px] h-[30px] !text-[13px] leading-none inline-flex items-center gap-[6px] shrink-0"
            >
              <Plus size={15} strokeWidth={2.25} aria-hidden="true" />
              {t("workflows.new")}
            </Button>
          </div>
          <p className="text-[14px] text-ink-2 mt-1">
            {t("workflows.subtitle")}
          </p>

          {view.hooks_error && (
            <p className="mt-4 rounded-lg px-3 py-2 text-[12.5px] bg-error/10 text-error">
              {t("workflows.hooksBroken", { error: view.hooks_error })}
            </p>
          )}

          <GroupHead>{t("workflows.beforeMeeting")}</GroupHead>
          {beforeHooks.map(hookRow)}
          <Step
            {...rowOf("sokki:reminder")}
            testId="sokki:reminder"
            name={t("workflows.reminder")}
            icon={ICONS["sokki:reminder"]}
            title={t("workflows.reminder")}
            right={
              <>
                <select
                  aria-label={t("meetings.settings.reminderLead")}
                  className="h-6 rounded-md bg-wash text-[12px] px-1.5 cursor-pointer"
                  value={lead}
                  onChange={(e) =>
                    void save({ reminder_lead_s: Number(e.target.value) })
                  }
                >
                  {REMINDER_LEADS.map((s) => (
                    <option key={s} value={s}>
                      {t("meetings.settings.reminderLeadOption", {
                        n: s / 60,
                      })}
                    </option>
                  ))}
                </select>
                <Switch
                  checked={ms.reminders_enabled}
                  onChange={(v) => void save({ reminders_enabled: v })}
                  ariaLabel={t("workflows.reminder")}
                />
              </>
            }
          />

          {(mac || startHooks.length > 0) && (
            <GroupHead>{t("workflows.atStart")}</GroupHead>
          )}
          {mac && (
            <Step
              {...rowOf("sokki:chat_notice")}
              testId="sokki:chat_notice"
              name={t("workflows.chatNotice")}
              icon={ICONS["sokki:chat_notice"]}
              title={t("workflows.chatNotice")}
              right={
                <ChatNoticeChoice
                  mode={ms.chat_notice ?? "never"}
                  onChange={(chat_notice) => void save({ chat_notice })}
                />
              }
            />
          )}
          {startHooks.map(hookRow)}

          <GroupHead>{t("workflows.afterMeeting")}</GroupHead>
          <Step
            {...rowOf("sokki:note_ready")}
            testId="sokki:note_ready"
            name={t("workflows.noteReady")}
            icon={ICONS["sokki:note_ready"]}
            title={t("workflows.noteReady")}
            time={t("workflows.always")}
          />
          <Step
            {...rowOf("sokki:mail_notes")}
            testId="sokki:mail_notes"
            name={t("workflows.mail")}
            icon={ICONS["sokki:mail_notes"]}
            title={t("workflows.mail")}
            right={
              <Switch
                checked={ms.mail_notes_auto}
                onChange={(v) => {
                  void save({ mail_notes_auto: v, mail_notes_auto_set: true });
                  // Turning it on is the moment to ask for the calendar and Mail.
                  if (v) void commands.mailSetup();
                }}
                ariaLabel={t("workflows.mail")}
              />
            }
          />
          {view.slack_available && (
            <Step
              {...rowOf("sokki:slack_huddle")}
              testId="sokki:slack_huddle"
              name={t("workflows.slack")}
              icon={ICONS["sokki:slack_huddle"]}
              title={t("workflows.slack")}
              right={
                view.slack_connected ? (
                  <Switch
                    checked={ms.slack_post_huddles}
                    onChange={(v) => void save({ slack_post_huddles: v })}
                    ariaLabel={t("workflows.slack")}
                  />
                ) : (
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() => void connectSlack()}
                  >
                    {t("workflows.slackConnect")}
                  </Button>
                )
              }
            />
          )}
          <Step
            {...rowOf(TASKS_ID)}
            testId={TASKS_ID}
            name={t("workflows.tasks")}
            icon={ICONS[TASKS_ID]}
            title={t("workflows.tasks")}
            sub={
              !anyAgent
                ? t("workflows.tasksNoAgent")
                : chosenIssue
                  ? t(`workflows.knownIssue.${chosenIssue}`)
                  : undefined
            }
            last={
              <LastRun
                status={view.tasks.last_status}
                at={view.tasks.last_at}
              />
            }
            right={
              <Switch
                checked={view.tasks.on}
                disabled={!anyAgent}
                onChange={(v) => void setTasks(v, view.tasks.agent)}
                ariaLabel={t("workflows.tasks")}
              />
            }
          />
          {meetingHooks.map(hookRow)}

          {dictationHooks.length > 0 && (
            <>
              <GroupHead>{t("workflows.afterDictation")}</GroupHead>
              {dictationHooks.map(hookRow)}
            </>
          )}
          {scheduleHooks.length > 0 && (
            <>
              <GroupHead>{t("workflows.onSchedule")}</GroupHead>
              {scheduleHooks.map(hookRow)}
            </>
          )}
          {otherHooks.length > 0 && (
            <>
              <GroupHead>{t("workflows.other")}</GroupHead>
              {otherHooks.map(hookRow)}
            </>
          )}

          <div className="mt-8 flex flex-col gap-3 text-[12.5px] leading-[18px] text-ink-3">
            <SkillHint />
            <p className="flex gap-2.5">
              <SquareTerminal size={14} className="shrink-0 mt-0.5" />
              <span>
                {t("workflows.fileHint")}{" "}
                <span className="font-mono text-[12px]">{view.hooks_file}</span>
              </span>
            </p>
          </div>
        </div>
      </div>
      {panel?.kind === "chat" && (
        <aside
          className="w-[400px] shrink-0 border-s border-line flex flex-col"
          style={{ background: "var(--vb-sidebar)" }}
          data-testid="workflows-panel"
        >
          <div className="flex items-center gap-2 px-[18px] pt-4 pb-1.5">
            <span className="flex-1 text-[14px] font-semibold">
              {t("workflows.new")}
            </span>
            <button
              type="button"
              aria-label={t("workflows.close")}
              className="size-6 grid place-items-center rounded-md text-ink-3 hover:text-text hover:bg-wash cursor-pointer"
              onClick={close}
            >
              <X size={14} />
            </button>
          </div>
          <ChatPanel
            view={view}
            onDraft={(name) => {
              setDraft(name);
              void load();
            }}
            onChanged={setView}
          />
        </aside>
      )}
      {openId !== null && shown && (
        <WorkflowPanel
          id={openId}
          view={view}
          builtIn={builtIns[openId] ?? null}
          icon={ICONS[openId] ?? <SquareTerminal size={15} />}
          hookWhen={hookWhen}
          hookGroup={hookGroup}
          onClose={close}
          onSetHook={(name, on) => void setHook(name, on)}
          onSetTasks={(on, agent) => void setTasks(on, agent)}
          onRemove={(name) => void removeHook(name)}
          onDraft={(name) => {
            setDraft(name);
            void load();
          }}
          onChanged={setView}
        />
      )}
    </div>
  );
};
