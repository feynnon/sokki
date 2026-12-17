import React, { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  Check,
  ChevronDown,
  ChevronRight,
  Circle,
  EyeOff,
  Heart,
  Lock,
  Minus,
  Sparkles,
  X,
} from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  commands,
  type FeedbackPart,
  type FeedbackReport,
  type FeedbackState,
  type FeedbackStep,
  type FeedbackUser,
} from "@/bindings";
import { SokkiMark } from "@/components/icons/SokkiLogo";
import { Dialog } from "@/components/ui/Dialog";
import { Button } from "@/components/ui/Button";
import { Spinner } from "@/components/ui/Spinner";
import { useFeedback } from "@/stores/feedbackStore";

/**
 * "Feedback" (design B, Robin 14.12.2026): describe, let Sokki look, see
 * every line, send. Rust gathers (src-tauri/src/feedback.rs); this only
 * shows it, and sends back exactly what the person left in.
 */
export const FeedbackSheet: React.FC = () => {
  const { t } = useTranslation();
  const { open, state, setOpen, reset } = useFeedback();
  const phase = state?.phase ?? "idle";

  // Closing while Sokki gathers keeps it going (the sidebar shows it);
  // closing the question is "Don't send".
  const close = () => {
    if (phase === "collecting" || phase === "sending") setOpen(false);
    else void reset();
  };

  if (!open) return null;
  let body: React.ReactNode;
  let title: React.ReactNode;
  let footer: React.ReactNode;
  if (phase === "collecting" && state) {
    ({ title, body, footer } = Collecting({ state, t, close }));
  } else if ((phase === "ready" || phase === "sending") && state) {
    return <Ask key={state.text + state.kind} state={state} onClose={close} />;
  } else if (phase === "sent" && state) {
    return <Sent state={state} onDone={() => void reset()} />;
  } else {
    return <Compose open={open} onClose={close} />;
  }
  return (
    <Dialog
      open={open}
      title={title}
      closeLabel={t("common.close")}
      onOpenChange={(o) => !o && close()}
      className="max-w-xl"
      footer={footer}
    >
      {body}
    </Dialog>
  );
};

function Compose({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  const start = useFeedback((s) => s.start);
  const [kind, setKind] = useState<"bug" | "wish">("bug");
  const [text, setText] = useState("");
  const ok = text.trim().length > 0;
  return (
    <Dialog
      open={open}
      title={t("sokki.feedback.title")}
      closeLabel={t("common.close")}
      onOpenChange={(o) => !o && onClose()}
      className="max-w-xl"
      footer={
        <>
          <Button variant="secondary" onClick={onClose}>
            {t("sokki.feedback.cancel")}
          </Button>
          <Button
            data-testid="feedback-start"
            className="inline-flex items-center gap-1.5"
            disabled={!ok}
            onClick={() => void start(kind, text)}
          >
            <Sparkles className="h-4 w-4" aria-hidden />
            {t("sokki.feedback.start")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3">
        <div
          role="radiogroup"
          className="inline-flex self-start rounded-lg bg-wash p-0.5 text-[13px]"
        >
          {(["bug", "wish"] as const).map((k) => (
            <button
              key={k}
              type="button"
              role="radio"
              aria-checked={kind === k}
              data-testid={`feedback-kind-${k}`}
              onClick={() => setKind(k)}
              className={`cursor-pointer rounded-md px-3 py-1 transition-colors ${
                kind === k
                  ? "bg-background text-text shadow-sm"
                  : "text-ink-2 hover:text-text"
              }`}
            >
              {t(`sokki.feedback.${k}`)}
            </button>
          ))}
        </div>
        <textarea
          data-testid="feedback-text"
          aria-label={t("sokki.feedback.yourWords")}
          autoFocus
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder={t(
            kind === "bug"
              ? "sokki.feedback.bugPlaceholder"
              : "sokki.feedback.wishPlaceholder",
          )}
          className="min-h-[120px] w-full resize-y rounded-lg border border-line-strong bg-background px-3 py-2 text-body focus:border-logo-primary focus:outline-none"
        />
        <p className="flex items-start gap-1.5 text-small text-ink-3">
          <Lock className="mt-0.5 h-3.5 w-3.5 shrink-0" aria-hidden />
          {t("sokki.feedback.intro")}
        </p>
      </div>
    </Dialog>
  );
}

function modelOf(state: FeedbackState): string | null {
  return state.steps.find((s) => s.key === "report")?.detail ?? null;
}

function Collecting({
  state,
  t,
  close,
}: {
  state: FeedbackState;
  t: ReturnType<typeof useTranslation>["t"];
  close: () => void;
}) {
  const model = modelOf(state);
  const bug = state.kind === "bug";
  // The look Robin liked (15.12.2026): sparkle, title, the model on the right.
  const title = (
    <span className="flex w-full items-center gap-2">
      <Sparkles className="h-4 w-4 shrink-0 text-logo-primary" aria-hidden />
      {bug
        ? t("sokki.feedback.lookingTitle")
        : t("sokki.feedback.gatheringTitle")}
      {model && model !== "waiting" && (
        <span className="ms-auto text-small font-normal text-ink-3">
          {t("sokki.feedback.onThisComputer", { model })}
        </span>
      )}
    </span>
  );
  const body = (
    <div className="flex flex-col gap-3" data-testid="feedback-steps">
      <p className="-mt-1 text-small text-ink-2">
        {bug
          ? t("sokki.feedback.lookingIntro")
          : t("sokki.feedback.gatheringIntro")}
      </p>
      <blockquote className="border-s-2 border-line-strong ps-3 text-small italic text-ink-2">
        {state.text}
      </blockquote>
      <ul className="flex flex-col">
        {state.steps.map((s) => (
          <StepRow key={s.key} step={s} t={t} />
        ))}
      </ul>
      <p className="flex items-start gap-1.5 text-small text-ink-3">
        <Lock className="mt-0.5 h-3.5 w-3.5 shrink-0" aria-hidden />
        {t("sokki.feedback.readsOnly")}
      </p>
    </div>
  );
  const footer = (
    <Button data-testid="feedback-background" onClick={close}>
      {t("sokki.feedback.background")}
    </Button>
  );
  return { title, body, footer };
}

function StepRow({
  step,
  t,
}: {
  step: FeedbackStep;
  t: ReturnType<typeof useTranslation>["t"];
}) {
  const icon =
    step.state === "done" ? (
      <Check className="h-4 w-4 text-moss" strokeWidth={2.5} aria-hidden />
    ) : step.state === "running" ? (
      <Spinner className="h-4 w-4" />
    ) : step.state === "skipped" ? (
      <Minus className="h-4 w-4 text-ink-3" aria-hidden />
    ) : (
      <Circle className="h-4 w-4 text-line-strong" aria-hidden />
    );
  let detail: string | null = null;
  if (step.key === "report") {
    if (step.state === "running" && step.detail === "waiting")
      detail = t("sokki.feedback.waiting");
  } else if (step.state === "done" && step.count !== null) {
    detail = t("sokki.feedback.lines", { count: step.count });
  }
  return (
    <li
      data-step={step.key}
      data-state={step.state}
      className={`flex items-center gap-2.5 py-1 text-body ${
        step.state === "waiting" ? "text-ink-3" : "text-text"
      }`}
    >
      <span className="flex h-4 w-4 items-center justify-center">{icon}</span>
      <span>{t(`sokki.feedback.step.${step.key}`)}</span>
      {detail && (
        <span className="ms-auto text-small text-ink-3">{detail}</span>
      )}
    </li>
  );
}

function monthName(since: string, lang: string): string {
  const [y, m] = since.split("-").map(Number);
  if (!y || !m) return since;
  return new Intl.DateTimeFormat(lang, {
    month: "short",
    year: "numeric",
  }).format(new Date(y, m - 1, 1));
}

/** sokki.org/sponsor/, with a bounty credit in the fragment if there is one. */
async function openSponsor(source: string) {
  const url = await commands.sponsorUrl(source);
  void openUrl(url || `https://sokki.org/sponsor/?s=${source}`);
}

/** "15 €" / "€15" in the app's language; cents only when there are some. */
function euros(n: number, lang: string): string {
  return new Intl.NumberFormat(lang, {
    style: "currency",
    currency: "EUR",
    maximumFractionDigits: Number.isInteger(n) ? 0 : 2,
    minimumFractionDigits: Number.isInteger(n) ? 0 : 2,
  }).format(n);
}

function SentAlong() {
  const { t } = useTranslation();
  return (
    <span className="ms-auto flex shrink-0 items-center gap-1 text-small text-moss">
      <Check className="h-3.5 w-3.5" strokeWidth={2.5} aria-hidden />
      {t("sokki.feedback.sentAlong")}
    </span>
  );
}

/**
 * Supporters' badge: shown proudly, always sent (Robin 15.12.2026), so
 * people see their support counts.
 */
function SupporterBadge({ tier, since }: { tier: string; since: string }) {
  const { t, i18n } = useTranslation();
  return (
    <div
      data-testid="feedback-supporter"
      className="flex flex-col gap-0.5 rounded-xl border px-3 py-2"
      style={{
        borderColor: "color-mix(in srgb, #db61a2 45%, transparent)",
        background:
          "linear-gradient(100deg, color-mix(in srgb, #db61a2 14%, transparent), color-mix(in srgb, var(--color-logo-primary) 12%, transparent))",
        boxShadow: "0 0 18px color-mix(in srgb, #db61a2 22%, transparent)",
      }}
    >
      <div className="flex items-center gap-2.5">
        <Heart
          className="h-4 w-4 shrink-0"
          fill="#db61a2"
          stroke="#db61a2"
          aria-hidden
        />
        <span className="text-body font-semibold">
          {t(`sokki.feedback.supporter.${tier}`, {
            defaultValue: t("sokki.feedback.supporter.supporter"),
          })}
        </span>
        {since && (
          <span className="text-small text-ink-2">
            {t("sokki.feedback.supporter.since", {
              date: monthName(since, i18n.language),
            })}
          </span>
        )}
        <SentAlong />
      </div>
      <p className="ps-[26px] text-small text-ink-2">
        {t(`sokki.feedback.supporter.note.${tier}`, {
          defaultValue: t("sokki.feedback.supporter.note.supporter"),
        })}
      </p>
    </div>
  );
}

/** Everyone else's badge: how long and how much they use Sokki. */
function UserBadge({ user, sent }: { user: FeedbackUser; sent: boolean }) {
  const { t, i18n } = useTranslation();
  const hours = new Intl.NumberFormat(i18n.language, {
    maximumFractionDigits: 1,
  }).format(user.hours);
  return (
    <div
      data-testid="feedback-user"
      className="flex flex-col gap-0.5 rounded-xl border border-line bg-wash px-3 py-2"
    >
      <div className="flex items-center gap-2.5">
        <SokkiMark size={16} className="shrink-0" />
        <span className="truncate text-body font-semibold">
          {user.since
            ? t("sokki.feedback.user.since", {
                date: monthName(user.since, i18n.language),
              })
            : t("sokki.feedback.user.plain")}
        </span>
        {sent && <SentAlong />}
      </div>
      <p className="ps-[26px] text-small text-ink-2">
        {t("sokki.feedback.user.meetings", { count: user.meetings })}
        {" · "}
        {t("sokki.feedback.user.hours", { hours })}
      </p>
      <p className="ps-[26px] text-small text-ink-2">
        {t("sokki.feedback.user.note")}
      </p>
    </div>
  );
}

/**
 * Design D (Robin 16.12.2026: "der softe Hinweis finde ich gut"): under a
 * non-supporter's badge, one quiet line about the tiers and a button.
 * Supporters see only their badge.
 */
function SupportHint() {
  const { t } = useTranslation();
  return (
    <div
      data-testid="feedback-hint"
      className="flex items-center gap-3 rounded-xl border border-dashed border-line-strong px-3 py-2.5"
    >
      <p className="min-w-0 flex-1 text-small text-ink-2">
        {t("sokki.feedback.hint.text")}
      </p>
      <Button
        variant="secondary"
        className="inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap"
        onClick={() => void openSponsor("feedback")}
      >
        <Heart className="h-3.5 w-3.5 text-[#db61a2]" aria-hidden />
        {t("sokki.feedback.hint.button")}
      </Button>
    </div>
  );
}

const BOUNTIES = [2, 5, 10] as const;
/**
 * The tiers in euros (sokki.org/sponsor/, sokki_engine::supporter::TIERS):
 * bounties count toward them.
 */
const TIERS = [
  { key: "supporter", name: "Supporter", euros: 15 },
  { key: "community", name: "Community", euros: 29 },
  { key: "patron", name: "Patron", euros: 59 },
] as const;
const TOP = TIERS[TIERS.length - 1].euros;

/**
 * How far someone is on the way to Patron (Robin 16.12.2026: "sowas wie
 * ein Progress bar richtung patreon"): pink for what they gave, the
 * accent for the bounty they are about to add, marks at each tier.
 */
function GivenBar({ given, adding }: { given: number; adding: number }) {
  const { t, i18n } = useTranslation();
  const pct = (e: number) => `${Math.min(100, (e / TOP) * 100)}%`;
  const total = given + adding;
  return (
    <div data-testid="feedback-bar" className="flex flex-col gap-1">
      <div
        role="meter"
        aria-label={t("sokki.feedback.bar.label")}
        aria-valuemin={0}
        aria-valuemax={TOP}
        aria-valuenow={given}
        className="relative h-1.5 rounded-full bg-line"
      >
        <div
          className="absolute inset-y-0 start-0 rounded-full bg-logo-primary/70 transition-[width]"
          style={{ width: pct(total) }}
        />
        <div
          className="absolute inset-y-0 start-0 rounded-full transition-[width]"
          style={{ width: pct(given), background: "#db61a2" }}
        />
        {TIERS.slice(0, -1).map((tier) => (
          <span
            key={tier.key}
            className="absolute -top-0.5 h-2.5 w-0.5 -translate-x-1/2 rounded-full bg-ink-3"
            style={{ left: pct(tier.euros) }}
          />
        ))}
      </div>
      <div className="relative h-4 text-[11px] leading-4">
        {TIERS.map((tier, i) => (
          <span
            key={tier.key}
            className={`absolute whitespace-nowrap ${
              i === TIERS.length - 1 ? "-translate-x-full" : "-translate-x-1/2"
            } ${total >= tier.euros ? "text-text" : "text-ink-3"}`}
            style={{ left: pct(tier.euros) }}
          >
            {tier.name} {euros(tier.euros, i18n.language)}
          </span>
        ))}
      </div>
    </div>
  );
}

/** The line under the bar: so far, with the chosen bounty, to the next tier. */
function barLine(
  given: number,
  adding: number,
  t: ReturnType<typeof useTranslation>["t"],
  eur: (n: number) => string,
  soFar = true,
): string {
  const total = given + adding;
  const next = TIERS.find((tier) => tier.euros > total);
  if (!adding && !next) return t("sokki.feedback.bar.patron");
  let head = "";
  if (given > 0 && adding)
    head = t("sokki.feedback.bar.soFarWith", {
      given: eur(given),
      amount: eur(adding),
      total: eur(total),
    });
  else if (given > 0 && soFar)
    head = t("sokki.feedback.bar.soFar", { given: eur(given) });
  else if (adding) head = t("sokki.feedback.bar.with", { amount: eur(adding) });
  if (!next) return head;
  const left = { left: eur(next.euros - total), tier: next.name };
  return head
    ? `${head}, ${t("sokki.feedback.bar.left", left)}`
    : t("sokki.feedback.bar.leftStart", left);
}

/**
 * Sent. Someone who gave nothing yet may put a bounty on the ticket (Robin
 * 16.12.2026: "ab 2 Euro, 5 Euro, 10 Euro", "zählt zu den Supporter
 * tiers"). Paid in the browser; Rust notices the payment by itself
 * (feedback_bounty_start) and the store polls while it waits.
 */
function Sent({ state, onDone }: { state: FeedbackState; onDone: () => void }) {
  const { t, i18n } = useTranslation();
  const startBounty = useFeedback((s) => s.bounty);
  const [chosen, setChosen] = useState<number | null>(null);
  const bounty = state.bounty;
  // After every sent ticket, to everyone (Robin 16.12.2026: "nein, immer").
  const asking = !bounty || bounty.phase === "failed";
  const ref = state.sent_ref ?? "";
  const eur = (n: number) => euros(n, i18n.language);
  const given = state.given / 100;

  let box: React.ReactNode = null;
  if (bounty?.phase === "paying") {
    box = (
      <div
        data-testid="feedback-bounty"
        data-state="paying"
        className="flex items-center gap-3 rounded-xl border border-line bg-wash px-3 py-2.5"
      >
        <Spinner className="h-4 w-4 shrink-0" />
        <p className="min-w-0 flex-1 text-small text-ink-2">
          {t("sokki.feedback.bounty.paying")}
        </p>
        <button
          type="button"
          onClick={() => void commands.feedbackBountyReopen()}
          className="shrink-0 cursor-pointer whitespace-nowrap text-small text-accent-ink hover:underline"
        >
          {t("sokki.feedback.bounty.reopen")}
        </button>
      </div>
    );
  } else if (bounty?.phase === "paid") {
    box = (
      <div
        data-testid="feedback-bounty"
        data-state="paid"
        className="flex flex-col gap-2.5 rounded-xl border px-3.5 py-3 text-body"
        style={{
          borderColor: "color-mix(in srgb, #db61a2 45%, transparent)",
          background: "color-mix(in srgb, #db61a2 10%, transparent)",
        }}
      >
        <p className="flex items-start gap-2.5">
          <Check
            className="mt-0.5 h-4 w-4 shrink-0 text-moss"
            strokeWidth={2.5}
            aria-hidden
          />
          {t("sokki.feedback.bounty.paid", { amount: eur(bounty.euros), ref })}
        </p>
        <div className="flex flex-col gap-1 ps-[26px]">
          <GivenBar given={given} adding={0} />
          <p className="text-small text-ink-2" data-testid="feedback-bar-line">
            {barLine(given, 0, t, eur, false)}
          </p>
        </div>
      </div>
    );
  } else if (asking) {
    box = (
      <div
        data-testid="feedback-bounty"
        data-state={bounty?.phase ?? "ask"}
        className="flex flex-col gap-3 rounded-xl border border-line bg-wash px-3.5 py-3"
      >
        <div className="flex items-start gap-2.5">
          <Heart
            className="mt-0.5 h-4 w-4 shrink-0"
            fill="#db61a2"
            stroke="#db61a2"
            aria-hidden
          />
          <div className="flex flex-col gap-0.5">
            <span className="text-body font-semibold">
              {t("sokki.feedback.bounty.title")}
            </span>
            <span className="text-small text-ink-2">
              {t(
                given >= 15
                  ? "sokki.feedback.bounty.bodyTier"
                  : "sokki.feedback.bounty.body",
              )}
            </span>
          </div>
        </div>
        <div
          role="radiogroup"
          aria-label={t("sokki.feedback.bounty.amounts")}
          className="flex gap-2 ps-[26px]"
        >
          {BOUNTIES.map((n) => (
            <button
              key={n}
              type="button"
              role="radio"
              aria-checked={chosen === n}
              onClick={() => setChosen(n)}
              className={`min-w-[64px] cursor-pointer rounded-lg border px-3 py-1.5 text-body font-semibold tabular-nums transition-colors ${
                chosen === n
                  ? "border-logo-primary bg-logo-primary/20 text-text"
                  : "border-line-strong bg-background text-ink-2 hover:border-logo-primary hover:text-text"
              }`}
            >
              {eur(n)}
            </button>
          ))}
        </div>
        <div className="flex flex-col gap-1 ps-[26px]">
          <GivenBar given={given} adding={chosen ?? 0} />
          <p className="text-small text-ink-2" data-testid="feedback-bar-line">
            {barLine(given, chosen ?? 0, t, eur)}
          </p>
        </div>
        {bounty?.phase === "failed" && (
          <p className="ps-[26px] text-small text-warning">
            {t("sokki.feedback.bounty.failed")}
          </p>
        )}
      </div>
    );
  }

  const footer = asking ? (
    <>
      <Button variant="secondary" onClick={onDone}>
        {t("sokki.feedback.bounty.noThanks")}
      </Button>
      <Button
        data-testid="feedback-bounty-send"
        className="inline-flex items-center gap-1.5"
        disabled={chosen === null}
        onClick={() => chosen !== null && void startBounty(chosen)}
      >
        <Heart className="h-4 w-4" aria-hidden />
        {chosen === null
          ? t("sokki.feedback.bounty.send")
          : bounty?.phase === "failed"
            ? `${t("sokki.feedback.bounty.retry")} · ${eur(chosen)}`
            : t("sokki.feedback.bounty.sendAmount", { amount: eur(chosen) })}
      </Button>
    </>
  ) : (
    <Button onClick={onDone}>{t("sokki.feedback.done")}</Button>
  );

  return (
    <Dialog
      open
      title={t("sokki.feedback.sentTitle", { ref })}
      closeLabel={t("common.close")}
      onOpenChange={(o) => !o && onDone()}
      className="max-w-xl"
      footer={footer}
    >
      <div
        className="flex flex-col gap-3 text-body"
        data-testid="feedback-sent"
      >
        <p>{t("sokki.feedback.sentBody")}</p>
        {state.supporter && (
          <p className="text-ink-2">{t("sokki.feedback.sentSupporter")}</p>
        )}
        {box}
      </div>
    </Dialog>
  );
}

function Ask({
  state,
  onClose,
}: {
  state: FeedbackState;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const set = useFeedback((s) => s.set);
  const [text, setText] = useState(state.text);
  const [report, setReport] = useState<FeedbackReport | null>(state.report);
  const [parts, setParts] = useState<FeedbackPart[]>(state.parts);
  const [off, setOff] = useState<Set<string>>(new Set());
  const [error, setError] = useState<string | null>(null);
  const sending = state.phase === "sending";

  useEffect(() => setError(state.error), [state.error]);

  const send = async () => {
    set({ ...state, phase: "sending" });
    const r = await commands.feedbackSend(
      text,
      report,
      parts.filter((p) => !off.has(p.key) && p.lines.length > 0),
    );
    if (r.status === "ok") {
      set({ ...state, phase: "sent", sent_ref: r.data });
    } else {
      set({ ...state, phase: "ready", error: r.error });
      setError(r.error);
    }
  };

  const removeLine = (key: string, i: number) =>
    setParts((ps) =>
      ps.map((p) =>
        p.key === key
          ? {
              ...p,
              lines: p.lines.filter((_, j) => j !== i),
              relevant: i < p.relevant ? p.relevant - 1 : p.relevant,
            }
          : p,
      ),
    );

  const shown = useMemo(() => parts.filter((p) => p.lines.length > 0), [parts]);

  return (
    <Dialog
      open
      title={t("sokki.feedback.askTitle")}
      description={
        state.kind === "bug"
          ? t("sokki.feedback.askIntro")
          : t("sokki.feedback.askIntroWish")
      }
      closeLabel={t("common.close")}
      onOpenChange={(o) => !o && !sending && onClose()}
      className="max-w-2xl"
      footer={
        <div className="flex w-full items-center gap-2">
          {error && (
            <span className="me-auto text-small text-error">
              {t("sokki.feedback.failed", { error })}
            </span>
          )}
          <Button
            variant="secondary"
            className={error ? "" : "ms-auto"}
            onClick={onClose}
            disabled={sending}
          >
            {t("sokki.feedback.dontSend")}
          </Button>
          <Button
            data-testid="feedback-send"
            onClick={() => void send()}
            disabled={sending || !text.trim()}
          >
            {sending ? t("sokki.feedback.sending") : t("sokki.feedback.send")}
          </Button>
        </div>
      }
    >
      <div className="flex flex-col gap-3" data-testid="feedback-ask">
        {state.supporter ? (
          <SupporterBadge
            tier={state.supporter.tier}
            since={state.supporter.since}
          />
        ) : (
          state.user && (
            <UserBadge
              user={state.user}
              sent={
                !off.has("usage") &&
                parts.some((p) => p.key === "usage" && p.lines.length > 0)
              }
            />
          )
        )}
        {!state.supporter && <SupportHint />}
        <Field label={t("sokki.feedback.yourWords")}>
          <textarea
            value={text}
            onChange={(e) => setText(e.target.value)}
            className="min-h-[64px] w-full resize-y rounded-lg border border-line bg-background px-3 py-2 text-body focus:border-logo-primary focus:outline-none"
          />
        </Field>
        {state.kind === "bug" && report && (
          <div
            className="flex flex-col gap-2 rounded-xl border border-line bg-wash px-3 py-2.5"
            data-testid="feedback-report"
          >
            <div className="flex items-baseline gap-2">
              <span className="text-small font-semibold">
                {t("sokki.feedback.report")}
              </span>
              <span className="text-[12px] text-ink-3">
                {t("sokki.feedback.writtenBy", { model: state.written_by })}
              </span>
              <button
                type="button"
                aria-label={t("sokki.feedback.remove")}
                onClick={() => setReport(null)}
                className="ms-auto cursor-pointer rounded p-0.5 text-ink-3 hover:bg-wash hover:text-text"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
            <input
              aria-label={t("sokki.feedback.reportTitle")}
              value={report.title}
              onChange={(e) => setReport({ ...report, title: e.target.value })}
              className="w-full rounded-md border border-transparent bg-transparent px-1 text-body font-semibold hover:border-line focus:border-logo-primary focus:outline-none"
            />
            <textarea
              aria-label={t("sokki.feedback.reportSummary")}
              value={report.summary}
              onChange={(e) =>
                setReport({ ...report, summary: e.target.value })
              }
              rows={Math.min(8, Math.ceil(report.summary.length / 68) + 1)}
              className="w-full resize-y rounded-md border border-transparent bg-transparent px-1 text-body leading-[1.45] hover:border-line focus:border-logo-primary focus:outline-none"
            />
            {report.steps.length > 0 && (
              <ol className="list-decimal ps-6 text-small text-ink-2">
                {report.steps.map((s, i) => (
                  <li key={i}>{s}</li>
                ))}
              </ol>
            )}
          </div>
        )}
        {state.kind === "bug" && !state.report && state.no_report && (
          <p className="text-small text-ink-2" data-testid="feedback-no-report">
            {t(`sokki.feedback.noReport.${state.no_report}`, {
              defaultValue: t("sokki.feedback.noReport.failed"),
            })}
          </p>
        )}
        <div className="flex flex-col divide-y divide-line rounded-xl border border-line">
          {shown.map((p) => (
            <PartRow
              key={p.key}
              part={p}
              on={!off.has(p.key)}
              onToggle={() =>
                setOff((s) => {
                  const n = new Set(s);
                  if (n.has(p.key)) n.delete(p.key);
                  else n.add(p.key);
                  return n;
                })
              }
              onRemove={(i) => removeLine(p.key, i)}
            />
          ))}
        </div>
        <p className="flex items-start gap-1.5 text-small text-ink-3">
          <EyeOff className="mt-0.5 h-3.5 w-3.5 shrink-0" aria-hidden />
          {t("sokki.feedback.never")}
        </p>
        <p className="flex items-start gap-1.5 text-small text-ink-3">
          <Lock className="mt-0.5 h-3.5 w-3.5 shrink-0" aria-hidden />
          {t("sokki.feedback.where")}
        </p>
      </div>
    </Dialog>
  );
}

function Field({
  label,
  children,
}: {
  label: string;
  children: React.ReactNode;
}) {
  return (
    <label className="flex flex-col gap-1">
      <span className="text-small font-semibold">{label}</span>
      {children}
    </label>
  );
}

function PartRow({
  part,
  on,
  onToggle,
  onRemove,
}: {
  part: FeedbackPart;
  on: boolean;
  onToggle: () => void;
  onRemove: (i: number) => void;
}) {
  const { t } = useTranslation();
  const [expanded, setExpanded] = useState(part.relevant > 0);
  const Chevron = expanded ? ChevronDown : ChevronRight;
  const mono = part.key === "log" || part.key === "notices";
  return (
    <div data-part={part.key} className="px-3 py-2">
      <div className="flex items-center gap-2">
        <input
          type="checkbox"
          checked={on}
          onChange={onToggle}
          aria-label={t(`sokki.feedback.part.${part.key}`)}
          className="accent-[var(--color-logo-primary)]"
        />
        <button
          type="button"
          onClick={() => setExpanded((v) => !v)}
          className={`flex flex-1 cursor-pointer items-center gap-1.5 text-start text-body ${
            on ? "text-text" : "text-ink-3 line-through"
          }`}
          aria-expanded={expanded}
        >
          <Chevron className="h-3.5 w-3.5 text-ink-3" aria-hidden />
          {t(`sokki.feedback.part.${part.key}`)}
          <span className="ms-auto text-small text-ink-3">
            {t("sokki.feedback.lines", { count: part.lines.length })}
          </span>
        </button>
      </div>
      {expanded && on && (
        <ul
          className={`mt-1.5 flex flex-col gap-0.5 ps-6 ${
            mono ? "font-mono text-[11px]" : "text-small"
          } text-ink-2`}
        >
          {part.lines.map((l, i) => (
            <li
              key={`${i}-${l}`}
              className={`group flex items-start gap-2 rounded px-1 py-0.5 ${
                i < part.relevant ? "bg-logo-primary/10" : ""
              }`}
            >
              <span className="min-w-0 flex-1 break-words">{l}</span>
              {i < part.relevant && (
                <span className="shrink-0 font-sans text-[11px] text-accent-ink">
                  {t("sokki.feedback.fits")}
                </span>
              )}
              <button
                type="button"
                aria-label={t("sokki.feedback.remove")}
                onClick={() => onRemove(i)}
                className="shrink-0 cursor-pointer rounded p-0.5 text-ink-3 opacity-60 hover:bg-wash hover:text-text group-hover:opacity-100"
              >
                <X className="h-3 w-3" />
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
