import React, { useEffect, useState } from "react";
import ReactDOM from "react-dom/client";
import { useTranslation } from "react-i18next";
import { Mic, Monitor, Settings, Video } from "lucide-react";
import "@/i18n";
import { commands } from "@/bindings";
import { SokkiMark } from "@/components/icons/SokkiLogo";
import appIcon from "@/assets/sokki-app-icon.png";
import "./prompt.css";

const params = new URLSearchParams(window.location.search);
const kindParam = params.get("kind");
const kind =
  kindParam === "ended" || kindParam === "auto" || kindParam === "reminder"
    ? kindParam
    : "started";
const app = params.get("app") ?? "";
const offerScreen = params.get("screen") === "1";
/** "Call ended": seconds until Sokki stops by itself (meeting/detect.rs). */
const stopSecs = Number(params.get("secs") ?? "0");

const answer = (value: string) => void commands.meetingPromptAnswer(value);

/**
 * A meeting started by itself (canvas M2.2): one line like a macOS
 * notification, with an Auto-Start switch and an X over the corner that
 * shows with the mouse. The pill shows the recording, so nothing here says
 * it goes on. The switch flips at once and answers "off" a moment later,
 * so the user sees it go off; the X answers "close".
 */
const AutoCard: React.FC = () => {
  const { t } = useTranslation();
  const [on, setOn] = useState(true);
  const turnOff = () => {
    if (!on) return;
    setOn(false);
    window.setTimeout(() => answer("off"), 700);
  };
  return (
    <div className="auto-stage">
      <div className="auto-card" role="dialog" aria-labelledby="prompt-title">
        <button
          type="button"
          className="auto-close"
          aria-label={t("meetings.prompt.close")}
          onClick={() => answer("close")}
        >
          <svg width="9" height="9" viewBox="0 0 24 24" aria-hidden>
            <path
              d="M6 6l12 12M18 6 6 18"
              stroke="currentColor"
              strokeWidth="3.2"
              strokeLinecap="round"
            />
          </svg>
        </button>
        <span className="auto-icon" aria-hidden>
          <SokkiMark size={18} />
        </span>
        <span className="auto-title" id="prompt-title">
          {t("meetings.prompt.autoTitle")}
        </span>
        <button
          type="button"
          className="auto-switch"
          role="switch"
          aria-checked={on}
          onClick={turnOff}
        >
          {t("meetings.prompt.autoSwitch")}
          <span className="track" aria-hidden>
            <span className="knob" />
          </span>
        </button>
      </div>
    </div>
  );
};

/** One meeting in the reminder, as meeting/reminder.rs sends it. */
type ReminderRow = {
  key: string;
  title: string;
  /** Unix seconds. */
  start: number;
  end: number;
  /** "Zoom", "Meet", "Teams" …; null: in person, the button only records. */
  service: string | null;
};

const readRows = (): ReminderRow[] => {
  try {
    const rows = JSON.parse(params.get("rows") ?? "[]");
    return Array.isArray(rows) ? (rows as ReminderRow[]) : [];
  } catch {
    return [];
  }
};

const act = (key: string, action: string) =>
  void commands.meetingReminderAction(key, action);

/** "10:00 – 10:30" in the app's language. */
const clock = (s: number, locale: string) =>
  new Date(s * 1000).toLocaleTimeString(locale, {
    hour: "2-digit",
    minute: "2-digit",
  });

/**
 * The reminder one minute before a calendar meeting (canvas 1N, Robin's
 * pick 2026-11-29): a compact row per meeting with the Sokki mark, time and
 * title, a gear to its switch in Settings, and one button. With a call link
 * the button names the service and joins it, recording; in person it says
 * "Record"; its screen half (canvas 1U) records the screen too. Once the meeting has begun, the time says how long it still
 * goes and a thin bar fills from start to end. The X shows with the mouse.
 */
const Reminder: React.FC = () => {
  const { t, i18n } = useTranslation();
  const [rows] = useState(readRows);
  const [now, setNow] = useState(() => Date.now() / 1000);
  // Clicked rows go at once; the window follows from Rust.
  const [gone, setGone] = useState<string[]>([]);
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now() / 1000), 5000);
    return () => window.clearInterval(id);
  }, []);
  const click = (key: string, action: string) => {
    setGone((g) => [...g, key]);
    act(key, action);
  };
  return (
    <div className="reminder-stage">
      {rows
        .filter((r) => !gone.includes(r.key))
        .map((r) => {
          const begun = now >= r.start;
          const since = Math.max(1, Math.floor((now - r.start) / 60));
          const left = Math.max(1, Math.ceil((r.end - now) / 60));
          const share = Math.min(
            1,
            Math.max(0, (now - r.start) / Math.max(1, r.end - r.start)),
          );
          const label = r.service
            ? t("meetings.reminder.joinLabel", { service: r.service })
            : t("meetings.reminder.recordLabel");
          const screenHint = r.service
            ? t("meetings.reminder.joinScreen")
            : t("meetings.reminder.recordScreen");
          const screenLabel = r.service
            ? t("meetings.reminder.joinScreenLabel", { service: r.service })
            : t("meetings.reminder.recordScreenLabel");
          return (
            <div
              key={r.key}
              className={`reminder-row${begun ? " begun" : ""}`}
              role="dialog"
              aria-label={r.title}
            >
              <button
                type="button"
                className="auto-close"
                aria-label={t("meetings.prompt.close")}
                onClick={() => click(r.key, "close")}
              >
                <svg width="9" height="9" viewBox="0 0 24 24" aria-hidden>
                  <path
                    d="M6 6l12 12M18 6 6 18"
                    stroke="currentColor"
                    strokeWidth="3.2"
                    strokeLinecap="round"
                  />
                </svg>
              </button>
              <span className="auto-icon" aria-hidden>
                <SokkiMark size={18} />
              </span>
              <span className="reminder-text">
                <span className="reminder-time">
                  {begun
                    ? t("meetings.reminder.running", { since, left })
                    : `${clock(r.start, i18n.language)} – ${clock(r.end, i18n.language)}`}
                </span>
                <span className="reminder-title">{r.title}</span>
              </span>
              <button
                type="button"
                className="reminder-gear"
                aria-label={t("meetings.reminder.settings")}
                title={t("meetings.reminder.settings")}
                onClick={() => click(r.key, "settings")}
              >
                <Settings width={14} height={14} aria-hidden />
              </button>
              {/* One button in two halves (canvas 1U, Robin 2026-11-29):
                  the service joins and records the sound, the screen half
                  joins and records the screen too. Each is one click. */}
              <span className="reminder-split">
                <button
                  type="button"
                  className="reminder-go"
                  aria-label={label}
                  onClick={() => click(r.key, r.service ? "join" : "record")}
                >
                  {r.service ? (
                    <Video width={15} height={15} aria-hidden />
                  ) : (
                    <Mic width={14} height={14} aria-hidden />
                  )}
                  {r.service ?? t("meetings.reminder.record")}
                </button>
                <button
                  type="button"
                  className="reminder-screen"
                  aria-label={screenLabel}
                  onClick={() =>
                    click(r.key, r.service ? "join_screen" : "record_screen")
                  }
                >
                  <Monitor width={15} height={15} aria-hidden />
                  <span className="reminder-hint" aria-hidden>
                    {screenHint}
                  </span>
                </button>
              </span>
              {begun && (
                <span className="reminder-bar" aria-hidden>
                  <span style={{ width: `${share * 100}%` }} />
                </span>
              )}
            </div>
          );
        })}
    </div>
  );
};

/**
 * The call ended (canvas Call-Ende-1, Robin's pick 2026-11-30): one row like
 * the reminder, "Sokki stops in 4 s" counting down over a draining bar.
 * Without a click Sokki stops; "Keep recording" keeps it and the row says
 * so until Rust closes it, "Stop" stops at once.
 */
const EndedCard: React.FC = () => {
  const { t } = useTranslation();
  const [left, setLeft] = useState(stopSecs);
  const [kept, setKept] = useState(false);
  useEffect(() => {
    const since = Date.now();
    const id = window.setInterval(() => {
      setLeft(Math.max(0, Math.ceil(stopSecs - (Date.now() - since) / 1000)));
    }, 100);
    return () => window.clearInterval(id);
  }, []);
  const keep = () => {
    setKept(true);
    answer("keep");
  };
  return (
    <div className="reminder-stage">
      <div
        className="reminder-row ended-row"
        role="dialog"
        aria-labelledby="prompt-title"
      >
        <span className="auto-icon" aria-hidden>
          <SokkiMark size={18} />
        </span>
        <span className="reminder-text">
          <span className="reminder-time" id="prompt-title">
            {kept
              ? t("meetings.prompt.keptTitle")
              : t("meetings.prompt.endedShort")}
          </span>
          <span className="reminder-title">
            {kept
              ? t("meetings.prompt.keptHint")
              : t("meetings.prompt.endedCountdown", { count: left })}
          </span>
        </span>
        {!kept && (
          <>
            <button
              type="button"
              className="ended-stop"
              onClick={() => answer("stop")}
            >
              {t("meetings.prompt.stop")}
            </button>
            <button
              type="button"
              className="reminder-go ended-keep"
              onClick={keep}
            >
              {t("meetings.prompt.keep")}
            </button>
            <span className="countdown" aria-hidden>
              <span
                className="countdown-bar"
                style={{ animationDuration: `${stopSecs}s` }}
              />
            </span>
          </>
        )}
      </div>
    </div>
  );
};

/**
 * Asks when a call starts (Not now / Record, optionally with the screen) or
 * ends (Keep recording / Stop). The answer goes back to meeting/prompt.rs.
 */
const Prompt: React.FC = () => {
  const { t } = useTranslation();
  const [screen, setScreen] = useState(false);

  const started = kind === "started";
  const title = t(
    started ? "meetings.prompt.startedTitle" : "meetings.prompt.endedTitle",
    { app },
  );
  const hint = t(
    started ? "meetings.prompt.startedHint" : "meetings.prompt.endedHint",
  );
  return (
    <div className="prompt" role="dialog" aria-labelledby="prompt-title">
      {/* Who asks, like a macOS notification: app icon and name first
          (Robin, 2026-11-27: "Da muss unbedingt unser Icon rein, und sokki
          mit Namen, sonst checkt man das nicht!"; canvas Prompt-Sokki-1). */}
      <div className="sender">
        <img src={appIcon} width={16} height={16} alt="" />
        <span>{"Sokki"}</span>
        <span className="when">{t("meetings.prompt.now")}</span>
      </div>
      <div className="head">
        <div className="title" id="prompt-title">
          {title}
        </div>
        <div className="hint">{hint}</div>
      </div>
      {started && offerScreen && (
        <div className="option">
          <span className="option-label">
            <Monitor width={16} height={16} aria-hidden />
            {t("meetings.prompt.screen")}
          </span>
          <button
            type="button"
            className="switch"
            role="switch"
            aria-checked={screen}
            aria-label={t("meetings.prompt.screen")}
            onClick={() => setScreen((on) => !on)}
          >
            <span className="knob" />
          </button>
        </div>
      )}
      <div className="actions">
        {started ? (
          <>
            <button
              type="button"
              className="button"
              onClick={() => answer("not_now")}
            >
              {t("meetings.prompt.notNow")}
            </button>
            <button
              type="button"
              className="button primary"
              onClick={() => answer(screen ? "record_screen" : "record")}
            >
              {t("meetings.prompt.record")}
            </button>
          </>
        ) : (
          <>
            <button
              type="button"
              className="button"
              onClick={() => answer("keep")}
            >
              {t("meetings.prompt.keep")}
            </button>
            <button
              type="button"
              className="button primary"
              onClick={() => answer("stop")}
            >
              {t("meetings.prompt.stop")}
            </button>
          </>
        )}
      </div>
    </div>
  );
};

window.addEventListener("contextmenu", (e) => e.preventDefault());

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {kind === "auto" ? (
      <AutoCard />
    ) : kind === "ended" && stopSecs > 0 ? (
      <EndedCard />
    ) : kind === "reminder" ? (
      <Reminder />
    ) : (
      <Prompt />
    )}
  </React.StrictMode>,
);
