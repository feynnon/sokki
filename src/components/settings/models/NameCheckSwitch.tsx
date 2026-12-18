import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type MeetingSettings } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { Switch } from "@/components/ui/Switch";

/** The CLIs that can look names up on the web while they summarise
 * (`meeting_core::name_check`): Claude Code and Codex. */
export const NAME_CHECK_CLIS = ["claude_cli", "codex_cli"];

/** "Namen im Web prüfen" under Claude Code or Codex in Modelle ›
 * Sprachmodell: on by default; says what goes to the vendor's web search
 * and that people's names never do. */
export const NameCheckSwitch: React.FC<{ name: string; vendor: string }> = ({
  name,
  vendor,
}) => {
  const { t } = useTranslation();
  const { settings, refreshSettings } = useSettings();
  // The switch moves at once; the setting is saved after, and the switch
  // goes back if that fails.
  const [shown, setShown] = useState<boolean | null>(null);
  const m = settings?.meetings as MeetingSettings | undefined;
  if (!m) return null;
  const set = async (v: boolean) => {
    setShown(v);
    const r = await commands
      .setMeetingSettings({ ...m, name_check: v })
      .catch(() => null);
    if (!r || r.status !== "ok") {
      setShown(null);
      return;
    }
    await refreshSettings();
    setShown(null);
  };
  return (
    <div
      className="flex items-start gap-3 border-t border-line pt-[10px]"
      data-name-check-switch
    >
      <div className="flex-1">
        <div id="name-check-label" className="text-text">
          {t("meetings.lm.nameCheck.title")}
        </div>
        <p className="m-0 mt-[3px] text-ink-3 leading-[1.5]">
          {t("meetings.lm.nameCheck.description", { name, vendor })}
        </p>
      </div>
      <div className="shrink-0 pt-0.5">
        <Switch
          checked={shown ?? m.name_check}
          onChange={(v) => void set(v)}
          ariaLabelledBy="name-check-label"
        />
      </div>
    </div>
  );
};
