import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { AudioLines, Check, FileText } from "lucide-react";
import { Button } from "../../ui/Button";
import { Switch } from "../../ui/Switch";
import { OnboardingShell, ScreenHeader, ScreenMain } from "../OnboardingShell";
import {
  DictationAudioSheet,
  SharedSheet,
  TextsSheet,
} from "../../settings/sokki/DataChoices";

/** What setup's question sets, each level adding one thing: nothing; the
 * two report choices ("Send error reports", "Share usage"); also "Share my
 * texts"; also "Also the sound of my dictations" (never meetings). */
export type ShareLevel = "none" | "reports" | "texts" | "audio";

interface ShareProps {
  progress?: { index: number; count: number };
  onBack?: () => void;
  onContinue: (level: ShareLevel) => void;
}

/** "Sokki besser machen?": setup's one ask (the first of at most two,
 * `optin.rs`), on its own screen after the models. One plain question with
 * two equal buttons; only after a yes, "Noch mehr helfen?" offers texts and
 * the sound of dictations, both off (Robin 5 Dec 2026 picked E: "don't make
 * me think", the deeper levels only for who already said yes). Rules:
 * docs/research/optin-nudge-2026-12.md (equal buttons, nothing pre-set). */
export const Share: React.FC<ShareProps> = ({
  progress,
  onBack,
  onContinue,
}) => {
  const { t } = useTranslation();
  const [yes, setYes] = useState(false);
  const [texts, setTexts] = useState(false);
  const [audio, setAudio] = useState(false);
  const [sheet, setSheet] = useState<"shared" | "texts" | "audio" | null>(null);

  const setTextsOn = (on: boolean) => {
    setTexts(on);
    // The sound comes with the text: it goes off with it.
    if (!on) setAudio(false);
  };
  const level: ShareLevel = audio ? "audio" : texts ? "texts" : "reports";

  const extra = (
    key: "texts" | "audio",
    Icon: typeof FileText,
    on: boolean,
    set: (on: boolean) => void,
    disabled = false,
  ) => {
    const labelId = `share-${key}`;
    return (
      <div
        className={`flex items-center gap-3 border-t border-line py-2.5 ${
          key === "audio" ? "ps-6" : ""
        } ${disabled ? "text-ink-3" : ""}`}
      >
        <Icon size={16} className="shrink-0 text-ink-2" aria-hidden="true" />
        <span className="flex min-w-0 flex-1 flex-col">
          <span id={labelId} className="text-[13.5px] font-[600] leading-5">
            {t(`onboarding.share.${key}`)}
          </span>
          <span className="text-[11.5px] leading-[1.4] text-ink-3">
            {t(`onboarding.share.${key}Line`)}{" "}
            <button
              type="button"
              onClick={() => setSheet(key)}
              className="cursor-pointer text-accent-ink hover:underline focus:outline-none focus-visible:underline"
            >
              {t("sokki.voice.texts.link")}
            </button>
          </span>
        </span>
        <Switch
          checked={on}
          onChange={set}
          disabled={disabled}
          ariaLabelledBy={labelId}
        />
      </div>
    );
  };

  return (
    <OnboardingShell
      progress={progress}
      onBack={onBack}
      hint={
        yes
          ? t(
              audio
                ? "onboarding.share.hintAudio"
                : texts
                  ? "onboarding.share.hintTexts"
                  : "onboarding.share.hintChange",
            )
          : undefined
      }
      primary={
        yes ? (
          <Button variant="primary" size="lg" onClick={() => onContinue(level)}>
            {t("onboarding.shell.continue")}
          </Button>
        ) : undefined
      }
    >
      <ScreenMain
        header={
          <ScreenHeader
            title={t("onboarding.share.title")}
            sub={t(yes ? "onboarding.share.subMore" : "onboarding.share.sub")}
          />
        }
      >
        <div className="mx-auto flex w-full max-w-[460px] flex-col gap-4 text-start">
          {!yes ? (
            <>
              {/* Same size, one click each; "No" is a real button
                  (DSK OH Digitale Dienste Rz. 130, 135). */}
              <div className="grid grid-cols-2 gap-3">
                <Button
                  variant="outline"
                  size="lg"
                  onClick={() => onContinue("none")}
                >
                  {t("onboarding.share.no")}
                </Button>
                <Button
                  variant="primary"
                  size="lg"
                  onClick={() => setYes(true)}
                >
                  {t("onboarding.share.yes")}
                </Button>
              </div>
              <button
                type="button"
                onClick={() => setSheet("shared")}
                className="cursor-pointer self-center text-[13px] text-accent-ink hover:underline focus:outline-none focus-visible:underline"
              >
                {t("sokki.voice.improve.link")}
              </button>
            </>
          ) : (
            <>
              <div className="flex items-center gap-2 rounded-[10px] bg-wash px-3 py-2 text-[13px] text-ink-2">
                <Check
                  size={15}
                  className="shrink-0 text-accent-ink"
                  aria-hidden="true"
                />
                <span className="flex-1">{t("onboarding.share.yesDone")}</span>
                <button
                  type="button"
                  onClick={() => {
                    setYes(false);
                    setTextsOn(false);
                  }}
                  className="cursor-pointer text-accent-ink hover:underline focus:outline-none focus-visible:underline"
                >
                  {t("onboarding.share.change")}
                </button>
              </div>
              <div className="rounded-panel border border-line-strong p-[14px]">
                <div className="mb-1 font-display text-row font-[650]">
                  {t("onboarding.share.moreTitle")}
                </div>
                <div className="mb-3 text-[12px] leading-[1.4] text-ink-3">
                  {t("onboarding.share.moreSub")}
                </div>
                {extra("texts", FileText, texts, setTextsOn)}
                {extra("audio", AudioLines, audio, setAudio, !texts)}
              </div>
            </>
          )}
        </div>
        <SharedSheet open={sheet === "shared"} onClose={() => setSheet(null)} />
        <TextsSheet open={sheet === "texts"} onClose={() => setSheet(null)} />
        <DictationAudioSheet
          open={sheet === "audio"}
          onClose={() => setSheet(null)}
        />
      </ScreenMain>
    </OnboardingShell>
  );
};
