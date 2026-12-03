/** A group of the Einstellungen page another page opens (the coach's gear):
 * the page scrolls to it, lets it glow once and keeps a bar back to where
 * the person came from ("Coach › Einstellungen"). */
export type SettingsFocus = { group: "coach"; from: "coach" };

let pending: SettingsFocus | null = null;

/** The group asked for, once. */
export function takeSettingsFocus(): SettingsFocus | null {
  const p = pending;
  pending = null;
  return p;
}

/** The group asked for, without taking it (a state initializer may run
 * twice in development). */
export function peekSettingsFocus(): SettingsFocus | null {
  return pending;
}

/** Opens Einstellungen at a group. */
export function openSettingsAt(focus: SettingsFocus) {
  pending = focus;
  window.dispatchEvent(
    new CustomEvent("sokki-open-section", { detail: "settings" }),
  );
  window.dispatchEvent(new CustomEvent("sokki-settings-focus"));
}

/** The element id of each group a page can open. */
export const SETTINGS_ANCHOR = { coach: "sokki-settings-coach" } as const;
