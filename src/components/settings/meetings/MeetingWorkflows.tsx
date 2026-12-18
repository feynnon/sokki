import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { ArrowUpRight, Sparkles } from "lucide-react";
import { platform } from "@tauri-apps/plugin-os";
import { commands, type MeetingRun } from "@/bindings";
import { notify } from "@/stores/noticeStore";

/** What "Aufgaben abarbeiten lassen" did for meeting `id`; null: nothing
 * ran for it (then the note has no bar). Asked again every few seconds
 * and when the window comes back, like the Workflows page: a run that
 * finishes while the note is open, or work settled on the Aufgaben page,
 * shows without leaving the note (second review 17.12.2026). */
export function useMeetingRun(id: string): MeetingRun | null {
  const [run, setRun] = useState<MeetingRun | null>(null);
  const latest = useRef<MeetingRun | null>(null);
  useEffect(() => {
    let live = true;
    latest.current = null;
    setRun(null);
    // Answers can overlap (the timer, the window coming back): only the
    // newest question's answer counts.
    let seq = 0;
    const load = () => {
      const n = ++seq;
      return commands
        .workflowsMeeting(id)
        .then((r) => {
          if (n !== seq) return;
          // The same answer again draws nothing.
          if (
            live &&
            r.status === "ok" &&
            JSON.stringify(r.data) !== JSON.stringify(latest.current)
          ) {
            latest.current = r.data;
            setRun(r.data);
          }
        })
        .catch(() => {});
    };
    void load();
    // Every 4 s while work waits (it may be settled elsewhere), else every
    // 30 s (a run that finishes, or another one); not while Sokki's window
    // is hidden: the window coming back asks.
    let asked = Date.now();
    const every = window.setInterval(() => {
      const waits = !!latest.current?.items.some((i) => i.status === "waiting");
      const due = waits || Date.now() - asked >= 30000;
      if (due && !document.hidden) {
        asked = Date.now();
        void load();
      }
    }, 4000);
    window.addEventListener("focus", load);
    return () => {
      live = false;
      window.clearInterval(every);
      window.removeEventListener("focus", load);
    };
  }, [id]);
  return run;
}

/** "Weiter in …": opens the agent's session for meeting `meetingId` in the
 * person's own agent app or T3 Code (`meetings.tasks_continue_in`). Sokki
 * is only the gateway (Robin 2026-12-14). Returns the click and whether it
 * is opening. */
export function useContinue(
  meetingId: string,
  app: string | null,
): [() => void, boolean] {
  const { t } = useTranslation();
  const [opening, setOpening] = useState(false);
  const open = () => {
    setOpening(true);
    commands
      .workflowsContinue(meetingId)
      .then((r) => {
        if (r.status === "error")
          notify({
            title: t("meetings.workflows.continueFailed", { app: app ?? "" }),
            detail: r.error,
          });
      })
      .catch(() => {})
      // Starting a T3 thread takes a moment; the button says so until then.
      .finally(() => setOpening(false));
  };
  return [open, opening];
}

/** The one button that continues a meeting's prepared work. */
export const ContinueButton: React.FC<{
  meetingId: string;
  app: string;
  className?: string;
}> = ({ meetingId, app, className = "" }) => {
  const { t } = useTranslation();
  const [open, opening] = useContinue(meetingId, app);
  return (
    <button
      type="button"
      onClick={open}
      disabled={opening}
      data-continue
      className={`h-7 px-3 rounded-lg text-[13px] font-medium text-white bg-background-ui hover:bg-background-ui-hover disabled:opacity-70 cursor-pointer inline-flex items-center gap-1.5 shrink-0 whitespace-nowrap focus:outline-none focus-visible:ring-2 focus-visible:ring-logo-primary ${className}`}
    >
      {opening
        ? t("meetings.workflows.opening")
        : t("meetings.workflows.continueIn", { app })}
      <ArrowUpRight width={14} height={14} aria-hidden="true" />
    </button>
  );
};

/**
 * The slim bar on top of a meeting's note (Robin 17.12.2026, 4A; it
 * replaces the note's "Workflows" tab): what the person's agent prepared
 * after this meeting, and one button that continues all of it in their own
 * agent app. One agent session works through all of a meeting's tasks, so
 * the button belongs to the meeting. It is also how prepared work stays
 * reachable with the Aufgaben page switched off (`meetings.tasks_page`).
 */
export const MeetingWorkflows: React.FC<{
  meetingId: string;
  run: MeetingRun;
}> = ({ meetingId, run }) => {
  const { t } = useTranslation();
  // What still waits; once all of it is done, everything it prepared.
  const waiting = run.items.filter((i) => i.status === "waiting");
  const shown = waiting.length ? waiting : run.items;
  return (
    <div
      className="flex items-center gap-3 rounded-xl border border-logo-primary/40 bg-logo-primary/10 ps-3.5 pe-2.5 py-2"
      data-meeting-workflows
    >
      <Sparkles
        width={15}
        height={15}
        className="text-logo-primary shrink-0"
        aria-hidden="true"
      />
      <div className="flex-1 min-w-0">
        <div className="text-[13px] font-semibold truncate">
          {t("tasks.preparedBy", {
            agent: run.agent,
            count: shown.length,
          })}
        </div>
        {shown.length > 0 && (
          <div className="text-[12px] text-ink-2 truncate" data-run-items>
            {shown.map((i) => i.title).join(" · ")}
          </div>
        )}
      </div>
      {run.continue_in ? (
        <ContinueButton meetingId={meetingId} app={run.continue_in} />
      ) : (
        // Continuing is macOS only (commands/workflows.rs `continue_of`):
        // elsewhere nothing is gone, so nothing says so.
        platform() === "macos" && (
          <span
            className="text-[12px] text-ink-3 shrink-0"
            data-continue-missing
          >
            {t("meetings.workflows.cantContinue")}
          </span>
        )
      )}
    </div>
  );
};
