import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { FolderOpen, Trash2 } from "lucide-react";
import { commands, events, type VoiceDataStats } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { SettingsGroup } from "@/components/ui/SettingsGroup";

/** "3 h 12 min", "12 min", "45 s". */
export function duration(seconds: number): string {
  if (seconds < 60) return `${Math.round(seconds)} s`;
  const m = Math.round(seconds / 60);
  if (m < 60) return `${m} min`;
  const h = Math.floor(m / 60);
  return `${h} h ${String(m % 60).padStart(2, "0")} min`;
}

/** "2,4 GB", "380 MB" in the page's language. */
export function sizeText(bytes: number, locale: string): string {
  if (bytes < 1e9)
    return `${Math.max(1, Math.round(bytes / 1e6)).toLocaleString(locale)} MB`;
  return `${(bytes / 1e9).toLocaleString(locale, { maximumFractionDigits: 1 })} GB`;
}

type Asking = "recordings" | "shared" | null;

/** Settings › Deine Daten: the user's own recordings on this Mac (show the
 * folder, delete them) and "Geteiltes löschen". Was the "Deine Daten" page
 * until its sidebar entry went (Leiste A, Robin 2026-12-07: "your data: can
 * be removed entirely"); these buttons are the part nothing else has. */
export const DataGroup: React.FC = () => {
  const { t, i18n } = useTranslation();
  const [stats, setStats] = useState<VoiceDataStats | null>(null);
  const [asking, setAsking] = useState<Asking>(null);
  const [status, setStatus] = useState<string | null>(null);

  const load = useCallback(async () => {
    const r = await commands.voiceDataStats();
    if (r.status === "ok") setStats(r.data);
  }, []);

  useEffect(() => {
    void load();
    // A processed meeting may have added recordings.
    const unlisten = events.meetingChanged.listen(() => void load());
    return () => {
      void unlisten.then((fn) => fn());
    };
  }, [load]);

  if (!stats) return null;

  const forget = async () => {
    const r = await commands.voiceDataForget();
    setAsking(null);
    // The counter deletes within its daily limit; a large share finishes
    // over the next days on its own.
    setStatus(
      r.status !== "ok"
        ? t("sokki.voice.failed")
        : r.data
          ? t("sokki.voice.deleteSharedPending")
          : t("sokki.voice.deleteSharedDone"),
    );
    void load();
  };

  return (
    <SettingsGroup title={t("sokki.voice.title")} anchor="sokki-settings-data">
      <div className="px-4 py-3 flex flex-col gap-3">
        <p className="text-[13px] text-ink-2">
          {stats.clips > 0
            ? t("sokki.voice.onThisMac", {
                duration: duration(stats.total_seconds),
                size: sizeText(stats.bytes, i18n.language),
              })
            : t("sokki.voice.intro")}
        </p>
        <div className="flex flex-wrap items-center gap-2">
          {asking ? (
            <>
              <span className="text-small text-ink-2">
                {asking === "recordings"
                  ? t("sokki.voice.deleteRecordingsAsk", {
                      duration: duration(stats.total_seconds),
                    })
                  : t("sokki.voice.deleteSharedAsk")}
              </span>
              <Button
                size="sm"
                variant="secondary"
                onClick={() => setAsking(null)}
              >
                {t("sokki.voice.cancel")}
              </Button>
              <Button
                size="sm"
                variant="danger"
                onClick={() =>
                  asking === "recordings"
                    ? void commands.voiceDataDelete().then(() => {
                        setAsking(null);
                        void load();
                      })
                    : void forget()
                }
              >
                {t("sokki.voice.delete")}
              </Button>
            </>
          ) : (
            <>
              <Button
                variant="secondary"
                size="sm"
                className="inline-flex items-center gap-1.5"
                onClick={() => void commands.voiceDataOpenFolder()}
              >
                <FolderOpen width={14} height={14} />
                {t("sokki.voice.showFolder")}
              </Button>
              {stats.clips > 0 && (
                <Button
                  variant="danger-ghost"
                  size="sm"
                  className="inline-flex items-center gap-1.5"
                  onClick={() => {
                    setStatus(null);
                    setAsking("recordings");
                  }}
                >
                  <Trash2 width={14} height={14} />
                  {t("sokki.voice.deleteRecordings")}
                </Button>
              )}
              {stats.shared && (
                <Button
                  variant="danger-ghost"
                  size="sm"
                  className="inline-flex items-center gap-1.5"
                  onClick={() => {
                    setStatus(null);
                    setAsking("shared");
                  }}
                >
                  <Trash2 width={14} height={14} />
                  {t("sokki.voice.deleteShared")}
                </Button>
              )}
            </>
          )}
          {status && (
            <span className="text-small text-ink-2" role="status">
              {status}
            </span>
          )}
        </div>
      </div>
    </SettingsGroup>
  );
};
