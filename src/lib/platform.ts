/**
 * Meetings (recording calls, their notes, Verlauf, people, the coach) run
 * on macOS and Windows. The Linux window has none: on Omarchy meetings are
 * recorded by `crates/sokki`, not by this app (ARCHITECTURE.md, Platforms).
 */
export const hasMeetings = (os: string): boolean =>
  os === "macos" || os === "windows";
