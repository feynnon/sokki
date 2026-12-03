import React, { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { X } from "lucide-react";
import { commands } from "@/bindings";
import { SokkiMark } from "@/components/icons/SokkiLogo";
import { SharedSheet } from "@/components/settings/sokki/DataChoices";
import { useMeetingStore } from "@/stores/meetingStore";
import { useNoticeStore } from "@/stores/noticeStore";
import { useCardStore } from "@/stores/cardStore";

/**
 * "Sokki besser machen?": asks someone with both report choices off
 * whether to turn them on, right after a meeting or dictation finished.
 * When it's due is Rust's call (`optin.rs`: at most two asks, six months
 * apart, never in the first week, never while something records). Never on
 * the first start, never together with another card, message or notice.
 *
 * "Ja" is the blue, wider button; "Nein" a real button of the same height
 * and type with readable text (Robin 3 Dec 2026, version A4). A greyed-out
 * or smaller "Nein" would not count as an equal choice (DSK OH Digitale
 * Dienste Rz. 131, 135; docs/research/optin-nudge-2026-12.md).
 * "Nein", the X or no answer change nothing and stay on this Mac.
 */
export const OptinCard: React.FC<{ firstStart: boolean }> = ({
  firstStart,
}) => {
  const { t } = useTranslation();
  const [due, setDue] = useState(false);
  const [sheet, setSheet] = useState(false);
  const counted = useRef(false);
  const recording = useMeetingStore((s) => s.recording);
  const notices = useNoticeStore((s) => s.toasts.length > 0 || s.panelOpen);
  const others = useCardStore((s) => s.shown.some((n) => n !== "optin"));
  const setShown = useCardStore((s) => s.setShown);

  const load = useCallback(async () => {
    if (await commands.optinDue()) setDue(true);
  }, []);

  useEffect(() => {
    if (firstStart) return;
    // Sent right after a meeting or dictation finished, when it's due.
    const off = listen("sokki-optin-ask", () => void load());
    return () => {
      off.then((fn) => fn());
    };
  }, [firstStart, load]);

  const visible = due && !firstStart && !recording && !notices && !others;

  useEffect(() => {
    setShown("optin", visible);
    if (!visible || counted.current) return;
    // Counted once it is on screen: one of the at most two asks.
    counted.current = true;
    void commands.optinShown();
  }, [visible, setShown]);

  if (!visible)
    return <SharedSheet open={sheet} onClose={() => setSheet(false)} />;

  const answer = (yes: boolean) => {
    setDue(false);
    setShown("optin", false);
    void commands.optinAnswer(yes);
  };

  return (
    <>
      <section
        aria-labelledby="sokki-optin-title"
        className="fixed bottom-16 end-6 z-40 w-[360px] max-w-[calc(100vw-48px)] rounded-[12px] border border-line ps-4 pe-4 pt-3.5 pb-3 shadow-[0_16px_40px_rgba(0,0,0,0.35)] motion-safe:animate-rise"
        style={{ background: "var(--vb-card)" }}
      >
        <button
          type="button"
          onClick={() => answer(false)}
          aria-label={t("sokki.optin.close")}
          className="absolute -top-2.5 -end-2.5 flex h-6 w-6 cursor-pointer items-center justify-center rounded-full border border-line-strong text-ink-2 transition-colors hover:text-text focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
          style={{ background: "var(--vb-card)" }}
        >
          <X width={12} height={12} strokeWidth={2.25} />
        </button>
        <h2
          id="sokki-optin-title"
          className="flex items-center gap-2 text-[17px] leading-[1.3] font-semibold"
        >
          <SokkiMark size={19} className="shrink-0" />
          {t("sokki.optin.title")}
        </h2>
        <p className="mt-1 text-[13.5px] leading-[22px] text-text/85">
          {t("sokki.optin.body")}{" "}
          <button
            type="button"
            onClick={() => setSheet(true)}
            className="cursor-pointer text-accent-ink hover:underline focus:outline-none focus-visible:underline"
          >
            {t("sokki.optin.link")}
          </button>
        </p>
        {/* Robin 3.12.: A3's look, but "Nein" stays a real, readable button
            of the same height and type; only "Ja" is wider and blue. */}
        <div className="mt-3 grid grid-cols-[1fr_1.7fr] gap-2">
          <button
            type="button"
            onClick={() => answer(false)}
            className="h-9 rounded-[10px] border border-line-strong text-[14px] font-medium text-text hover:bg-wash cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-logo-primary"
          >
            {t("sokki.optin.no")}
          </button>
          <button
            type="button"
            onClick={() => answer(true)}
            className="h-9 rounded-[10px] bg-background-ui text-[14px] font-semibold text-white hover:bg-background-ui-hover cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-logo-primary"
          >
            {t("sokki.optin.yes")}
          </button>
        </div>
      </section>
      <SharedSheet open={sheet} onClose={() => setSheet(false)} />
    </>
  );
};
