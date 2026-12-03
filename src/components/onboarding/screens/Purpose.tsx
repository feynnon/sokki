import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import {
  AudioLines,
  Bot,
  Check,
  Keyboard,
  Mail,
  Mic,
  SpellCheck,
  Users,
  Volume2,
  Webhook,
} from "lucide-react";
import { Button } from "../../ui/Button";
import { OnboardingShell, ScreenHeader, ScreenMain } from "../OnboardingShell";
import { useOnboardingStore, type Uses } from "../onboardingStore";
import { CLI_INFO, useFoundClis } from "../../settings/models/CliModels";
import { SharedSheet } from "../../settings/sokki/DataChoices";

interface PurposeProps {
  progress?: { index: number; count: number };
  onBack?: () => void;
  /** `optin`: the answer to "Sokki besser machen?", `null` if not
   * answered (counts as no). */
  onContinue: (uses: Uses, optin: boolean | null) => void;
  /** Meetings also asks for Gmail (optional), when this build has it. */
  gmail?: boolean;
  /** Ask "Sokki besser machen?" here: once, the first of at most two asks
   * (Robin 3 Dec 2026; `optin.rs`). */
  askOptin?: boolean;
}

type Need = { label: string; icon: typeof Mic; found?: boolean };

/** "What will you use Sokki for?": four uses, all but Workflows picked at
 * first (Robin, 3.12.2026; Workflows send tasks to a coding CLI, an opt-in). Each card says in one line what it does and, below, what it
 * needs; the next screen asks only for those permissions. Workflows run
 * after meetings, so picking them picks Meetings. */
export const Purpose: React.FC<PurposeProps> = ({
  progress,
  onBack,
  onContinue,
  gmail = false,
  askOptin = false,
}) => {
  const { t } = useTranslation();
  // Nothing picked at first: Planet49, and "Nein" as easy as "Ja".
  const [optin, setOptin] = useState<boolean | null>(null);
  const [sheet, setSheet] = useState(false);
  const { uses, set } = useOnboardingStore();
  const { found } = useFoundClis();
  const cli =
    found?.find((c) => c.logged_in && c.provider === "claude_cli") ??
    found?.find((c) => c.logged_in);
  const info = cli ? CLI_INFO[cli.provider] : undefined;

  const mic: Need = {
    label: t("onboarding.permissions.microphone.name"),
    icon: Mic,
  };
  const acc: Need = {
    label: t("onboarding.permissions.accessibility.name"),
    icon: Keyboard,
  };
  const cards: { key: keyof Uses; icon: typeof Mic; needs: Need[] }[] = [
    { key: "dictation", icon: AudioLines, needs: [mic, acc] },
    {
      key: "meetings",
      icon: Users,
      needs: [
        mic,
        { label: t("onboarding.permissions.systemSound.name"), icon: Volume2 },
        ...(gmail
          ? [{ label: t("onboarding.permissions.gmail.name"), icon: Mail }]
          : []),
      ],
    },
    { key: "autocorrect", icon: SpellCheck, needs: [acc] },
    {
      key: "workflows",
      icon: Bot,
      needs: [
        { label: t("onboarding.purpose.afterEachMeeting"), icon: Webhook },
        info
          ? {
              // Where the tasks go, at the switch that sends them.
              label: t("onboarding.purpose.tasksGoTo", {
                vendor: info.vendor,
                account: info.account,
              }),
              icon: Bot,
              found: true,
            }
          : { label: t("onboarding.purpose.usesPlanAny"), icon: Bot },
      ],
    },
  ];

  const toggle = (key: keyof Uses) => {
    const next = { ...uses, [key]: !uses[key] };
    if (key === "workflows" && next.workflows) next.meetings = true;
    if (key === "meetings" && !next.meetings) next.workflows = false;
    set({ uses: next });
  };
  const none = !uses.dictation && !uses.meetings && !uses.autocorrect;
  // In the footer beside "Weiter": the screen has no room below the cards.
  const optinRow = (
    <div
      role="group"
      aria-labelledby="setup-optin-title"
      className="flex items-center gap-3 text-start"
    >
      <span className="min-w-0 flex-1 leading-[1.35]">
        <span
          id="setup-optin-title"
          className="block text-[13px] font-[650] text-text"
        >
          {t("sokki.optin.title")}
        </span>
        <span className="block text-[11.5px] text-ink-3">
          {t("sokki.optin.body")}{" "}
          <button
            type="button"
            onClick={() => setSheet(true)}
            className="cursor-pointer text-accent-ink hover:underline focus:outline-none focus-visible:underline"
          >
            {t("sokki.optin.link")}
          </button>
        </span>
      </span>
      {([false, true] as const).map((yes) => (
        <button
          key={String(yes)}
          type="button"
          aria-pressed={optin === yes}
          onClick={() => setOptin(yes)}
          className={`h-8 shrink-0 px-3.5 cursor-pointer rounded-[10px] border text-[13px] font-medium focus:outline-none focus-visible:ring-2 focus-visible:ring-logo-primary ${
            optin === yes
              ? "border-logo-primary bg-logo-primary/15 text-text shadow-[inset_0_0_0_1px_var(--color-logo-primary)]"
              : "border-line-strong text-text hover:bg-wash"
          }`}
        >
          {t(yes ? "sokki.optin.yes" : "sokki.optin.no")}
        </button>
      ))}
    </div>
  );

  return (
    <OnboardingShell
      progress={progress}
      onBack={onBack}
      hint={none ? t("onboarding.purpose.pickOne") : askOptin ? optinRow : ""}
      primary={
        <Button
          variant="primary"
          size="lg"
          disabled={none}
          onClick={() => onContinue(uses, askOptin ? optin : null)}
        >
          {t("onboarding.shell.continue")}
        </Button>
      }
    >
      <ScreenMain
        header={
          <ScreenHeader
            title={t("onboarding.purpose.title")}
            sub={t("onboarding.purpose.local")}
          />
        }
      >
        <div className="mx-auto grid w-full max-w-[560px] grid-cols-2 gap-3 text-start">
          {cards.map(({ key, icon: Icon, needs }) => {
            const on = uses[key];
            return (
              <button
                key={key}
                type="button"
                aria-pressed={on}
                onClick={() => toggle(key)}
                className={`flex flex-col gap-1 rounded-panel border p-[14px] text-start transition-colors focus:outline-none focus-visible:ring-2 focus-visible:ring-logo-primary ${
                  on
                    ? "border-logo-primary bg-logo-primary/10 shadow-[inset_0_0_0_1px_var(--color-logo-primary)]"
                    : "border-line-strong hover:bg-wash"
                }`}
              >
                <span className="mb-1 flex w-full items-start justify-between">
                  <span
                    className={`grid size-9 place-items-center rounded-[10px] ${
                      on
                        ? "bg-logo-primary/20 text-accent-ink"
                        : "bg-wash text-ink-2"
                    }`}
                  >
                    <Icon size={18} aria-hidden="true" />
                  </span>
                  <span
                    className={`grid size-[22px] place-items-center rounded-full border-[1.5px] ${
                      on
                        ? "border-logo-primary bg-logo-primary text-background"
                        : "border-line-strong text-transparent"
                    }`}
                  >
                    <Check size={13} strokeWidth={3} aria-hidden="true" />
                  </span>
                </span>
                <span className="font-display text-row font-[650] leading-[1.3]">
                  {t(`onboarding.purpose.${key}`)}
                </span>
                <span className="truncate text-[12px] leading-[1.35] text-ink-3">
                  {t(`onboarding.purpose.${key}Line`)}
                </span>
                <span className="mt-2 flex w-full flex-col gap-[5px] border-t border-line pt-2 text-[11.5px] text-ink-3">
                  {needs.map(({ label, icon: NeedIcon, found: ok }) => (
                    <span
                      key={label}
                      className={`flex items-center gap-2 ${ok ? "text-accent-ink" : ""}`}
                    >
                      <NeedIcon size={13} aria-hidden="true" />
                      {label}
                    </span>
                  ))}
                </span>
              </button>
            );
          })}
        </div>
        <SharedSheet open={sheet} onClose={() => setSheet(false)} />
      </ScreenMain>
    </OnboardingShell>
  );
};
