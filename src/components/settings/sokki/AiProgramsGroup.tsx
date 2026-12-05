import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Lock } from "lucide-react";
import { commands, type AiProgram } from "@/bindings";
import { setAiPrograms, useAiPrograms } from "@/hooks/useAiPrograms";
import { useNoticeStore } from "@/stores/noticeStore";
import { Button } from "@/components/ui/Button";
import { SettingContainer } from "@/components/ui/SettingContainer";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import { Switch } from "@/components/ui/Switch";

/** Settings › AI programs (design A, Robin 5 Dec 2026): one switch per
 * program that `sokki mcp` can connect. A switch shows what the program's
 * own settings say; turning it writes them. */
export const AiProgramsGroup: React.FC = () => {
  const { t } = useTranslation();
  const { view, load } = useAiPrograms();
  // A switch moves at the click; the settings are written behind it.
  const [moving, setMoving] = useState<Record<string, boolean>>({});
  const [reopening, setReopening] = useState(false);

  // Changed meanwhile in a terminal, or a program installed.
  useEffect(() => {
    const again = () => void load();
    window.addEventListener("focus", again);
    return () => window.removeEventListener("focus", again);
  }, [load]);

  if (!view?.programs.length) return null;

  const set = async (p: AiProgram, on: boolean) => {
    setMoving((m) => ({ ...m, [p.id]: on }));
    await setAiPrograms([p], on, t);
    await load();
    setMoving(({ [p.id]: _, ...rest }) => rest);
  };

  const reopen = async () => {
    setReopening(true);
    const r = await commands.aiProgramsReopenClaude();
    if (r.status === "error")
      useNoticeStore.getState().notify({
        title: t("aiPrograms.reopenFailed"),
        detail: r.error,
      });
    await load();
    setReopening(false);
  };

  const row = (p: AiProgram) => {
    const busy = p.id in moving;
    const on = busy
      ? moving[p.id]
      : p.state === "connected" || p.state === "outdated";
    const blocked =
      !p.installed || p.state === "taken" || p.state === "unreadable";
    const waits =
      p.id === "claude-desktop" && !busy && !blocked && view.reopen_claude;
    const line = !p.installed
      ? t("aiPrograms.notHere")
      : p.state === "taken"
        ? t("aiPrograms.taken")
        : p.state === "unreadable"
          ? t("aiPrograms.unreadable")
          : waits
            ? t(on ? "aiPrograms.onReopen" : "aiPrograms.offReopen")
            : !busy && p.state === "outdated"
              ? t("aiPrograms.outdated")
              : t(`aiPrograms.${on ? "on" : "off"}.${p.id}`);
    return (
      <SettingContainer
        key={p.id}
        title={p.name}
        description={line}
        descriptionMode="inline"
        grouped
      >
        <div className="flex items-center gap-3">
          {waits && (
            <Button
              size="sm"
              variant="secondary"
              className="whitespace-nowrap"
              disabled={reopening}
              onClick={() => void reopen()}
            >
              {t("aiPrograms.reopen")}
            </Button>
          )}
          {!busy && p.state === "outdated" && (
            <Button
              size="sm"
              variant="secondary"
              className="whitespace-nowrap"
              onClick={() => void set(p, true)}
            >
              {t("aiPrograms.reconnect")}
            </Button>
          )}
          <Switch
            checked={on && !blocked}
            disabled={blocked || busy}
            ariaLabel={p.name}
            onChange={(checked) => void set(p, checked)}
          />
        </div>
      </SettingContainer>
    );
  };

  return (
    <SettingsGroup
      title={t("aiPrograms.title")}
      description={t("aiPrograms.description")}
      anchor="ai-programs"
    >
      {view.programs.map(row)}
      <p className="flex gap-2 px-4 py-3 text-[12.5px] leading-[18px] text-ink-2">
        <Lock
          width={14}
          height={14}
          aria-hidden="true"
          className="mt-0.5 shrink-0"
        />
        <span>{t("aiPrograms.leaves")}</span>
      </p>
    </SettingsGroup>
  );
};
