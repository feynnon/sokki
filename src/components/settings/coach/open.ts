/** What the Coach page should show when it opens: your profile, a pattern
 * of yours, or you and one person. */
export type CoachTarget =
  | { kind: "profile" }
  | { kind: "pattern"; code: string }
  | { kind: "person"; id: string };

/** What another page asked to show (a margin note's link). */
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

/** Opens the Coach at a pattern or a person. */
export function openCoach(target: CoachTarget) {
  pending = target;
  window.dispatchEvent(
    new CustomEvent("sokki-open-section", { detail: "coach" }),
  );
  window.dispatchEvent(new CustomEvent("sokki-coach-open"));
}
