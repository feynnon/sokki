import React, { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import { AlertTriangle, CheckCircle2, Cloud, Cpu, Lock } from "lucide-react";
import type { TFunction } from "i18next";
import {
  commands,
  type ClaudeLogin,
  type FoundLlmCli,
  type LlmCliSetup,
  type LlmStatus,
} from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Kbd, useKeyNames } from "@/components/ui/Kbd";
import { formatResetTime } from "@/lib/utils/format";
import { useNoBuiltinModel } from "@/hooks/useSummaryModel";
import { NAME_CHECK_CLIS, NameCheckSwitch } from "./NameCheckSwitch";

/** The coding CLIs Sokki can use as its language model, by provider id
 * (`CLI_PROVIDERS` in crates/sokki-engine/src/llm.rs). `models`: the
 * choices offered; "" is the CLI's own default. `vendorKey`: who gets the
 * transcript, when that isn't one company (OpenCode: whichever provider
 * the person set up there). `knownIssue`: a known bug the person hears
 * about before picking it (`CliKind::known_issue`). `installed`: offered
 * only once found on this computer (Sokki can't install it). */
export const CLI_INFO: Record<
  string,
  {
    name: string;
    account: string;
    vendor: string;
    vendorKey?: string;
    lineKey: string;
    models: { value: string; labelKey: string }[];
    knownIssue?: { code: string; url: string };
    installed?: boolean;
  }
> = {
  claude_cli: {
    name: "Claude Code",
    account: "Claude",
    vendor: "Anthropic",
    lineKey: "meetings.lm.cli.claudeLine",
    models: [
      { value: "opus", labelKey: "meetings.lm.cli.opus" },
      { value: "sonnet", labelKey: "meetings.lm.cli.sonnet" },
    ],
  },
  codex_cli: {
    name: "Codex",
    account: "ChatGPT",
    vendor: "OpenAI",
    lineKey: "meetings.lm.cli.codexLine",
    models: [{ value: "", labelKey: "meetings.lm.cli.default" }],
  },
  opencode_cli: {
    name: "OpenCode",
    account: "OpenCode",
    vendor: "OpenCode",
    vendorKey: "meetings.lm.cli.opencodeVendor",
    lineKey: "meetings.lm.cli.opencodeLine",
    models: [{ value: "", labelKey: "meetings.lm.cli.default" }],
    installed: true,
  },
  agy_cli: {
    name: "Antigravity",
    account: "Google",
    vendor: "Google",
    lineKey: "meetings.lm.cli.agyLine",
    models: [{ value: "", labelKey: "meetings.lm.cli.default" }],
    knownIssue: {
      code: "agy_hang",
      url: "https://github.com/google-antigravity/antigravity-cli/issues/318",
    },
    installed: true,
  },
  // GitHub passes the text on to the model's maker; the consent names
  // GitHub, whose terms cover that (docs/research/copilot-provider-2026-12.md).
  copilot_cli: {
    name: "Copilot CLI",
    account: "GitHub",
    vendor: "GitHub",
    lineKey: "meetings.lm.cli.copilotLine",
    models: [{ value: "", labelKey: "meetings.lm.cli.default" }],
  },
};

/** Who gets the transcript from this CLI, for the consent and status. */
export const cliVendor = (provider: string, t: TFunction) => {
  const info = CLI_INFO[provider];
  return info.vendorKey ? t(info.vendorKey) : info.vendor;
};

/** Sokki's default model per CLI (`default_cli_model`). */
export const CLI_DEFAULT_MODEL: Record<string, string> = {
  claude_cli: "sonnet",
  codex_cli: "",
  opencode_cli: "",
  agy_cli: "",
  copilot_cli: "",
};

/** A CLI's known bug, said where the person picks it: one line and the
 * bug report. */
export const KnownIssue: React.FC<{ provider: string }> = ({ provider }) => {
  const { t } = useTranslation();
  const issue = CLI_INFO[provider]?.knownIssue;
  if (!issue) return null;
  return (
    <p
      className="ms-[46px] me-[14px] mt-[2px] mb-[8px] flex items-start gap-[8px] text-small text-warning"
      data-known-issue={issue.code}
    >
      <AlertTriangle
        size={14}
        className="mt-[2px] shrink-0"
        aria-hidden="true"
      />
      <span>
        {t(`meetings.lm.cli.knownIssue.${issue.code}`)}{" "}
        <button
          type="button"
          onClick={() => void openUrl(issue.url)}
          className="cursor-pointer text-logo-primary hover:underline"
        >
          {t("meetings.lm.cli.knownIssueLink")}
        </button>
      </span>
    </p>
  );
};

export const isCli = (provider: string) => provider in CLI_INFO;

/** The CLIs on this Mac with their login state; `null` while looking. */
export function useFoundClis(enabled = true) {
  const [found, setFound] = useState<FoundLlmCli[] | null>(null);
  const refresh = useCallback(async () => {
    // A thrown call counts as nothing found, so nobody waits on it forever.
    const r = await commands.findLlmClis().catch(() => null);
    setFound(r?.status === "ok" ? r.data : []);
  }, []);
  // `enabled`: looked for only when needed (a meeting card asks only while
  // its summary waits).
  useEffect(() => {
    if (enabled) void refresh();
  }, [refresh, enabled]);
  return { found, refresh };
}

/** Where setting up a CLI stands: idle, the install, the sign-in in the
 * browser (with the address in case it didn't open), done, or failed. */
export type CliSetupState =
  | { step: "idle" }
  | { step: "starting" }
  | { step: "installing" }
  | { step: "signing_in"; url: string | null }
  | { step: "done"; cli: FoundLlmCli }
  | { step: "failed"; error: string };

type SetUpResult =
  | { ok: true; cli: FoundLlmCli }
  | { ok: false; error: string };

/** Set-ups still running, by provider: their last step and their end. A
 * screen shown again (setup's Back, then forward) picks up where the
 * sign-in stands and hears how it ends, instead of starting a second one. */
const runningSteps = new Map<string, CliSetupState>();
const runningResults = new Map<string, Promise<SetUpResult>>();

/** CLIs a set-up signed in since the app started: their status may still
 * read "unknown" (the check can time out right after a good login). */
const signedInBySetUp = new Set<string>();

/** Whether a set-up signed this CLI in since the app started. */
export const cliSignedInBySetUp = (provider: string) =>
  signedInBySetUp.has(provider);

/** Whether Sokki is setting up this CLI right now. */
export const cliSetUpRunning = (provider: string) =>
  runningResults.has(provider);

const stepOf = (p: LlmCliSetup): CliSetupState | null =>
  p.step === "installing"
    ? { step: "installing" }
    : p.step === "signing_in"
      ? { step: "signing_in", url: p.url ?? null }
      : null;

/** Copilot signed in to a GitHub account without a plan: the backend's
 * sign-in ends with this error (`cli_install::sign_in`), or a status that
 * still reads signed out. Shown as "turn on Copilot Free", not a failure. */
export const copilotNoPlan = (s: CliSetupState) =>
  (s.step === "failed" && s.error.includes("no GitHub Copilot plan")) ||
  (s.step === "done" && s.cli.logged_in === false);

const ended = (r: SetUpResult): CliSetupState =>
  r.ok ? { step: "done", cli: r.cli } : { step: "failed", error: r.error };

/** Sets up Claude Code, Codex or Copilot CLI in one click (`set_up_llm_cli`): installs
 * it with the vendor's installer if needed, then its own sign-in. The
 * state changes at once on the click; each step follows the backend's
 * `llm-cli-setup` event. A set-up already running is joined, not started
 * twice. */
export function useCliSetup(provider: string) {
  const [state, setState] = useState<CliSetupState>(
    () => runningSteps.get(provider) ?? { step: "idle" },
  );
  // The provider shown now: a run's end shows only while it still is.
  const current = useRef(provider);
  // This provider's own state (another one may have been picked), and the
  // end of a set-up that runs from before this screen.
  useEffect(() => {
    let gone = false;
    current.current = provider;
    setState(runningSteps.get(provider) ?? { step: "idle" });
    void runningResults.get(provider)?.then((r) => {
      if (!gone) setState(ended(r));
    });
    return () => {
      gone = true;
    };
  }, [provider]);
  useEffect(() => {
    let off: (() => void) | undefined;
    let gone = false;
    void listen<LlmCliSetup>("llm-cli-setup", (e) => {
      const p = e.payload;
      // Also a set-up started elsewhere (another window): its steps show.
      if (p.provider !== provider) return;
      const next = stepOf(p);
      if (next) setState(next);
    }).then((u) => {
      if (gone) u();
      else off = u;
    });
    return () => {
      gone = true;
      off?.();
    };
  }, [provider]);
  /** `useModel`: write the notes with it once signed in ("" = the CLI's
   * default); `null`: only set up. */
  const start = useCallback(
    async (useModel: string | null = null) => {
      let run = runningResults.get(provider);
      // Joining a run started without this model (setup only installs
      // and signs in): switch the notes to it once that run is signed in.
      if (run && useModel !== null)
        run = run.then(async (r) => {
          if (r.ok && r.cli.logged_in !== false) {
            try {
              const s = await commands.getAppSettings();
              const m = s.status === "ok" ? s.data.meetings : undefined;
              if (m)
                await commands.setMeetingSettings({
                  ...m,
                  summary_enabled: true,
                  llm_provider: provider,
                  cli_model: useModel,
                });
            } catch {
              // The set-up itself worked; the notes stay as they were.
            }
          }
          return r;
        });
      if (!run) {
        // The step is kept while no screen shows it (Back, then
        // forward); the listener is in place before the first event.
        run = (async (): Promise<SetUpResult> => {
          let unlisten: (() => void) | undefined;
          try {
            unlisten = await listen<LlmCliSetup>("llm-cli-setup", (e) => {
              const next = e.payload.provider === provider && stepOf(e.payload);
              if (next) runningSteps.set(provider, next);
            });
            const r = await commands.setUpLlmCli(provider, useModel);
            return r.status === "ok"
              ? { ok: true, cli: r.data }
              : { ok: false, error: r.error };
          } catch (e) {
            return { ok: false, error: String(e) };
          } finally {
            unlisten?.();
          }
        })();
        runningResults.set(provider, run);
        runningSteps.set(provider, { step: "starting" });
        setState({ step: "starting" });
        void run.then((r) => {
          runningResults.delete(provider);
          runningSteps.delete(provider);
          if (r.ok && r.cli.logged_in !== false) signedInBySetUp.add(provider);
        });
      }
      const r = await run;
      if (current.current === provider) setState(ended(r));
      return r.ok ? r.cli : null;
    },
    [provider],
  );
  return { state, start };
}

/** What happens when a CLI writes: where the transcript goes, who keeps
 * it, what Sokki doesn't see, and who takes over when it fails. */
export const CliConsentList: React.FC<{ provider: string }> = ({
  provider,
}) => {
  const { t } = useTranslation();
  const info = CLI_INFO[provider];
  // No Gemma in this build (Intel Macs): nothing takes over.
  const none = useNoBuiltinModel() === true;
  const item = (icon: React.ReactNode, text: string) => (
    <li className="flex gap-[9px] text-ink-2">
      <span className="mt-[2px] shrink-0 text-ink-3">{icon}</span>
      <span>{text}</span>
    </li>
  );
  return (
    <ul className="m-0 flex list-none flex-col gap-[7px] p-0 text-small leading-[1.45]">
      {item(
        <Cloud size={15} aria-hidden="true" />,
        t("meetings.lm.cli.consentAccount", {
          vendor: info.vendor,
          account: info.account,
        }),
      )}
      {item(
        <Lock size={15} aria-hidden="true" />,
        t("meetings.lm.cli.consentLocal"),
      )}
      {item(
        <Cpu size={15} aria-hidden="true" />,
        t(
          none
            ? "meetings.lm.cli.consentFallbackNone"
            : "meetings.lm.cli.consentFallback",
          { account: info.account },
        ),
      )}
    </ul>
  );
};

/** The consent card under a CLI's row: nothing changes until "Use …". */
export const CliConsent: React.FC<{
  provider: string;
  onUse: () => void;
  onCancel: () => void;
}> = ({ provider, onUse, onCancel }) => {
  const { t } = useTranslation();
  const keys = useKeyNames();
  const info = CLI_INFO[provider];
  return (
    <div
      className="ms-[46px] me-[14px] mt-[4px] mb-[8px] rounded-card border border-line bg-background px-4 py-[14px] text-small"
      onKeyDown={(e) => {
        if (e.key === "Escape") onCancel();
      }}
    >
      <b className="mb-[8px] block font-[650]">
        {t("meetings.lm.cli.consentTitle", {
          vendor: cliVendor(provider, t),
        })}
      </b>
      <CliConsentList provider={provider} />
      <div className="mt-[12px] flex items-center justify-end gap-[8px]">
        <Button variant="ghost" size="sm" onClick={onCancel}>
          <span className="inline-flex items-center gap-[6px]">
            {t("settings.models.cancel")}
            <Kbd>{keys.esc}</Kbd>
          </span>
        </Button>
        <Button variant="primary" size="sm" onClick={onUse} autoFocus>
          <span className="inline-flex items-center gap-[6px]">
            {t("meetings.lm.cli.use", { account: info.account })}
            <Kbd onFill>{keys.enter}</Kbd>
          </span>
        </Button>
      </div>
    </div>
  );
};

/** Picking a Claude or GPT model for the notes: where the transcript goes,
 * then "Nutzen" when its CLI is signed in, else "Einrichten": Sokki
 * installs the CLI and opens its sign-in. Nothing changes before. */
export const AccountConsent: React.FC<{
  provider: string;
  name: string;
  ready: boolean;
  onUse: () => void;
  onSetUp: () => void;
  onCancel: () => void;
}> = ({ provider, name, ready, onUse, onSetUp, onCancel }) => {
  const { t } = useTranslation();
  const keys = useKeyNames();
  const info = CLI_INFO[provider];
  return (
    <div
      className="ms-[46px] me-[14px] mt-[4px] mb-[8px] rounded-card border border-line bg-background px-4 py-[14px] text-small"
      onKeyDown={(e) => {
        if (e.key === "Escape") onCancel();
      }}
      data-account-consent={provider}
    >
      <b className="mb-[8px] block font-[650]">
        {t("meetings.lm.cli.consentTitle", {
          vendor: cliVendor(provider, t),
        })}
      </b>
      <CliConsentList provider={provider} />
      {!ready && (
        <p className="m-0 mt-[10px] text-ink-2">
          {t("notesPaths.setUpLine", { cli: info.name })}
        </p>
      )}
      <div className="mt-[12px] flex items-center justify-end gap-[8px]">
        <Button variant="ghost" size="sm" onClick={onCancel}>
          <span className="inline-flex items-center gap-[6px]">
            {t("settings.models.cancel")}
            <Kbd>{keys.esc}</Kbd>
          </span>
        </Button>
        <Button
          variant="primary"
          size="sm"
          onClick={ready ? onUse : onSetUp}
          autoFocus
        >
          <span className="inline-flex items-center gap-[6px]">
            {ready
              ? t("notesPaths.use", { name })
              : t("notesPaths.setUp", { name })}
            <Kbd onFill>{keys.enter}</Kbd>
          </span>
        </Button>
      </div>
    </div>
  );
};

/** Under a model being set up: install, sign-in in the browser (with its
 * address in case the browser didn't open), done or failed. Starts at
 * once; the notes switch to the model in the backend once signed in. */
export const AccountSetUp: React.FC<{
  provider: string;
  model: string;
  onDone: () => void;
}> = ({ provider, model, onDone }) => {
  const { t } = useTranslation();
  const { state, start } = useCliSetup(provider);
  const info = CLI_INFO[provider];
  useEffect(() => {
    void start(model).then((cli) => {
      if (cli && cli.logged_in !== false) onDone();
    });
    // Once per mount: the click that mounted it is the start.
  }, []);
  // Set up, but the CLI doesn't say it is signed in (no plan yet): the
  // notes stay as they were, and the row says why (shown like a failure).
  const stuck =
    state.step === "failed" ||
    (state.step === "done" && state.cli.logged_in === false);
  const line =
    (state.step === "done" && stuck) || copilotNoPlan(state)
      ? provider === "copilot_cli"
        ? t("onboarding.models.free.noCopilotPlan")
        : t("onboarding.models.free.notSignedIn", { account: info.account })
      : state.step === "installing"
        ? t("notesPaths.installing", { cli: info.name })
        : state.step === "signing_in"
          ? t("notesPaths.signingIn", { account: info.account })
          : state.step === "failed"
            ? t("notesPaths.failed", { cli: info.name })
            : t("notesPaths.starting");
  return (
    <div
      role="status"
      className={`ms-[46px] me-[14px] mt-[2px] mb-[10px] flex flex-wrap items-center gap-x-[10px] gap-y-[4px] text-small ${stuck ? "text-warning" : "text-ink-2"}`}
      data-account-setup={state.step}
    >
      {!stuck && (
        <span className="size-[12px] animate-spin rounded-full border-[1.5px] border-ink-3 border-t-transparent" />
      )}
      <span>{line}</span>
      {state.step === "signing_in" && state.url && (
        <button
          type="button"
          onClick={() => void openUrl(state.url!)}
          className="cursor-pointer text-logo-primary hover:underline"
        >
          {t("notesPaths.openLink")}
        </button>
      )}
      {stuck && (
        <>
          {copilotNoPlan(state) && provider === "copilot_cli" && (
            <button
              type="button"
              onClick={() =>
                void openUrl("https://github.com/settings/copilot")
              }
              className="cursor-pointer text-logo-primary hover:underline"
            >
              {t("onboarding.models.free.turnOnCopilot")}
            </button>
          )}
          {state.step === "failed" && !copilotNoPlan(state) && (
            <span className="w-full text-ink-3" title={state.error}>
              {state.error.split("\n")[0].slice(0, 160)}
            </span>
          )}
          <button
            type="button"
            onClick={() =>
              void start(model).then((cli) => {
                if (cli && cli.logged_in !== false) onDone();
              })
            }
            className="cursor-pointer text-logo-primary hover:underline"
          >
            {t("notesPaths.retry")}
          </button>
        </>
      )}
    </div>
  );
};

/** Claude Code's logins on this Mac (`claude_logins`): one per
 * subscription. `null` while looking; looked for only for Claude. */
export function useClaudeLogins(enabled: boolean) {
  const [logins, setLogins] = useState<ClaudeLogin[] | null>(null);
  const refresh = useCallback(async () => {
    if (!enabled) return;
    const r = await commands.claudeLogins();
    setLogins(r.status === "ok" ? (r.data ?? []) : []);
  }, [enabled]);
  useEffect(() => {
    void refresh();
  }, [refresh]);
  return { logins, refresh };
}

/** The name a login goes by: its address, else its folder. */
export const loginName = (l: ClaudeLogin) =>
  l.email ?? l.dir?.replace(/^\/Users\/[^/]+/, "~") ?? "~/.claude";

const planName = (plan: string | null) =>
  plan ? plan.charAt(0).toUpperCase() + plan.slice(1) : null;

/** Every Claude subscription on this Mac, the one that writes first
 * (design A, docs/design/cli-subscriptions.md): when one hits its limit,
 * the next one writes; Gemma only once all of them are at their limit. */
export const ClaudeLogins: React.FC<{ logins: ClaudeLogin[] }> = ({
  logins,
}) => {
  const { t, i18n } = useTranslation();
  const anyWrites = logins.some((l) => l.writing);
  return (
    <div data-claude-logins>
      <div className="mb-[5px] text-label text-ink-3">
        {t("meetings.lm.cli.accountsTitle")}
      </div>
      <ul className="m-0 flex list-none flex-col gap-[4px] p-0">
        {logins.map((l) => {
          const state = l.writing
            ? "writing"
            : l.logged_in === false
              ? "signed_out"
              : l.limited_until != null
                ? "limited"
                : "standby";
          const plan = planName(l.plan);
          return (
            <li
              key={l.dir ?? ""}
              data-claude-login={state}
              className="flex items-center gap-[8px]"
            >
              <span
                aria-hidden="true"
                className={`size-[7px] shrink-0 rounded-full ${
                  state === "writing"
                    ? "bg-moss"
                    : state === "limited"
                      ? "bg-warning"
                      : "bg-ink-3/50"
                }`}
              />
              <span
                className={`min-w-0 truncate ${state === "writing" ? "text-text" : "text-ink-2"}`}
              >
                {loginName(l)}
                {plan && <span className="text-ink-3"> · {plan}</span>}
              </span>
              <span
                className={`ms-auto shrink-0 ${state === "limited" ? "text-warning" : "text-ink-3"}`}
              >
                {state === "writing"
                  ? t("meetings.lm.cli.accountWrites")
                  : state === "limited"
                    ? t("meetings.lm.cli.accountLimited", {
                        time: formatResetTime(
                          l.limited_until ?? 0,
                          i18n.language,
                        ),
                      })
                    : state === "signed_out"
                      ? t("meetings.lm.cli.signedOut")
                      : anyWrites
                        ? t("meetings.lm.cli.accountStandby")
                        : ""}
              </span>
            </li>
          );
        })}
      </ul>
    </div>
  );
};

/** Under the selected CLI: its model, what it writes, and its state, with
 * the sign-in one click away when it is signed out. */
export const CliSelected: React.FC<{
  provider: string;
  model: string;
  /** The model switch; off where each model is its own row. */
  showModels?: boolean;
  onModel: (model: string) => void;
  onSignedIn: () => void;
}> = ({ provider, model, showModels = true, onModel, onSignedIn }) => {
  const { t, i18n } = useTranslation();
  const info = CLI_INFO[provider];
  const none = useNoBuiltinModel() === true;
  const tail = none ? "None" : "";
  const [status, setStatus] = useState<LlmStatus | null>(null);
  // Several Claude subscriptions: which one writes, which takes over.
  const { logins, refresh: refreshLogins } = useClaudeLogins(
    provider === "claude_cli",
  );
  const several = (logins?.length ?? 0) > 1;
  const refresh = useCallback(async () => {
    void refreshLogins();
    const r = await commands.meetingLlmStatus(false);
    if (r.status === "ok") setStatus(r.data);
  }, [refreshLogins]);
  useEffect(() => {
    void refresh();
  }, [provider, model, refresh]);
  // Back from Terminal: check again when the window gets the focus.
  useEffect(() => {
    const again = () => {
      void refresh();
      onSignedIn();
    };
    window.addEventListener("focus", again);
    return () => window.removeEventListener("focus", again);
  }, [refresh, onSignedIn]);

  const state = status?.state;
  const current = model || CLI_DEFAULT_MODEL[provider];
  return (
    <div className="ms-[46px] me-[14px] mt-[2px] mb-[10px] flex flex-col gap-[10px] text-small">
      {showModels && info.models.length > 1 && (
        <div>
          <div className="mb-[5px] text-label text-ink-3">
            {t("meetings.lm.cli.model")}
          </div>
          <div
            role="radiogroup"
            className="inline-flex rounded-[8px] bg-wash p-[2px]"
          >
            {info.models.map((o) => (
              <button
                key={o.value}
                role="radio"
                aria-checked={current === o.value}
                onClick={() => onModel(o.value)}
                className={`rounded-[6px] px-[10px] py-[3px] ${
                  current === o.value
                    ? "bg-line text-text"
                    : "text-ink-2 hover:text-text"
                }`}
              >
                {t(o.labelKey)}
              </button>
            ))}
          </div>
        </div>
      )}
      <p className="m-0 text-ink-3">{t("meetings.lm.cli.uses")}</p>
      {state === "ready" && (
        <span className="flex items-center gap-2 text-moss">
          <CheckCircle2 width={15} height={15} />
          {t("meetings.lm.cli.ready", { vendor: cliVendor(provider, t) })}
        </span>
      )}
      {NAME_CHECK_CLIS.includes(provider) && (
        <NameCheckSwitch name={info.name} vendor={cliVendor(provider, t)} />
      )}
      {(state === "logged_out" ||
        state === "no_cli" ||
        state === "limited") && (
        <div
          role="status"
          className="flex items-start gap-[10px] rounded-card border border-warning/40 bg-warning-wash px-3 py-[10px]"
        >
          <AlertTriangle
            size={15}
            className="mt-[2px] shrink-0 text-warning"
            aria-hidden="true"
          />
          <div className="flex flex-col gap-[8px]">
            <span>
              {state === "logged_out"
                ? t(`meetings.lm.cli.signedOutLine${tail}`, {
                    name: info.name,
                  })
                : state === "limited"
                  ? t(
                      `meetings.lm.cli.limitedLine${several ? "All" : ""}${tail}`,
                      {
                        name: info.name,
                        count: logins?.length ?? 1,
                        time: formatResetTime(
                          Number(status?.detail),
                          i18n.language,
                        ),
                      },
                    )
                  : t(`meetings.lm.cli.missing${tail}`, { name: info.name })}
            </span>
            <span className="flex items-center gap-[8px]">
              {state === "logged_out" && (
                <Button
                  size="sm"
                  variant="warning"
                  onClick={() => void commands.openCliLogin(provider)}
                >
                  {t("meetings.lm.cli.signIn")}
                </Button>
              )}
              {state === "limited" && (
                <Button
                  size="sm"
                  variant="warning"
                  onClick={async () => {
                    await commands.retryCliNow();
                    void refresh();
                  }}
                >
                  {t("meetings.lm.cli.tryNow")}
                </Button>
              )}
              <Button size="sm" variant="ghost" onClick={() => void refresh()}>
                {t("meetings.lm.recheck")}
              </Button>
            </span>
          </div>
        </div>
      )}
      {state === "error" && (
        <span className="select-text text-error">{status?.detail}</span>
      )}
      {several && logins && <ClaudeLogins logins={logins} />}
    </div>
  );
};
