import { useCallback, useEffect, useState } from "react";
import type { TFunction } from "i18next";
import { commands, type AiProgram, type AiPrograms } from "@/bindings";
import { useNoticeStore } from "@/stores/noticeStore";

const NONE: AiPrograms = { programs: [], reopen_claude: false };

/** The AI programs Sokki can connect (`sokki mcp`), as their own settings
 * say right now. `null` until the first look. */
export function useAiPrograms() {
  const [view, setView] = useState<AiPrograms | null>(null);
  const load = useCallback(async () => {
    try {
      const r = await commands.aiPrograms();
      setView(r.status === "ok" ? r.data : NONE);
    } catch {
      setView(NONE);
    }
  }, []);
  useEffect(() => {
    void load();
  }, [load]);
  return { view, load };
}

/** Connecting makes sense: it's there, and Sokki may write its settings. */
export const canConnect = (p: AiProgram) =>
  p.installed && (p.state === "off" || p.state === "outdated");

/** Who gets what a program reads. */
export const providerOf = (p: AiProgram, t: TFunction) =>
  p.id === "codex"
    ? "OpenAI"
    : p.id === "cursor"
      ? t("aiPrograms.cursorProvider")
      : "Anthropic";

/** Connects or disconnects; a failure shows as a notice, also when the
 * screen that asked is long gone. Resolves once the settings are written. */
export async function setAiPrograms(
  programs: AiProgram[],
  on: boolean,
  t: TFunction,
) {
  if (!programs.length) return;
  const names = programs.map((p) => p.name).join(", ");
  let why: string | null = null;
  try {
    const r = await commands.aiProgramsSet(
      programs.map((p) => p.id),
      on,
    );
    if (r.status === "error") why = r.error;
  } catch (e) {
    why = String(e);
  }
  if (why === null) return;
  useNoticeStore.getState().notify({
    title: t(on ? "aiPrograms.connectFailed" : "aiPrograms.disconnectFailed", {
      names,
    }),
    detail: why,
    key: `ai-programs:${names}`,
  });
}
