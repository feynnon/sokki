import type { ProfileKind } from "@/bindings";

/** What the Coach page should show when it opens: one of your pages ("Wer
 * du bist", "Diese Woche"; none named: the one open last). */
export type CoachTarget = { kind: "profile"; page?: ProfileKind };

/** The page of yours open last, so the way back from the settings lands
 * on it. */
let lastPage: ProfileKind = "who";

export function rememberProfilePage(page: ProfileKind) {
  lastPage = page;
}

export function lastProfilePage(): ProfileKind {
  return lastPage;
}

/** What another page asked to show (the way back from the settings). */
let pending: CoachTarget | null = null;

/** The target asked for, without taking it (a state initializer may run
 * twice in development). */
export function peekCoachTarget(): CoachTarget | null {
  return pending;
}

/** The target asked for, once. */
export function takeCoachTarget(): CoachTarget | null {
  const p = pending;
  pending = null;
  return p;
}

/** Opens the Coach at one of its pages. */
export function openCoach(target: CoachTarget) {
  pending = target;
  window.dispatchEvent(
    new CustomEvent("sokki-open-section", { detail: "coach" }),
  );
  window.dispatchEvent(new CustomEvent("sokki-coach-open"));
}
