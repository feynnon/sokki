import React from "react";
import { useTranslation } from "react-i18next";
import type { AiProgram } from "@/bindings";
import { providerOf, setAiPrograms } from "@/hooks/useAiPrograms";
import { Button } from "../../ui/Button";
import { Switch } from "../../ui/Switch";
import { OnboardingShell, ScreenHeader, ScreenMain } from "../OnboardingShell";
import { useOnboardingStore } from "../onboardingStore";

interface AiProgramsStepProps {
  progress?: { index: number; count: number };
  /** The programs on this Mac that Sokki may write to. */
  programs: AiProgram[];
  /** The ids switched off; the flow keeps them, so Back shows them so. */
  off: string[];
  setOff: (ids: string[]) => void;
  /** The settings are written: look at them again. */
  onWritten: () => void;
  onBack?: () => void;
  onContinue: () => void;
}

/** Setup's "Ask your AI about your meetings" (its own step, Robin's pick
 * 5 Dec 2026): a switch per program found, on, with who gets what they
 * read. "Connect" writes their settings in the background; switched off,
 * a program stays as it is. */
export const AiProgramsStep: React.FC<AiProgramsStepProps> = ({
  progress,
  programs,
  off,
  setOff,
  onWritten,
  onBack,
  onContinue,
}) => {
  const { t } = useTranslation();
  const { preview } = useOnboardingStore();
  const on = (p: AiProgram) => !off.includes(p.id);
  const connect = programs.filter((p) => on(p) && p.state !== "connected");
  const disconnect = programs.filter((p) => !on(p) && p.state === "connected");

  const picked = programs.filter(on);
  const providers = [
    ...new Set(
      (picked.length ? picked : programs).map((p) => providerOf(p, t)),
    ),
  ];
  const last = providers.pop() ?? "";
  const who = providers.length
    ? `${providers.join(", ")} ${t("aiPrograms.or")} ${last}`
    : last;

  const go = () => {
    if (!preview)
      void Promise.all([
        setAiPrograms(connect, true, t),
        setAiPrograms(disconnect, false, t),
      ]).then(onWritten);
    onContinue();
  };

  const name = (p: AiProgram) =>
    p.id === "claude-desktop" ? "Claude" : p.name;

  return (
    <OnboardingShell
      progress={progress}
      onBack={onBack}
      hint={picked.length < programs.length ? t("onboarding.ai.untouched") : ""}
      primary={
        <Button
          variant="primary"
          size="lg"
          className="whitespace-nowrap"
          onClick={go}
        >
          {connect.length
            ? t("onboarding.ai.connect")
            : t("onboarding.shell.continue")}
        </Button>
      }
    >
      <ScreenMain
        header={
          <ScreenHeader
            title={t("onboarding.ai.title")}
            sub={t("onboarding.ai.subtitle")}
          />
        }
      >
        <div className="mx-auto flex w-full max-w-[560px] flex-col">
          <div className="divide-y-[1.5px] divide-line rounded-panel border-[1.5px] border-line bg-background">
            {programs.map((p) => (
              <div
                key={p.id}
                className="flex items-center gap-[16px] px-5 py-[10px] text-start"
              >
                <span className="flex min-w-0 flex-1 flex-col text-small">
                  <span className="font-semibold text-text">{name(p)}</span>
                  <span className="text-ink-3">
                    {t(`onboarding.ai.line.${p.id}`)}
                  </span>
                </span>
                <Switch
                  checked={on(p)}
                  ariaLabel={name(p)}
                  onChange={(checked) =>
                    setOff(
                      checked ? off.filter((i) => i !== p.id) : [...off, p.id],
                    )
                  }
                />
              </div>
            ))}
          </div>
          <p className="mt-[12px] mb-0 text-start text-small leading-[1.45] text-ink-2 text-pretty">
            {t("onboarding.ai.goes", { who })}
          </p>
        </div>
      </ScreenMain>
    </OnboardingShell>
  );
};
