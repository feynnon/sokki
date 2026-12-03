import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";
import { commands } from "@/bindings";
import { NoticeBadgeIcon } from "@/components/icons/NoticeBadgeIcon";
import { useCardStore } from "@/stores/cardStore";

/**
 * "Sokki quit unexpectedly. Send the crash report?": once per crash, at
 * the next start, for someone with "Send error reports" off (with it on,
 * the daily report carries the crash). "Send" sends that one report under
 * a fresh random id: consent for this case only (Robin 3 Dec 2026, as
 * Audacity does). "Don't send" or the X send nothing, and nothing about
 * the answer leaves the Mac.
 */
export const CrashCard: React.FC<{ firstStart: boolean }> = ({
  firstStart,
}) => {
  const { t } = useTranslation();
  const [offered, setOffered] = useState(false);
  const setShown = useCardStore((s) => s.setShown);

  useEffect(() => {
    if (firstStart) return;
    void commands.crashReportOffer().then((yes) => setOffered(yes));
  }, [firstStart]);

  useEffect(() => {
    setShown("crash", offered);
  }, [offered, setShown]);

  if (!offered) return null;

  const close = (send: boolean) => {
    setOffered(false);
    if (send) void commands.sendErrorReport("crash", null);
  };

  return (
    <section
      aria-labelledby="sokki-crash-title"
      className="fixed bottom-16 end-6 z-40 w-[360px] max-w-[calc(100vw-48px)] rounded-[12px] border border-line ps-4 pe-4 pt-3.5 pb-3 shadow-[0_16px_40px_rgba(0,0,0,0.35)] motion-safe:animate-rise"
      style={{ background: "var(--vb-card)" }}
    >
      <button
        type="button"
        onClick={() => close(false)}
        aria-label={t("sokki.crash.close")}
        className="absolute -top-2.5 -end-2.5 flex h-6 w-6 cursor-pointer items-center justify-center rounded-full border border-line-strong text-ink-2 transition-colors hover:text-text focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
        style={{ background: "var(--vb-card)" }}
      >
        <X width={12} height={12} strokeWidth={2.25} />
      </button>
      <h2
        id="sokki-crash-title"
        className="flex items-center gap-2 text-[15px] leading-[1.3] font-semibold"
      >
        <NoticeBadgeIcon className="h-4 w-4 shrink-0 text-warning" />
        {t("sokki.crash.title")}
      </h2>
      <p className="mt-1 text-[13.5px] text-ink-2">{t("sokki.crash.body")}</p>
      <div className="mt-3 grid grid-cols-2 gap-2">
        <button
          type="button"
          onClick={() => close(false)}
          className="h-8 rounded-[10px] border border-line-strong text-[13px] font-medium text-text hover:bg-wash cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-logo-primary"
        >
          {t("sokki.crash.dontSend")}
        </button>
        <button
          type="button"
          onClick={() => close(true)}
          className="h-8 rounded-[10px] bg-background-ui text-[13px] font-medium text-white hover:bg-background-ui-hover cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-logo-primary"
        >
          {t("sokki.crash.send")}
        </button>
      </div>
    </section>
  );
};
