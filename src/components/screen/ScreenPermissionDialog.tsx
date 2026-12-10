import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { Monitor } from "lucide-react";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { Spinner } from "@/components/ui/Spinner";
import { useCardStore } from "@/stores/cardStore";

/** How often the dialog checks whether macOS allowed it, while it waits. */
const CHECK_MS = 1000;
/**
 * After "Erlauben", how long until the dialog says what to do when Sokki
 * isn't in System Settings' list (8.12.2026: on Robin's Mac macOS filed
 * the request under an old bundle id, so the list had no switch for Sokki).
 */
const NOT_LISTED_AFTER_MS = 4000;

/**
 * "Bildschirmaufnahme erlauben" (video::ask_for_permission; Robin's pick B,
 * 8.12.2026: "So Setup-Geschichten finde ich besser, wenn Sokki in den
 * Vordergrund kommt mit der Meldung"). Sokki brings its window forward
 * with this dialog once at a launch while Screen Recording isn't allowed,
 * and once per meeting that wants its screen. Three steps, "Später" and
 * "Erlauben". After "Erlauben" it waits for macOS and closes once allowed.
 * "Später" (or Esc) asks nothing more (Robin: "Ruhe geben").
 */
export const ScreenPermissionDialog: React.FC = () => {
  const { t } = useTranslation();
  /** null: closed; otherwise whether a meeting records. */
  const [during, setDuring] = useState<boolean | null>(null);
  const [waiting, setWaiting] = useState(false);
  const [notListed, setNotListed] = useState(false);
  const setShown = useCardStore((s) => s.setShown);

  useEffect(() => {
    void commands
      .screenPermissionAsking()
      .then((d) => d !== null && setDuring(d))
      .catch(() => {});
    const off = listen<boolean>("screen-permission-ask", (e) => {
      setWaiting(false);
      setDuring(e.payload);
    });
    return () => void off.then((fn) => fn());
  }, []);

  useEffect(() => {
    setShown("screen", during !== null);
  }, [during, setShown]);

  // Waiting for macOS: closes by itself once the screen may be recorded.
  useEffect(() => {
    setNotListed(false);
    if (!waiting) return;
    const hint = window.setTimeout(
      () => setNotListed(true),
      NOT_LISTED_AFTER_MS,
    );
    const id = window.setInterval(async () => {
      if (await commands.screenPermission().catch(() => false)) {
        setWaiting(false);
        setDuring(null);
      }
    }, CHECK_MS);
    return () => {
      window.clearTimeout(hint);
      window.clearInterval(id);
    };
  }, [waiting]);

  if (during === null) return null;

  const later = () => {
    if (!waiting) void commands.screenPermissionAnswer("later");
    setWaiting(false);
    setDuring(null);
  };
  const go = () => {
    setWaiting(true);
    void commands.screenPermissionAnswer("allow");
  };
  const steps = [
    t("screenPermission.step1"),
    t("screenPermission.step2"),
    during ? t("screenPermission.step3During") : t("screenPermission.step3"),
  ];

  return (
    <Dialog
      open
      title={
        <span className="flex items-center gap-2">
          <Monitor size={17} aria-hidden="true" className="text-ink-2" />
          {t("screenPermission.title")}
        </span>
      }
      closeLabel={t("screenPermission.later")}
      closeOnBackdrop={false}
      showCloseButton={false}
      onOpenChange={(open) => !open && later()}
      className="max-w-[440px]"
      contentFades={false}
      footer={
        waiting ? (
          <>
            <span className="me-auto inline-flex items-center gap-2 text-small text-ink-3">
              <Spinner className="shrink-0" />
              {t("screenPermission.waiting")}
            </span>
            <Button variant="secondary" size="md" onClick={later}>
              {t("common.close")}
            </Button>
          </>
        ) : (
          <>
            <Button variant="secondary" size="md" onClick={later}>
              {t("screenPermission.later")}
            </Button>
            <Button variant="primary" size="md" onClick={go}>
              {t("screenPermission.allow")}
            </Button>
          </>
        )
      }
    >
      <p
        className="m-0 text-[13.5px] leading-[1.5] text-ink-2"
        data-testid="screen-permission-why"
      >
        {during ? t("screenPermission.whyDuring") : t("screenPermission.why")}
      </p>
      <ol className="mt-3 mb-0 flex flex-col gap-1.5 ps-5 text-[13.5px] leading-[1.45] text-text list-decimal">
        {steps.map((s) => (
          <li key={s}>{s}</li>
        ))}
      </ol>
      {waiting && notListed && (
        <div
          className="mt-4 rounded-lg border border-line bg-wash px-3.5 py-3"
          data-testid="screen-permission-not-listed"
        >
          <p className="m-0 text-[13.5px] font-medium leading-[1.45] text-text">
            {t("screenPermission.notListed")}
          </p>
          <p className="mt-1 mb-0 text-[13px] leading-[1.45] text-ink-2">
            {t("screenPermission.notListedHow")}
          </p>
          <Button
            variant="secondary"
            size="sm"
            className="mt-2.5"
            onClick={() => void commands.screenPermissionReveal()}
          >
            {t("screenPermission.reveal")}
          </Button>
        </div>
      )}
    </Dialog>
  );
};
