import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  ArrowUp,
  Check,
  Loader2,
  Sparkles,
  SquareTerminal,
} from "lucide-react";
import {
  commands,
  type ChatMsg,
  type ChatReply,
  type WorkflowsView,
} from "@/bindings";
import { notify } from "@/stores/noticeStore";
import { Button } from "../../ui/Button";

/** "Lieber in deinem eigenen KI-Tool?": Sokki's skill for the person's
 * own AI tools, in one click. */
export const SkillHint: React.FC = () => {
  const { t } = useTranslation();
  const [done, setDone] = useState(false);
  const install = async () => {
    const r = await commands.workflowsInstallSkill();
    if (r.status === "ok") {
      setDone(true);
      notify({ title: t("workflows.skillDone") });
    } else notify({ title: r.error, level: "error" });
  };
  return (
    <p className="flex gap-2.5">
      <Sparkles size={14} className="shrink-0 mt-0.5" />
      <span>
        <b className="text-text font-semibold">{t("workflows.ownToolTitle")}</b>{" "}
        {t("workflows.ownTool")}{" "}
        {done ? (
          <span className="text-[#9fe0b4]">
            {t("workflows.skillInstalled")}
          </span>
        ) : (
          <button
            type="button"
            className="text-logo-primary hover:underline cursor-pointer"
            onClick={() => void install()}
            data-testid="workflows-skill"
          >
            {t("workflows.skillInstall")}
          </button>
        )}
      </span>
    </p>
  );
};

const SUGGESTIONS = ["s1", "s2", "s3", "s4"] as const;

/** The chat with the person's Claude Code or Codex: "Neuer Workflow", or,
 * in a workflow's panel (`about`, Robin 17.12.2026 2A), the same chat
 * about that workflow, under `head` (what it does, its history). */
export const ChatPanel: React.FC<{
  view: WorkflowsView;
  onDraft: (name: string) => void;
  onChanged: (v: WorkflowsView) => void;
  /** `TASKS_ID` or an own hook's name; null: a new workflow. */
  about?: string | null;
  /** Shown above the conversation, scrolling with it. */
  head?: React.ReactNode;
  /** What to ask about this workflow, as buttons. */
  suggestions?: string[];
}> = ({ view, onDraft, onChanged, about = null, head, suggestions }) => {
  const { t } = useTranslation();
  const installed = view.agents.filter((a) => a.installed);
  const [agent, setAgent] = useState(
    installed.find((a) => a.id === view.tasks.agent)?.id ??
      installed[0]?.id ??
      "claude",
  );
  const [msgs, setMsgs] = useState<(ChatMsg & { reply?: ChatReply })[]>([]);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [switchedOn, setSwitchedOn] = useState<string | null>(null);
  const endRef = useRef<HTMLDivElement>(null);
  const label = installed.find((a) => a.id === agent)?.label ?? "Claude Code";

  useEffect(() => {
    // Not on opening: the panel's head shows first.
    if (msgs.length || busy) endRef.current?.scrollIntoView({ block: "end" });
  }, [msgs, busy]);

  const send = async (what: string) => {
    const q = what.trim();
    if (!q || busy) return;
    const next = [...msgs, { role: "user", text: q }];
    setMsgs(next);
    setText("");
    setBusy(true);
    const r = await commands.workflowsChat(
      next.map(({ role, text }) => ({ role, text })),
      agent,
      about,
    );
    setBusy(false);
    if (r.status === "ok") {
      setMsgs([...next, { role: "agent", text: r.data.text, reply: r.data }]);
      if (r.data.card) onDraft(r.data.card.name);
    } else {
      setMsgs([
        ...next,
        { role: "agent", text: t("workflows.chatFailed", { error: r.error }) },
      ]);
    }
  };

  const switchOn = async (name: string) => {
    const r = await commands.workflowsSetHook(name, true);
    if (r.status === "ok") {
      setSwitchedOn(name);
      onChanged(r.data);
    } else notify({ title: r.error, level: "error" });
  };

  if (installed.length === 0) {
    return (
      <div className="flex-1 min-h-0 overflow-y-auto flex flex-col">
        {head}
        <div className="px-[18px] py-4 text-[13px] text-ink-2 flex flex-col gap-3">
          <p>{t("workflows.chatNoAgent")}</p>
          <SkillHint />
        </div>
      </div>
    );
  }

  return (
    <>
      <div className="flex-1 min-h-0 overflow-y-auto flex flex-col">
        {head}
        <div className="px-[18px] py-2 flex flex-col gap-3">
          {msgs.length === 0 && about !== null && suggestions && (
            <div className="flex flex-wrap gap-2" data-workflow-suggestions>
              {suggestions.map((s) => (
                <button
                  key={s}
                  type="button"
                  className="text-start rounded-full border border-line bg-wash px-3 py-1 text-[12.5px] hover:bg-line cursor-pointer"
                  onClick={() => void send(s)}
                >
                  {s}
                </button>
              ))}
            </div>
          )}
          {msgs.length === 0 && about === null && (
            <div className="flex flex-col gap-3 pt-6">
              <h2 className="text-[18px] font-bold leading-6">
                {t("workflows.chatEmptyTitle")}
              </h2>
              <p className="text-[13px] leading-[19px] text-ink-2">
                {t("workflows.chatEmpty", { agent: label })}
              </p>
              <div className="flex flex-col gap-2">
                {SUGGESTIONS.map((s) => (
                  <button
                    key={s}
                    type="button"
                    className="text-start rounded-lg border border-line bg-wash px-3 py-2 text-[13px] hover:bg-line cursor-pointer"
                    onClick={() => void send(t(`workflows.suggest.${s}`))}
                  >
                    {t(`workflows.suggest.${s}`)}
                  </button>
                ))}
              </div>
            </div>
          )}
          {msgs.map((m, i) =>
            m.role === "user" ? (
              <div
                key={i}
                className="self-end max-w-[320px] rounded-[14px_14px_4px_14px] bg-logo-primary/35 px-3.5 py-2.5 text-[13.5px] leading-5 select-text"
              >
                {m.text}
              </div>
            ) : (
              <div key={i} className="flex flex-col gap-2">
                <div className="flex items-center gap-1.5 text-[12px] font-semibold text-ink-3">
                  <SquareTerminal size={13} />
                  {m.reply?.agent ?? label}
                </div>
                <p className="text-[13px] leading-[19px] text-ink-2 select-text">
                  {m.text}
                </p>
                {m.reply?.card && (
                  <div
                    className="rounded-xl border border-line bg-wash p-3 flex flex-col gap-2.5"
                    data-testid="workflow-card"
                  >
                    <div className="flex items-center gap-2">
                      <span className="flex-1 text-[13.5px] font-semibold">
                        {m.reply.card.title}
                      </span>
                      {m.reply.card.tested && (
                        <span className="h-[22px] px-2 rounded-full bg-[#50c878]/15 text-[#9fe0b4] text-[11.5px] inline-flex items-center gap-1">
                          <Check size={11} />
                          {t("workflows.tested", {
                            s: Math.round(m.reply.seconds),
                          })}
                        </span>
                      )}
                    </div>
                    <dl className="grid grid-cols-[86px_1fr] gap-x-3 gap-y-1.5 text-[12.5px] leading-[18px]">
                      <dt className="text-ink-3">{t("workflows.when")}</dt>
                      <dd>{m.reply.card.when}</dd>
                      <dt className="text-ink-3">{t("workflows.then")}</dt>
                      <dd>{m.reply.card.then}</dd>
                      <dt className="text-ink-3">{t("workflows.test")}</dt>
                      <dd>{m.reply.card.test_summary}</dd>
                      <dt className="text-ink-3">{t("workflows.dataTo")}</dt>
                      <dd>
                        {m.reply.card.data_to.length
                          ? m.reply.card.data_to.join(", ")
                          : t("workflows.staysOnMac")}
                      </dd>
                    </dl>
                    <div className="flex justify-end">
                      {switchedOn === m.reply.card.name ? (
                        <span className="text-[12.5px] text-[#9fe0b4] inline-flex items-center gap-1">
                          <Check size={13} />
                          {t("workflows.isOn")}
                        </span>
                      ) : (
                        <Button
                          size="sm"
                          onClick={() => void switchOn(m.reply!.card!.name)}
                        >
                          {t("workflows.switchOn")}
                        </Button>
                      )}
                    </div>
                  </div>
                )}
              </div>
            ),
          )}
          {busy && (
            <div className="flex items-center gap-2 text-[12.5px] text-ink-3">
              <Loader2 size={14} className="animate-spin" />
              {t("workflows.building", { agent: label })}
            </div>
          )}
          <div ref={endRef} />
        </div>
      </div>
      <div className="px-[18px] pt-2.5 pb-4 flex flex-col gap-1.5">
        <form
          className="flex items-center gap-2 min-h-10 rounded-xl border border-line bg-wash ps-3.5 pe-2 py-1.5"
          onSubmit={(e) => {
            e.preventDefault();
            void send(text);
          }}
        >
          <input
            className="flex-1 bg-transparent text-[13.5px] outline-none placeholder:text-ink-3"
            placeholder={
              about !== null
                ? t("workflows.chatAbout")
                : msgs.length
                  ? t("workflows.chatChange")
                  : t("workflows.chatPlaceholder")
            }
            value={text}
            disabled={busy}
            onChange={(e) => setText(e.target.value)}
            data-testid="workflows-input"
            aria-label={
              about !== null
                ? t("workflows.chatAbout")
                : t("workflows.chatPlaceholder")
            }
          />
          <button
            type="submit"
            aria-label={t("workflows.send")}
            disabled={busy || !text.trim()}
            className="size-7 rounded-lg bg-[#3567cc] text-white grid place-items-center disabled:opacity-40 cursor-pointer"
          >
            <ArrowUp size={15} />
          </button>
        </form>
        <div className="flex items-center gap-2 text-[11.5px] text-ink-3">
          {installed.length > 1 ? (
            <select
              aria-label={t("workflows.agent")}
              className="bg-transparent cursor-pointer"
              value={agent}
              onChange={(e) => setAgent(e.target.value)}
            >
              {installed.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.label}
                </option>
              ))}
            </select>
          ) : (
            <span>{label}</span>
          )}
          <span>· {t("workflows.yourSubscription")}</span>
        </div>
      </div>
    </>
  );
};
