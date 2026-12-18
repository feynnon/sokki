/**
 * Opening one workflow's panel from elsewhere: a failed workflow's notice
 * ("Workflow öffnen", `Fix::OpenWorkflow` in src-tauri/src/fix.rs; Robin
 * 17.12.2026, 3B). App.tsx switches to Workflows and asks here; the page
 * takes the request when it mounts, or at once when it is already open.
 */

export const OPEN_WORKFLOW_EVENT = "sokki-open-workflow";

/** The id of Sokki's own "Aufgaben abarbeiten lassen" on the page, in its
 * chat and in a failed run's notice: its hook's name (`TASKS_HOOK`), so an
 * own hook can't take it (a hook named "tasks" once opened Sokki's). */
export const TASKS_ID = "sokki-tasks";

let requested: string | null = null;

/** Asks Workflows to open workflow `id` ([`TASKS_ID`] or an own hook's
 * name). */
export function requestWorkflow(id: string) {
  requested = id;
  window.dispatchEvent(new CustomEvent(OPEN_WORKFLOW_EVENT));
}

/** The workflow asked for, once. */
export function takeRequestedWorkflow(): string | null {
  const id = requested;
  requested = null;
  return id;
}
