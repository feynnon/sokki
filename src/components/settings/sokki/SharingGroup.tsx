import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands, type CommunityTotal, type VoiceDataStats } from "@/bindings";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import { DataChoices } from "./DataChoices";
import { duration } from "./DataGroup";

/** Where "Change" on Your data lands: the id of this group's wrapper. */
export const SHARING_ANCHOR = "sokki-sharing";

/** Settings' first group: the sharing choices, how much this Mac has
 * shared, and how many people share. */
export const SharingGroup: React.FC = () => {
  const { t, i18n } = useTranslation();
  const [stats, setStats] = useState<VoiceDataStats | null>(null);
  const [community, setCommunity] = useState<CommunityTotal | null>(null);

  const load = useCallback(async () => {
    const r = await commands.voiceDataStats();
    if (r.status === "ok") setStats(r.data);
  }, []);

  useEffect(() => {
    void load();
    void commands.voiceDataCommunity().then((c) => {
      if (c.status === "ok") setCommunity(c.data);
    });
  }, [load]);

  // Uploads run in the background; while sharing is on, "Shared so far"
  // follows them.
  const sharing =
    (stats?.support || stats?.texts || stats?.dictation_audio) ?? false;
  useEffect(() => {
    if (!sharing) return;
    const timer = window.setInterval(() => void load(), 5000);
    return () => window.clearInterval(timer);
  }, [sharing, load]);

  if (!stats) return null;
  const typosShared =
    stats.typos && stats.typos_sent > 0
      ? t("sokki.voice.typosShared", { count: stats.typos_sent })
      : null;
  // Shown while sharing, once anything was shared.
  const shared =
    (stats.support || stats.texts || stats.dictation_audio) &&
    stats.donated_clips > 0
      ? t("sokki.voice.donated", {
          duration: duration(stats.donated_seconds),
        })
      : null;
  // The counter reports only 1000, 10000, …; 0 below 1000.
  const people =
    community && community.donors >= 1000
      ? t("sokki.settings.sharers", {
          people: community.donors.toLocaleString(i18n.language),
        })
      : null;

  return (
    <div id={SHARING_ANCHOR} className="scroll-mt-6">
      <SettingsGroup title={t("sokki.settings.sharing")}>
        <DataChoices
          value={{
            errors: stats.errors,
            improve: stats.improve,
            buyers: stats.buyers,
            support: stats.support,
            texts: stats.texts,
            dictation_audio: stats.dictation_audio,
            typos: stats.typos,
          }}
          onChange={(key, on) => {
            // Shown at once; saved in the background.
            setStats((s) => (s ? { ...s, [key]: on } : s));
            void commands.voiceDataSetChoice(key, on).then(() => load());
          }}
          variant="switch"
        />
        {(shared || people || typosShared) && (
          <p className="px-4 py-3 text-[12.5px] leading-[18px] text-ink-3">
            {[people, shared, typosShared].filter(Boolean).join(" ")}
          </p>
        )}
      </SettingsGroup>
    </div>
  );
};
