import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, ChevronDown, Mic } from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Button } from "../../ui/Button";
import { GradeChip } from "../../shared/GradeChip";
import { OnboardingShell, ScreenHeader, ScreenMain } from "../OnboardingShell";
import { useOnboardingStore } from "../onboardingStore";
import {
  CLI_INFO,
  cliSetUpRunning,
  cliSignedInBySetUp,
  copilotNoPlan,
  useCliSetup,
  useFoundClis,
} from "../../settings/models/CliModels";
import {
  ACCOUNT_MODELS,
  Mark,
  NOTE_SCORES,
  NoteModelRow,
  ScoreBar,
} from "../../settings/models/notePaths";
import { commands } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import {
  SUMMARY_DOWNLOAD_BYTES,
  SUMMARY_NEEDS_BYTES,
  gigabytes,
  macMemory,
  useSummaryModel,
} from "@/hooks/useSummaryModel";
import { formatModelSize } from "@/lib/utils/format";
import { Model } from "./Model";
import type { useOnboardingModels } from "../useOnboardingModels";

/** Where Copilot Free is turned on (docs.github.com/en/copilot, "Other IDEs"). */
const COPILOT_SETTINGS = "https://github.com/settings/copilot";

/** Gemma's key in NOTE_SCORES. */
const BUILTIN = "builtin|gemma-4-e4b";

type MeetingSettings = Parameters<typeof commands.setMeetingSettings>[0];

/** The set-up this screen started, kept while the app runs so Back and
 * forward don't lose it: the model it is for, and whether the CLI was
 * there before (the install step). */
let cardSetUp: { pick: NotesPick; installedBefore: boolean } | null = null;

/** The notes model the person picked on this screen, while the app runs. */
let lastPick: NotesPick | null = null;

/** The notes model the person went on with (Continue), and who wrote the
 * notes then; null until then, and again once they pick another model. A
 * set-up that ends later switches the notes only if its model is still
 * this one and nobody changed the notes since (Settings, later). */
let wanted: { pick: NotesPick; providers: (string | undefined)[] } | null =
  null;

/** The notes fields as they were before this screen first switched the
 * notes to a CLI, to put back if the person then goes on without notes. */
let before: Pick<
  MeetingSettings,
  "summary_enabled" | "llm_provider" | "cli_model"
> | null = null;

/** Switches the notes to `o`, merged into the settings as they are now. */
const switchNotes = async (o: (typeof ACCOUNT_MODELS)[number]) => {
  const r = await commands.getAppSettings();
  // The store fills every field in (serde defaults), as useSettings has it.
  const m = r.status === "ok" ? (r.data.meetings as MeetingSettings) : null;
  if (!m) return;
  before ??= {
    summary_enabled: m.summary_enabled,
    llm_provider: m.llm_provider,
    cli_model: m.cli_model,
  };
  await commands.setMeetingSettings({
    ...m,
    summary_enabled: true,
    llm_provider: o.provider,
    cli_model: o.model,
  });
};

/** Puts back what was there before this screen switched the notes. */
const putBack = async () => {
  const b = before;
  before = null;
  if (!b) return;
  const r = await commands.getAppSettings();
  const m = r.status === "ok" ? (r.data.meetings as MeetingSettings) : null;
  if (m) await commands.setMeetingSettings({ ...m, ...b });
};

type Models = ReturnType<typeof useOnboardingModels>;
/** "gemma", "later", or an account model ("claude_cli|sonnet"). */
type NotesPick = string;

interface ModelsProps {
  progress?: { index: number; count: number };
  models: Models;
  onBack?: () => void;
  /** Speech model picked (catalog id): the flow starts its download. */
  onContinue: (speechId: string) => void;
}

/** With Meetings: the speech model and who writes the meeting notes, on
 * one screen (Robin, 3.12.2026, canvas "Einrichtung-Kurz-A"). Gemma stays
 * picked as before; the person's own Claude Code or Codex sits beside it
 * as an equal tile, and picking it says where the transcripts go. Dictation
 * alone keeps the speech model screen (Model). */
export const ModelsStep: React.FC<ModelsProps> = ({
  progress,
  models,
  onBack,
  onContinue,
}) => {
  const { t, i18n } = useTranslation();
  const lang = i18n.language;
  const { modelId, downloadId, preview, set } = useOnboardingStore();
  const summary = useSummaryModel(preview);
  const { settings, refreshSettings } = useSettings();
  const { found, refresh } = useFoundClis();
  // Too little memory for Gemma: nothing picked. A coding CLI is an opt-in
  // the person makes, with where the transcript goes beside it (Robin,
  // 3.12.2026, docs/strategy.md); on such a Mac it is recommended.
  const small = summary.state !== "ready" && !summary.fits;
  // An Intel Mac: no Gemma at all; notes come only from the person's CLI
  // (Robin, 4.12.2026), recommended and picked by them, as on a small Mac.
  const noGemma = summary.state === "unavailable";
  const gemmaReady = summary.state === "ready";
  const [speechOpen, setSpeechOpen] = useState(false);
  // The person's own pick; kept for Back and forward (`lastPick`).
  const [notes, setNotesState] = useState<NotesPick | null>(lastPick);
  const setNotes = (v: NotesPick) => {
    lastPick = v;
    // Another pick: a set-up still running no longer switches the notes.
    if (wanted && wanted.pick !== v) wanted = null;
    setNotesState(v);
  };
  // A signed-in subscription writes the notes unless the person picks
  // otherwise (Robin, 3.12.2026: "if a subscription is active, use that for
  // summaries by default"); else Gemma, or nothing on a Mac too small for it.
  // An Intel Mac keeps the choice theirs: nothing leaves it unasked. Only a
  // measured model is picked for them (Copilot Auto has no score yet).
  const subscription = noGemma
    ? undefined
    : ACCOUNT_MODELS.find(
        (o) =>
          NOTE_SCORES[o.value] !== undefined &&
          found?.some((c) => c.provider === o.provider && c.logged_in),
      );
  // No Gemma here and no Claude plan: the free card leads (Robin,
  // 17.12.2026, canvas "Kostenlos-ChatGPT-Standard"). ChatGPT Free through
  // Codex is the default, its sign-in page also makes the account; Copilot
  // comes first only when Copilot CLI is already on this computer
  // (docs/research/free-llm-onboarding-2026-12.md).
  const copilotHere = found?.find((c) => c.provider === "copilot_cli");
  // Only once the scan is back: a signed-in Claude takes the lead then.
  const freeFirst =
    (small || noGemma) &&
    found !== null &&
    !found.some((c) => c.provider === "claude_cli" && c.logged_in);
  const freeModels = freeFirst
    ? ACCOUNT_MODELS.filter(
        (o) =>
          o.provider === "codex_cli" ||
          (o.provider === "copilot_cli" && copilotHere),
      ).sort(
        (a, b) =>
          Number(b.provider === "copilot_cli") -
          Number(a.provider === "copilot_cli"),
      )
    : [];
  // Copilot that isn't installed stays out: ChatGPT is the free path then.
  const otherModels = ACCOUNT_MODELS.filter(
    (o) =>
      !freeModels.includes(o) && !(freeFirst && o.provider === "copilot_cli"),
  );
  const [othersOpen, setOthersOpen] = useState(false);
  const pickedNotes: NotesPick =
    notes ??
    subscription?.value ??
    // One being set up stays picked when the screen is shown again.
    (cardSetUp &&
    cliSetUpRunning(
      ACCOUNT_MODELS.find((o) => o.value === cardSetUp?.pick)?.provider ?? "",
    )
      ? cardSetUp.pick
      : undefined) ??
    freeModels.find(
      (o) =>
        cliSetUpRunning(o.provider) ||
        (cliSignedInBySetUp(o.provider) &&
          found?.find((c) => c.provider === o.provider)?.logged_in !== false),
    )?.value ??
    // One signed in already (also after a set-up here) stays picked; the
    // button still names the step ("Kostenlos einrichten").
    (noGemma
      ? undefined
      : freeModels.find((o) =>
          found?.some((c) => c.provider === o.provider && c.logged_in),
        )?.value) ??
    // Picked for them only where Gemma can't fit (Robin, 17.12.2026); an
    // Intel Mac keeps the choice theirs: nothing leaves it unasked. Copilot
    // Auto, unscored, comes first here when already installed: Robin
    // (17.12.2026) "Wenn er schon github copilot installiert hat, dann
    // können wir das natürlich anbieten", OpenAI otherwise.
    (freeFirst && !noGemma ? freeModels[0]?.value : undefined) ??
    (small || noGemma ? "later" : "gemma");
  const account = ACCOUNT_MODELS.find((o) => o.value === pickedNotes);
  const accountCli = account
    ? found?.find((c) => c.provider === account.provider)
    : undefined;
  const setup = useCliSetup(account?.provider ?? "");
  const freePicked = freeFirst && !!account && freeModels.includes(account);
  // The card sets the free model up in place and shows each step; "Weiter"
  // then goes on while the sign-in finishes (the notes switch once signed
  // in). After a failure the person can try again or pick another model.
  const setupShown = freePicked && setup.state.step !== "idle";
  // The card names the picked free model, or the first one.
  const cardCli = found?.find(
    (c) => c.provider === (freePicked ? account : freeModels[0])?.provider,
  );
  // Ended without a usable sign-in: failed, or signed in without a plan.
  const setupStuck =
    setup.state.step === "failed" ||
    (setup.state.step === "done" && setup.state.cli.logged_in === false);
  // Only while it runs: once done, the rows and the way out come back.
  const settingUp = setupShown && !setupStuck && setup.state.step !== "done";
  // Signed in: the CLI says so, or a set-up here just did it (its status
  // may still read unknown). Unknown alone goes through the sign-in.
  const signedIn = (provider: string | undefined) =>
    !!provider &&
    (found?.find((c) => c.provider === provider)?.logged_in === true ||
      // Only while the scan doesn't say signed out (signed out since).
      (cliSignedInBySetUp(provider) &&
        found?.find((c) => c.provider === provider)?.logged_in !== false));
  const needsSetup =
    freePicked &&
    !signedIn(account?.provider) &&
    (setup.state.step === "idle" || setupStuck);
  // A click that came before the CLI scan (see go()):
  // what was picked then, and whether the free card was there.
  const [goPending, setGoPending] = useState<{
    pick: NotesPick;
    card: boolean;
  } | null>(null);
  const goRef = useRef<(() => Promise<void>) | null>(null);
  // Until the Mac's memory is known a small or Intel Mac reads as one that
  // runs Gemma: an early click waits for it, at most 3 s (the check can
  // stay unanswered after an error).
  const [memoryWait, setMemoryWait] = useState(true);
  // The CLI scan may take up to 15 s a CLI; past 20 s the click goes on
  // with what is known.
  const [scanWait, setScanWait] = useState(true);
  useEffect(() => {
    const t = setTimeout(() => setMemoryWait(false), 3000);
    const u = setTimeout(() => setScanWait(false), 20000);
    return () => {
      clearTimeout(t);
      clearTimeout(u);
    };
  }, []);
  const hold =
    (summary.state === "loading" && memoryWait) ||
    ((small || noGemma) && found === null && scanWait);
  // Not while the speech picker covers the screen (its go isn't current).
  useEffect(() => {
    if (goPending !== null && !hold && !speechOpen) void goRef.current?.();
  }, [goPending, hold, speechOpen]);
  // Whether the CLI was here before the click (the card's install step);
  // kept outside the screen so Back and forward don't lose it.
  const installedBefore =
    cardSetUp && cardSetUp.pick === account?.value
      ? cardSetUp.installedBefore
      : null;
  // At the end (also after a failure: the install may have worked), look
  // again: the CLI may be installed and signed in now.
  useEffect(() => {
    if (setup.state.step === "failed" || setup.state.step === "done") {
      void refresh();
      void refreshSettings();
    }
  }, [setup.state.step, refresh, refreshSettings]);

  const pick = models.picks.find((p) => p.role === "pick") ?? models.picks[0];
  const speechId = modelId ?? downloadId ?? pick?.model.id ?? null;
  const speech = models.offered.find((m) => m.id === speechId);
  if (!speech || !speechId) return null;

  if (speechOpen)
    return (
      <Model
        progress={progress}
        models={models}
        onBack={() => setSpeechOpen(false)}
        onChoose={(id) => {
          set({ modelId: id });
          setSpeechOpen(false);
        }}
      />
    );

  const speechMb = Number(models.infoFor(speech)?.size_mb ?? 0);
  const speechOnDisk = !!models.infoFor(speech)?.is_downloaded;
  const totalBytes =
    (speechOnDisk ? 0 : speechMb * 1e6) +
    // Only what was picked counts; with an account Gemma follows quietly
    // as its stand-in at the limit (Robin, 3.12.2026: the button matches
    // the choice).
    (pickedNotes === "gemma" && !gemmaReady ? SUMMARY_DOWNLOAD_BYTES : 0);
  const grade = models.grading.overall(speech);
  const isPick = models.picks.find((p) => p.model.id === speechId);

  // Installs and signs in (the backend switches nothing); at its end the
  // notes switch only if the person went on with this model meanwhile.
  // Still on the screen, the Continue does it.
  const setUp = (o: (typeof ACCOUNT_MODELS)[number]) => {
    // Joining a running one keeps what the card showed first.
    if (!cliSetUpRunning(o.provider))
      cardSetUp = { pick: o.value, installedBefore: !!accountCli };
    void setup.start(null).then(async (cli) => {
      const w = wanted;
      if (!cli || cli.logged_in === false || w?.pick !== o.value) return;
      const r = await commands.getAppSettings();
      const now = r.status === "ok" ? r.data.meetings?.llm_provider : undefined;
      // Still the one gone on with (nothing picked or changed meanwhile).
      if (wanted !== w || !w.providers.includes(now)) return;
      await switchNotes(o);
      await refreshSettings();
    });
  };

  const go = async () => {
    // Before the CLI scan is back the free card can't know what is signed
    // in: the click shows at once and goes on as soon as the scan is in.
    if (hold) {
      if (goPending === null)
        setGoPending({ pick: pickedNotes, card: freeFirst });
      return;
    }
    const pendingFor = goPending;
    setGoPending(null);
    // The free card came up, or the pick changed: the person hasn't seen
    // it, so nothing is installed or written; the screen shows and waits
    // for the next click.
    if (
      pendingFor !== null &&
      (pendingFor.pick !== pickedNotes || (freeFirst && !pendingFor.card))
    )
      return;
    if (needsSetup && !preview) {
      // The card's steps need the room the open list takes.
      setOthersOpen(false);
      setUp(account);
      return;
    }
    if (!preview) {
      const gemma =
        (pickedNotes === "gemma" && !noGemma) ||
        (pickedNotes !== "later" && !small && !noGemma);
      wanted = {
        pick: pickedNotes,
        // Who writes now, or Gemma after its switch below: this screen's
        // own, not a later change.
        providers: [
          settings?.meetings?.llm_provider,
          gemma ? "builtin" : null,
        ].filter((p) => p !== null),
      };
      // The settings as stored too (this screen's copy may lag behind).
      const w = wanted;
      void commands.getAppSettings().then((r) => {
        if (r.status === "ok") w.providers.push(r.data.meetings?.llm_provider);
      });
      // Gone on without notes after this screen switched them (to a CLI
      // or Gemma): put back what was there.
      if (pickedNotes === "later") void putBack().then(() => refreshSettings());
      if (pickedNotes === "gemma" && settings?.meetings)
        before ??= {
          summary_enabled: settings.meetings.summary_enabled,
          llm_provider: settings.meetings.llm_provider,
          cli_model: settings.meetings.cli_model,
        };
      // Gemma writes, or stands in when the account's limit is used up.
      // Picked by hand on a Mac it doesn't fit, it still downloads.
      if (gemma) void summary.start();
      if (account) {
        if (signedIn(account.provider)) {
          await switchNotes(account);
        } else if (!(setupShown && !setupStuck)) {
          // Installs the CLI if needed and opens its sign-in; the notes
          // switch to the model once signed in, setup goes on meanwhile.
          setUp(account);
        }
        // Running from the card: its end switches the notes (`wanted`).
        // Without Gemma, Claude Code cleans the dictations too: the
        // consent line names them.
        if (noGemma && account.provider === "claude_cli")
          await commands.changeDictationCleanupCliSetting(true);
        await refreshSettings();
      }
    }
    onContinue(speechId);
  };

  // A small Mac still sees the open-source model on this computer, in
  // view below the free card, with why it isn't the pick there (Robin,
  // 18.12.2026: "still show the open source local mode, but tell the user:
  // Not recommended with your system setup + weaker results").
  // Once the card shows its set-up steps there is no room left: Gemma goes
  // back into the list behind "others".
  // Two free models (Copilot installed) leave no room either.
  const gemmaApart =
    freeFirst && small && !noGemma && !setupShown && freeModels.length === 1;
  const gemmaRow = (
    <NoteModelRow
      value="gemma"
      name="Gemma 4 E4B"
      marks={
        <>
          <Mark kind="local">{t("notesPaths.local")}</Mark>
          <Mark kind="free">{t("notesPaths.free")}</Mark>
        </>
      }
      line={
        small
          ? t("onboarding.models.notRecommended", {
              has: macMemory(summary.memory, lang),
            })
          : t("notesPaths.gemmaSetupLine", {
              size: gigabytes(SUMMARY_DOWNLOAD_BYTES, lang),
            })
      }
      plan={t("notesPaths.free")}
      price={small ? t("onboarding.models.weaker") : undefined}
      score={<ScoreBar score={NOTE_SCORES[BUILTIN]} local lang={lang} />}
      selected={pickedNotes === "gemma"}
      onPick={() => setNotes("gemma")}
    />
  );
  const accountRow = (o: (typeof ACCOUNT_MODELS)[number]) => {
    const c = found?.find((x) => x.provider === o.provider);
    return (
      <NoteModelRow
        key={o.value}
        value={o.value}
        name={o.name}
        marks={
          <>
            {o.free && <Mark kind="free">{t("notesPaths.free")}</Mark>}
            {freeFirst && o.provider === "copilot_cli" && c && !c.logged_in && (
              <span className="shrink-0 text-[12px] text-accent-ink">
                {t("onboarding.models.free.installed")}
              </span>
            )}
            {(small || noGemma) && c?.logged_in && !freeModels.includes(o) && (
              <Mark kind="yours">{t("onboarding.models.recommended")}</Mark>
            )}
            {c?.logged_in && (
              <Mark
                kind="yours"
                account={{
                  name: CLI_INFO[o.provider].account,
                  cli: CLI_INFO[o.provider].name,
                }}
              >
                {t("notesPaths.yours")}
              </Mark>
            )}
          </>
        }
        line={o.via}
        plan={o.plan}
        price={t(o.priceKey)}
        score={<ScoreBar score={NOTE_SCORES[o.value]} lang={lang} />}
        selected={pickedNotes === o.value}
        // While the card sets one up, the free rows hold still.
        onPick={() => {
          if (!(settingUp && freeModels.includes(o))) setNotes(o.value);
        }}
      />
    );
  };

  goRef.current = go;

  const label = (text: string) => (
    <p className="m-0 mb-[8px] text-start text-label font-semibold uppercase tracking-[0.05em] text-ink-3">
      {text}
    </p>
  );

  return (
    <OnboardingShell
      progress={progress}
      onBack={onBack}
      primary={
        <Button
          variant="primary"
          size="lg"
          className="whitespace-nowrap"
          onClick={() => void go()}
        >
          {goPending !== null
            ? t("notesPaths.starting")
            : needsSetup && accountCli
              ? t("onboarding.models.free.signIn", {
                  account: CLI_INFO[account.provider].account,
                })
              : // Signed in already: the click is still the opt-in, named.
                needsSetup || (freePicked && !setupShown)
                ? t("onboarding.models.free.setUp")
                : totalBytes > 0
                  ? t("onboarding.model.download", {
                      size: gigabytes(totalBytes, lang),
                    })
                  : t("onboarding.shell.continue")}
        </Button>
      }
    >
      <ScreenMain
        header={<ScreenHeader title={t("onboarding.models.title")} />}
      >
        <div className="mx-auto flex w-full max-w-[560px] flex-col">
          {label(t("onboarding.models.speech"))}
          <div className="flex w-full items-center gap-[12px] rounded-panel border-[1.5px] border-line bg-background px-5 py-[12px] text-start text-small">
            <span className="grid size-9 shrink-0 place-items-center rounded-[9px] bg-wash text-ink-2">
              <Mic size={18} aria-hidden="true" />
            </span>
            <span className="flex min-w-0 flex-col">
              <span className="flex items-center gap-[8px] font-semibold text-text">
                <span className="truncate">{speech.name}</span>
                {isPick?.role === "pick" && (
                  <span className="rounded-full border border-line px-[7px] text-[11px] font-medium text-ink-2">
                    {t("onboarding.models.recommended")}
                  </span>
                )}
              </span>
              <span className="flex items-center gap-[6px] text-ink-3">
                <GradeChip letter={grade.letter} label={grade.label} dense />
                {t("onboarding.models.onMac", {
                  size: formatModelSize(speechMb),
                })}
              </span>
            </span>
            <Button
              variant="ghost"
              size="sm"
              className="ms-auto"
              onClick={() => setSpeechOpen(true)}
            >
              {t("onboarding.models.change")}
            </Button>
          </div>
          <div className="h-[18px]" />
          {label(t("onboarding.models.notes"))}
          {freeFirst && (
            <FreeCard
              copilot={
                (freePicked ? account : freeModels[0])?.provider ===
                "copilot_cli"
              }
              rows={freeModels.map(accountRow)}
              setup={setupShown ? setup.state : null}
              provider={(freePicked ? account : freeModels[0]).provider}
              model={(freePicked ? account : freeModels[0]).name}
              installed={
                setupShown && installedBefore !== null
                  ? installedBefore
                  : !!cardCli
              }
              signedIn={signedIn(
                (freePicked ? account : freeModels[0])?.provider,
              )}
              picked={freePicked}
              // The opened list needs the room (setup has 476 px).
              compact={othersOpen}
              onRetry={() => {
                if (!account) return;
                setUp(account);
              }}
            />
          )}
          {gemmaApart && (
            <div
              role="radiogroup"
              className="mb-[8px] overflow-hidden rounded-panel border-[1.5px] border-line"
              data-setup-free-gemma
            >
              {gemmaRow}
            </div>
          )}
          {freeFirst && !othersOpen ? (
            !settingUp && (
              <button
                type="button"
                className="cursor-pointer text-start text-small text-ink-2 hover:text-text"
                onClick={() => setOthersOpen(true)}
                data-setup-free-others
              >
                {t(
                  noGemma || gemmaApart
                    ? "onboarding.models.free.othersPlan"
                    : "onboarding.models.free.others",
                  {
                    names: [
                      ...otherModels.map((o) => o.name),
                      ...(noGemma || gemmaApart ? [] : ["Gemma 4 E4B"]),
                    ].join(", "),
                  },
                )}
                <ChevronDown
                  size={14}
                  aria-hidden="true"
                  className="ms-[3px] inline align-[-2px]"
                />
              </button>
            )
          ) : (
            <div
              role="radiogroup"
              className="overflow-hidden rounded-panel border-[1.5px] border-line"
              data-setup-note-models
            >
              {otherModels.map(accountRow)}

              {!noGemma && !gemmaApart && gemmaRow}
            </div>
          )}
          {freeFirst && othersOpen && (
            // The way out: no notes model for now (set it up in Settings).
            <button
              type="button"
              className={`mt-[8px] cursor-pointer self-start text-small hover:text-text ${pickedNotes === "later" ? "text-text" : "text-ink-2"}`}
              aria-pressed={pickedNotes === "later"}
              onClick={() => setNotes("later")}
              data-setup-free-later
            >
              {t("onboarding.models.free.later")}
            </button>
          )}
          <p
            className="m-0 mt-[9px] text-start text-small leading-[1.45] text-ink-2 empty:hidden"
            data-setup-notes-line
            hidden={settingUp}
          >
            {account &&
              noGemma &&
              t(
                account.provider === "claude_cli"
                  ? "onboarding.models.consentNoGemmaClaude"
                  : "onboarding.models.consentNoGemma",
                {
                  vendor: CLI_INFO[account.provider].vendor,
                  account: CLI_INFO[account.provider].account,
                },
              )}
            {account &&
              !noGemma &&
              (accountCli?.logged_in
                ? t("notesPaths.setupGoesTo", {
                    vendor: CLI_INFO[account.provider].vendor,
                  })
                : t("notesPaths.setupGoesToInstall", {
                    vendor: CLI_INFO[account.provider].vendor,
                    cli: CLI_INFO[account.provider].name,
                  }))}
          </p>
        </div>
      </ScreenMain>
    </OnboardingShell>
  );
};

/** "Kostenlos, ohne Download": the free models on a computer that can't run
 * Gemma (Robin, 17.12.2026). Before the click it says what happens; after
 * it, each step of the set-up as it happens, in place. */
const FreeCard: React.FC<{
  copilot: boolean;
  rows: React.ReactNode;
  setup: ReturnType<typeof useCliSetup>["state"] | null;
  provider: string;
  model: string;
  /** The CLI was already on this computer before the click. */
  installed: boolean;
  signedIn: boolean;
  /** The card's model is the one picked. */
  picked: boolean;
  /** Only the title and the rows: the other models are open below. */
  compact: boolean;
  onRetry: () => void;
}> = ({
  copilot,
  rows,
  setup,
  provider,
  model,
  installed,
  signedIn,
  picked,
  compact,
  onRetry,
}) => {
  const { t } = useTranslation();
  const info = CLI_INFO[provider];
  const step = setup?.step;
  const signingIn = step === "signing_in";
  const done = step === "done";
  // Set up, but the CLI still says it isn't signed in (no plan yet).
  const notReady = !!setup && copilotNoPlan(setup);
  const installing = step === "starting" || step === "installing";
  const line = (state: "done" | "now" | "next", text: React.ReactNode) => (
    <div className="flex items-start gap-[9px] py-[3px]" data-free-step={state}>
      <span
        className={`mt-[2px] grid size-[16px] shrink-0 place-items-center rounded-full ${
          state === "done"
            ? "bg-moss text-background"
            : state === "now"
              ? "border-2 border-logo-primary"
              : "border-[1.5px] border-line"
        }`}
      >
        {state === "done" && <Check size={10} strokeWidth={3.5} />}
      </span>
      <span
        className={`text-small leading-[1.45] ${
          state === "now"
            ? "text-text"
            : state === "done"
              ? "text-ink-2"
              : "text-ink-3"
        }`}
      >
        {text}
      </span>
    </div>
  );
  return (
    <div
      className="mb-[18px] overflow-hidden rounded-panel border-[1.5px] border-logo-primary/55 bg-logo-primary/5"
      data-setup-free-card
    >
      <div className="flex flex-col gap-[3px] px-[14px] pt-[12px] pb-[10px] text-start">
        <div className="flex items-center gap-[8px]">
          <b className="text-[14.5px] font-semibold text-text">
            {t("onboarding.models.free.title")}
          </b>
          <Mark kind="yours">{t("onboarding.models.free.forThis")}</Mark>
        </div>
        {!setup && !compact && (
          <p className="m-0 text-small leading-[1.45] text-ink-2">
            {signedIn
              ? t(
                  picked
                    ? "onboarding.models.free.lineReady"
                    : "onboarding.models.free.linePick",
                  { account: info.account, vendor: info.vendor },
                )
              : copilot
                ? t("onboarding.models.free.lineCopilot")
                : installed
                  ? t("onboarding.models.free.lineSignIn", { cli: info.name })
                  : t("onboarding.models.free.line")}
          </p>
        )}
      </div>
      <div role="radiogroup" className="border-t border-line">
        {rows}
      </div>
      {setup && !compact && (
        <div
          role="status"
          className="border-t border-line px-[14px] py-[12px] text-start"
        >
          {!installed &&
            step !== "failed" &&
            line(
              installing ? "now" : "done",
              installing
                ? t("notesPaths.installing", { cli: info.name })
                : t("onboarding.models.free.stepInstalled", { cli: info.name }),
            )}
          {step === "failed" || notReady ? (
            line(
              "now",
              <>
                <span className="text-warning">
                  {notReady
                    ? provider === "copilot_cli"
                      ? t("onboarding.models.free.noCopilotPlan")
                      : t("onboarding.models.free.notSignedIn", {
                          account: info.account,
                        })
                    : t("notesPaths.failed", { cli: info.name })}
                </span>{" "}
                {notReady && provider === "copilot_cli" && (
                  <button
                    type="button"
                    className="cursor-pointer text-logo-primary hover:underline"
                    onClick={() => void openUrl(COPILOT_SETTINGS)}
                  >
                    {t("onboarding.models.free.turnOnCopilot")}
                  </button>
                )}{" "}
                {step === "failed" && !notReady && (
                  <span className="text-ink-3" title={setup.error}>
                    {setup.error.split("\n")[0].slice(0, 120)}
                  </span>
                )}{" "}
                <button
                  type="button"
                  className="cursor-pointer text-logo-primary hover:underline"
                  onClick={onRetry}
                >
                  {t("onboarding.models.free.retry")}
                </button>
              </>,
            )
          ) : done ? (
            <>
              {line(
                "done",
                t("onboarding.models.free.stepSignedIn", {
                  account: info.account,
                }),
              )}
              {line("done", t("onboarding.models.free.stepWrites", { model }))}
            </>
          ) : (
            <>
              {line(
                signingIn ? "now" : "next",
                <>
                  {t("onboarding.models.free.stepSignIn", {
                    account: info.account,
                  })}
                  {signingIn && setup.url && (
                    <button
                      type="button"
                      className="ms-[8px] cursor-pointer rounded-[7px] bg-wash px-[9px] text-text shadow-[inset_0_0_0_1px_var(--color-line)]"
                      onClick={() => void openUrl(setup.url!)}
                    >
                      {t("onboarding.models.free.reopen")}
                    </button>
                  )}
                </>,
              )}
              {line("next", t("onboarding.models.free.stepNext"))}
            </>
          )}
        </div>
      )}
    </div>
  );
};
