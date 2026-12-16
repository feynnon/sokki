import { commands, type MeetingSettings } from "@/bindings";

/** Writes only `patch` into the meeting settings: the rest is read at the
 * moment of writing, never taken from an object captured earlier. A notice's
 * button can run minutes later, after Einstellungen, `sokki config` or the
 * config file changed other keys (second review, 16.12.2026). Rejects when
 * the settings can't be read or written, so the caller can say so. */
// One write at a time, so two patches never read the same old object.
let chain: Promise<unknown> = Promise.resolve();

export function patchMeetings(patch: Partial<MeetingSettings>): Promise<void> {
  const run = chain.then(async () => {
    const now = await commands.getAppSettings();
    if (now.status !== "ok") throw new Error(now.error);
    if (!now.data.meetings) throw new Error("no meeting settings");
    const set = await commands.setMeetingSettings({
      ...now.data.meetings,
      ...patch,
    });
    if (set.status !== "ok") throw new Error(set.error);
  });
  chain = run.catch(() => undefined);
  return run;
}

const OPENED_KEY = "sokki.tasks.openedDay";

/** "tasks_opened" once a day, so the usage numbers count people, not
 * visits. */
export function countOpenedOncePerDay(): void {
  // The person's local day, not UTC.
  const now = new Date();
  const day = `${now.getFullYear()}-${now.getMonth() + 1}-${now.getDate()}`;
  try {
    if (localStorage.getItem(OPENED_KEY) === day) return;
    localStorage.setItem(OPENED_KEY, day);
  } catch {
    // No storage: count it.
  }
  void commands.tasksCount("opened");
}
