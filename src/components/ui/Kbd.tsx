import React from "react";
import { useOsType } from "@/hooks/useOsType";

/**
 * A key or shortcut as a small chip: "↵", "esc", "⌥M", "Ctrl K". The one
 * way Sokki shows a shortcut (docs/design/shortcuts.md). `onFill`: inside a
 * filled (primary) button.
 */
export const Kbd: React.FC<{ children: React.ReactNode; onFill?: boolean }> = ({
  children,
  onFill = false,
}) => (
  <kbd
    className={`inline-flex items-center justify-center h-[18px] min-w-[18px] px-1 rounded-[4px] font-sans text-[11px] font-medium leading-none whitespace-nowrap ${onFill ? "bg-black/20 text-white" : "border border-line-strong text-ink-2"}`}
  >
    {children}
  </kbd>
);

/** Return and Escape as the platform prints them: "↩" and "esc" on a Mac,
 * "Enter" and "Esc" on Linux (GNOME HIG, Omarchy's Super+K list). */
export const useKeyNames = () => {
  const mac = useOsType() === "macos";
  return {
    enter: mac ? "↩\uFE0E" : "Enter",
    esc: mac ? "esc" : "Esc",
    backspace: mac ? "⌫" : "Backspace",
    undo: mac ? "⌘Z" : "Ctrl Z",
  };
};
