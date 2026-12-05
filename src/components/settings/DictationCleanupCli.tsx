import React from "react";
import { useTranslation } from "react-i18next";
import { SettingContainer } from "../ui/SettingContainer";
import { Switch } from "../ui/Switch";
import { useSettings } from "../../hooks/useSettings";
import { useFoundClis } from "./models/CliModels";
import { useNoBuiltinModel } from "../../hooks/useSummaryModel";

interface DictationCleanupCliProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

/** Cleans dictations with the person's own Claude Code instead of the
 * built-in model (`dictation_cleanup_cli`, Robin 3.12.2026: "aufbereiten
 * möglich wenn man CLI hinterlegt"). Shown only while the cleanup is on and
 * Claude Code is on this Mac, signed in. */
export const DictationCleanupCli: React.FC<DictationCleanupCliProps> =
  React.memo(({ descriptionMode = "inline", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();
    const { found } = useFoundClis();
    // No built-in model (Intel Macs): nothing cleans when Claude fails.
    const none = useNoBuiltinModel() === true;
    const cleanup = getSetting("dictation_cleanup_enabled") ?? true;
    const enabled = getSetting("dictation_cleanup_cli") ?? false;
    const claude = found?.find((c) => c.provider === "claude_cli");
    // Signed out: offered again once signed in (Modelle › Sprachmodell
    // shows the sign-in). Kept while on, so it can be turned off.
    if (!cleanup || !claude || (claude.logged_in === false && !enabled)) {
      return null;
    }
    const label = t("sokki.settings.cleanupClaude");
    return (
      <SettingContainer
        title={label}
        description={t(
          none
            ? "sokki.settings.cleanupClaudeDescriptionNone"
            : "sokki.settings.cleanupClaudeDescription",
        )}
        descriptionMode={descriptionMode}
        grouped={grouped}
      >
        <Switch
          checked={enabled}
          onChange={(next) => updateSetting("dictation_cleanup_cli", next)}
          disabled={isUpdating("dictation_cleanup_cli")}
          ariaLabel={label}
        />
      </SettingContainer>
    );
  });
