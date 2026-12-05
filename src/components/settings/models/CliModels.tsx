import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { AlertTriangle, CheckCircle2, Cloud, Cpu, Lock } from "lucide-react";
import { commands, type FoundLlmCli, type LlmStatus } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Kbd, useKeyNames } from "@/components/ui/Kbd";
import { formatResetTime } from "@/lib/utils/format";
import { useNoBuiltinModel } from "@/hooks/useSummaryModel";

/** The coding CLIs Sokki can use as its language model, by provider id
 * (`CLI_PROVIDERS` in crates/sokki-engine/src/llm.rs). `models`: the
 * choices offered; "" is the CLI's own default. */
export const CLI_INFO: Record<
  string,
  {
    name: string;
    account: string;
    vendor: string;
    lineKey: string;
    models: { value: string; labelKey: string }[];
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
};

/** Sokki's default model per CLI (`default_cli_model`). */
export const CLI_DEFAULT_MODEL: Record<string, string> = {
  claude_cli: "opus",
  codex_cli: "",
};

export const isCli = (provider: string) => provider in CLI_INFO;

/** The CLIs on this Mac with their login state; `null` while looking. */
export function useFoundClis(enabled = true) {
  const [found, setFound] = useState<FoundLlmCli[] | null>(null);
  const refresh = useCallback(async () => {
    const r = await commands.findLlmClis();
    setFound(r.status === "ok" ? r.data : []);
  }, []);
  // `enabled`: looked for only when needed (a meeting card asks only while
  // its summary waits).
  useEffect(() => {
    if (enabled) void refresh();
  }, [refresh, enabled]);
  return { found, refresh };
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
        {t("meetings.lm.cli.consentTitle", { vendor: info.vendor })}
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

/** Under the selected CLI: its model, what it writes, and its state, with
 * the sign-in one click away when it is signed out. */
export const CliSelected: React.FC<{
  provider: string;
  model: string;
  onModel: (model: string) => void;
  onSignedIn: () => void;
}> = ({ provider, model, onModel, onSignedIn }) => {
  const { t, i18n } = useTranslation();
  const info = CLI_INFO[provider];
  const none = useNoBuiltinModel() === true;
  const tail = none ? "None" : "";
  const [status, setStatus] = useState<LlmStatus | null>(null);
  const refresh = useCallback(async () => {
    const r = await commands.meetingLlmStatus(false);
    if (r.status === "ok") setStatus(r.data);
  }, []);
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
      {info.models.length > 1 && (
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
          {t("meetings.lm.cli.ready", { vendor: info.vendor })}
        </span>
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
                  ? t(`meetings.lm.cli.limitedLine${tail}`, {
                      name: info.name,
                      time: formatResetTime(
                        Number(status?.detail),
                        i18n.language,
                      ),
                    })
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
    </div>
  );
};
