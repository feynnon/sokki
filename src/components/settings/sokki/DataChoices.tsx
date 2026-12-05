import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { Check } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { Switch } from "@/components/ui/Switch";

export interface DataChoiceValues {
  /** "Send error reports". */
  errors: boolean;
  /** "Share usage" (was "Help improve Sokki"). */
  improve: boolean;
  /** "Ask me when there's a buyer". */
  buyers: boolean;
  /** "Share all my recordings". Not offered since 4 Dec 2026; shown only
   * while on, so it can be turned off. */
  support: boolean;
  /** "Share my texts": text only, never audio. */
  texts: boolean;
  /** "Also the sound of my dictations": dictations' audio with their text,
   * never meetings' (Settings and setup). */
  dictation_audio?: boolean;
  /** "Share my typos" (Settings only). */
  typos?: boolean;
}

type Sheet = "shared" | "support" | "texts" | "dictation_audio" | "typos";

const TYPO_ITEMS = ["pair", "around", "kind"] as const;

/** What each report choice sends; the Mac's model goes with both. */
const SHARED_PARTS = [
  { heading: "errorsHeading", items: ["problems", "mac"] },
  { heading: "usageHeading", items: ["usage", "data"] },
] as const;

/** "What's shared": the two report choices' contents, also opened from the
 * card that asks (`OptinCard`). */
export const SharedSheet: React.FC<{ open: boolean; onClose: () => void }> = ({
  open,
  onClose,
}) => {
  const { t } = useTranslation();
  return (
    <Dialog
      open={open}
      title={t("sokki.voice.sharedSheet.title")}
      closeLabel={t("common.close")}
      onOpenChange={(o) => !o && onClose()}
    >
      <div className="flex flex-col gap-3 text-body leading-[1.5]">
        {SHARED_PARTS.map((part) => (
          <div key={part.heading} className="flex flex-col gap-1">
            <h3 className="text-small font-semibold">
              {t(`sokki.voice.sharedSheet.${part.heading}`)}
            </h3>
            <ul className="flex flex-col gap-1.5 list-disc ps-5">
              {part.items.map((k) => (
                <li key={k}>{t(`sokki.voice.sharedSheet.${k}`)}</li>
              ))}
            </ul>
          </div>
        ))}
        <p className="text-small leading-[1.45] text-ink-2">
          {t("sokki.voice.sharedSheet.footer")}
        </p>
        <div className="flex justify-end">
          <Button variant="primary" size="sm" onClick={onClose}>
            {t("sokki.voice.ok")}
          </Button>
        </div>
      </div>
    </Dialog>
  );
};

/** "What this means" for "Share all my recordings", also opened from
 * setup's question (`Share`). */
export const SupportSheet: React.FC<{ open: boolean; onClose: () => void }> = ({
  open,
  onClose,
}) => {
  const { t } = useTranslation();
  return (
    <Dialog
      open={open}
      title={t("sokki.voice.support.title")}
      closeLabel={t("common.close")}
      onOpenChange={(o) => !o && onClose()}
    >
      <div className="flex flex-col gap-3 text-body leading-[1.5]">
        <p>{t("sokki.voice.supportSheet.text")}</p>
        <p className="text-small leading-[1.45] text-ink-2">
          {t("sokki.voice.supportSheet.footer")}
        </p>
        <div className="flex justify-end">
          <Button variant="primary" size="sm" onClick={onClose}>
            {t("sokki.voice.ok")}
          </Button>
        </div>
      </div>
    </Dialog>
  );
};

/** "What's shared" for "Share my texts", also opened from setup's question
 * (`Share`). */
export const TextsSheet: React.FC<{ open: boolean; onClose: () => void }> = ({
  open,
  onClose,
}) => {
  const { t } = useTranslation();
  return (
    <Dialog
      open={open}
      title={t("sokki.voice.texts.title")}
      closeLabel={t("common.close")}
      onOpenChange={(o) => !o && onClose()}
    >
      <div className="flex flex-col gap-3 text-body leading-[1.5]">
        <p>{t("sokki.voice.textsSheet.text")}</p>
        <p className="text-small leading-[1.45] text-ink-2">
          {t("sokki.voice.textsSheet.footer")}
        </p>
        <div className="flex justify-end">
          <Button variant="primary" size="sm" onClick={onClose}>
            {t("sokki.voice.ok")}
          </Button>
        </div>
      </div>
    </Dialog>
  );
};

/** "What's shared" for "Also the sound of my dictations", also opened from
 * setup's question (`Share`). */
export const DictationAudioSheet: React.FC<{
  open: boolean;
  onClose: () => void;
}> = ({ open, onClose }) => {
  const { t } = useTranslation();
  return (
    <Dialog
      open={open}
      title={t("sokki.voice.dictation_audio.title")}
      closeLabel={t("common.close")}
      onOpenChange={(o) => !o && onClose()}
    >
      <div className="flex flex-col gap-3 text-body leading-[1.5]">
        <p>{t("sokki.voice.dictationAudioSheet.text")}</p>
        <p className="text-small leading-[1.45] text-ink-2">
          {t("sokki.voice.dictationAudioSheet.footer")}
        </p>
        <div className="flex justify-end">
          <Button variant="primary" size="sm" onClick={onClose}>
            {t("sokki.voice.ok")}
          </Button>
        </div>
      </div>
    </Dialog>
  );
};

/** "What's shared" and "What this means", opened from the choices' links. */
const Sheets: React.FC<{ sheet: Sheet | null; onClose: () => void }> = ({
  sheet,
  onClose,
}) => {
  const { t } = useTranslation();
  const ok = (
    <div className="flex justify-end">
      <Button variant="primary" size="sm" onClick={onClose}>
        {t("sokki.voice.ok")}
      </Button>
    </div>
  );
  return (
    <>
      <SharedSheet open={sheet === "shared"} onClose={onClose} />
      <SupportSheet open={sheet === "support"} onClose={onClose} />
      <TextsSheet open={sheet === "texts"} onClose={onClose} />
      <DictationAudioSheet
        open={sheet === "dictation_audio"}
        onClose={onClose}
      />
      <Dialog
        open={sheet === "typos"}
        title={t("sokki.voice.typos.title")}
        closeLabel={t("common.close")}
        onOpenChange={(open) => !open && onClose()}
      >
        <div className="flex flex-col gap-3 text-body leading-[1.5]">
          <ul className="flex flex-col gap-1.5 list-disc ps-5">
            {TYPO_ITEMS.map((k) => (
              <li key={k}>{t(`sokki.voice.typosSheet.${k}`)}</li>
            ))}
          </ul>
          <p className="text-small leading-[1.45] text-ink-2">
            {t("sokki.voice.typosSheet.footer")}
          </p>
          {ok}
        </div>
      </Dialog>
    </>
  );
};

/** What a user can agree to. First start shows "Help improve" and the buyer
 * question as checkboxes (a rounded row title over small text); Settings
 * adds "Share all my recordings", all as switches in its own row style. A
 * sheet's link ends a row's text. */
export const DataChoices: React.FC<{
  value: DataChoiceValues;
  /** One choice the user changed; only that one is saved, so no caller can
   * overwrite a consent it didn't touch. */
  onChange: (key: keyof DataChoiceValues, on: boolean) => void;
  variant: "checkbox" | "switch";
}> = ({ value, onChange, variant }) => {
  const { t } = useTranslation();
  const [sheet, setSheet] = useState<Sheet | null>(null);
  // "Ask me when there's a buyer" and "Share all my recordings" (audio,
  // which Sokki could sell) aren't offered since 4 Dec 2026 (Robin: "das
  // verkaufen von Daten so generell rausnehmen"); they show only while on,
  // so whoever has one on can turn it off.
  const all: { key: keyof DataChoiceValues; sheet?: Sheet }[] = [
    { key: "errors", sheet: "shared" },
    { key: "improve", sheet: "shared" },
    { key: "texts", sheet: "texts" },
    { key: "dictation_audio", sheet: "dictation_audio" },
    ...(value.buyers ? [{ key: "buyers" as const }] : []),
    ...(value.support
      ? [{ key: "support" as const, sheet: "support" as const }]
      : []),
    { key: "typos", sheet: "typos" },
  ];
  const rows =
    variant === "switch"
      ? all.filter(
          (r) =>
            (r.key !== "typos" || value.typos !== undefined) &&
            (r.key !== "dictation_audio" ||
              value.dictation_audio !== undefined),
        )
      : all.filter(
          (r) =>
            r.key !== "texts" &&
            r.key !== "typos" &&
            r.key !== "dictation_audio",
        );
  const set = (key: keyof DataChoiceValues, on: boolean) => onChange(key, on);
  const sheetLink = (key: keyof DataChoiceValues, to?: Sheet) =>
    to && (
      <button
        type="button"
        onClick={(e) => {
          e.stopPropagation();
          setSheet(to);
        }}
        // Enter and Space open the sheet, not tick the box around it.
        onKeyDown={(e) => e.stopPropagation()}
        className="cursor-pointer text-accent-ink hover:underline focus:outline-none focus-visible:underline"
      >
        {t(`sokki.voice.${key}.link`)}
      </button>
    );

  return (
    <>
      <div className="flex flex-col">
        {rows.map((r) => {
          const on = value[r.key] ?? false;
          const labelId = `data-choice-${r.key}`;
          const text = (
            <span className="block">
              <b
                id={labelId}
                className="block font-display text-row font-[650] leading-[1.3]"
              >
                {t(`sokki.voice.${r.key}.title`)}
              </b>
              <span className="mt-[2px] block text-small leading-[1.45] text-ink-2 text-pretty">
                {t(`sokki.voice.${r.key}.text`)} {sheetLink(r.key, r.sheet)}
              </span>
            </span>
          );
          const rowClass = "py-4 [&+&]:border-t [&+&]:border-line";
          if (variant === "switch") {
            // A Settings row: same type and padding as SettingContainer.
            return (
              <div
                key={r.key}
                className="flex min-h-[60px] items-center justify-between gap-8 px-4 py-3 text-start [&+&]:border-t [&+&]:border-line"
              >
                <span className="min-w-0 flex-1">
                  <h3
                    id={labelId}
                    className="text-[14px] font-medium leading-5"
                  >
                    {t(`sokki.voice.${r.key}.title`)}
                  </h3>
                  <span className="mt-0.5 block text-[12.5px] leading-[18px] text-ink-3">
                    {t(`sokki.voice.${r.key}.text`)} {sheetLink(r.key, r.sheet)}
                  </span>
                </span>
                <Switch
                  checked={on}
                  onChange={(c) => set(r.key, c)}
                  ariaLabelledBy={labelId}
                />
              </div>
            );
          }
          return (
            <div
              key={r.key}
              role="checkbox"
              aria-checked={on}
              aria-labelledby={labelId}
              tabIndex={0}
              onClick={() => set(r.key, !on)}
              onKeyDown={(e) => {
                if (e.key === " " || e.key === "Enter") {
                  e.preventDefault();
                  set(r.key, !on);
                }
              }}
              className={`grid cursor-pointer grid-cols-[18px_1fr] items-start gap-[14px] text-start focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary rounded-[4px] ${rowClass}`}
            >
              <span
                aria-hidden="true"
                className={`mt-[3px] grid size-[18px] place-items-center rounded-[5px] border ${
                  on
                    ? "border-background-ui bg-background-ui text-white"
                    : "border-line-strong"
                }`}
              >
                {on && <Check width={13} height={13} strokeWidth={3} />}
              </span>
              {text}
            </div>
          );
        })}
      </div>
      <Sheets sheet={sheet} onClose={() => setSheet(null)} />
    </>
  );
};
