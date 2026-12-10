import React, { useEffect, useLayoutEffect, useRef, useState } from "react";
import ReactDOM from "react-dom/client";
import { listen } from "@tauri-apps/api/event";
import {
  getCurrentWindow,
  LogicalPosition,
  LogicalSize,
} from "@tauri-apps/api/window";
import { useTranslation } from "react-i18next";
import { Monitor } from "lucide-react";
import { commands, events, type ScreenChoice } from "@/bindings";
import { screenChoiceText } from "./choice";
import "@/i18n";
import { syncLanguageFromSettings } from "@/i18n";
import { SokkiMark } from "@/components/icons/SokkiLogo";
import { Wave } from "./Wave";
import { pressOutcome, type Point } from "./press";
import "./indicator.css";

/** The pill's height; the window grows below it for a tooltip. */
const PILL_HEIGHT = 40;
/** Hover this long before the tooltip shows. */
const TIP_DELAY_MS = 500;
/** "Allow it top right first" stays this long (as the pill's note). */
const SCREEN_NOTE_MS = 4000;

/** "1:05" or "1:02:03". */
function elapsed(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const ss = String(s % 60).padStart(2, "0");
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${ss}` : `${m}:${ss}`;
}

/**
 * RMS (0..1) to bar height (0..1): -55 dBFS is nothing, -15 dBFS full, with a
 * slight curve so normal speech fills most of the bars. Measured on 90 s of
 * Robin's own meeting audio (speech median -31 dBFS): the middle bar sits at
 * about 77 % for normal speech, 58 % quiet, 87 % loud (was 65/42/80 %; Robin:
 * "man müsste brüllen, damit das ausschlägt").
 */
function toHeight(rms: number): number {
  if (rms <= 0) return 0;
  const db = 20 * Math.log10(rms);
  return Math.min(1, Math.max(0, (db + 55) / 40)) ** 0.6;
}

/** Fits the window to the pill (and the tooltip), keeping its centre. */
async function fitWindow(width: number, height: number) {
  const win = getCurrentWindow();
  const scale = await win.scaleFactor();
  const pos = (await win.outerPosition()).toLogical(scale);
  const size = (await win.outerSize()).toLogical(scale);
  if (
    Math.abs(size.width - width) < 0.5 &&
    Math.abs(size.height - height) < 0.5
  )
    return;
  const centre = pos.x + size.width / 2;
  await win.setSize(new LogicalSize(width, height));
  if (Math.abs(size.width - width) >= 0.5)
    await win.setPosition(new LogicalPosition(centre - width / 2, pos.y));
}

/**
 * Floating pill while a meeting records (after Superwhisper's mini window):
 * the live waveform shows the microphone and system audio are picked up,
 * then the time and the stop button. The window is as wide as the pill.
 * A click on the waveform or the time opens the meeting in Sokki's window
 * (design "Pille öffnen 3", 2026-11-27); dragging them moves the pill.
 * On macOS a screen button left of stop adds the screen to the meeting, or
 * takes it out again (Robin's pick A, 7.12.2026).
 */
const Indicator: React.FC = () => {
  const { t } = useTranslation();
  const [startedAt, setStartedAt] = useState<number | null>(null);
  const [now, setNow] = useState(Date.now());
  const [stopping, setStopping] = useState(false);
  const [hover, setHover] = useState(false);
  const [tip, setTip] = useState(false);
  const [pressed, setPressed] = useState(false);
  // The rest of the pill: hover (from the app, as for stop) and its tooltip.
  const [hoverBody, setHoverBody] = useState(false);
  const [openTip, setOpenTip] = useState(false);
  const [bodyDown, setBodyDown] = useState(false);
  const press = useRef<Point | null>(null);
  const level = useRef(0);
  const pill = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  // After a stop: the meeting had no speech and was dropped; the pill says
  // so for 4 s (docs/design/meeting-events.md, D5).
  const [note, setNote] = useState(false);
  // The screen button: null where the screen can't be recorded (no button).
  const [screenOn, setScreenOn] = useState<boolean | null>(null);
  const [hoverScreen, setHoverScreen] = useState(false);
  const [screenTip, setScreenTip] = useState(false);
  const [screenDown, setScreenDown] = useState(false);
  // What the screen video shows: macOS's picker is open, or what was
  // chosen there (Robin's pick 2, 10.12.2026; video/mod.rs `ScreenChoice`).
  const [choice, setChoice] = useState<ScreenChoice | null>(null);
  // Screen Recording isn't allowed: "only after the meeting", 4 s.
  const [screenNote, setScreenNote] = useState(false);
  const frame = useRef<HTMLDivElement>(null);
  const [height, setHeight] = useState(PILL_HEIGHT);

  useEffect(() => {
    // The window is hidden after a stop and shown again for the next
    // meeting, page and all: once nothing records, the pill starts over, so
    // the next meeting never shows the last one's spinner and frozen time.
    const load = async () => {
      const r = await commands.listMeetings();
      if (r.status !== "ok") return;
      const rec = r.data.find((m) => m.status.kind === "recording");
      if (rec) {
        setNote(false);
        setStartedAt(Date.parse(rec.started_at));
        setScreenOn(await commands.meetingScreenOn());
        setChoice(await commands.meetingScreenChoice());
      } else {
        setChoice(null);
        setStartedAt(null);
        setStopping(false);
        level.current = 0;
      }
    };
    void load();
    void syncLanguageFromSettings();
    const offChanged = events.meetingChanged.listen(() => void load());
    const offLevel = listen<{ mic: number; system: number }>(
      "meeting-level",
      (e) => {
        // Smoothing happens in the canvas animation.
        level.current = toHeight(Math.max(e.payload.mic, e.payload.system));
      },
    );
    // The app tells the page when the mouse is over the stop button: macOS
    // gives a background app's page no hover of its own.
    const offHover = listen<boolean>("meeting-indicator-hover", (e) =>
      setHover(e.payload),
    );
    const offHoverBody = listen<boolean>("meeting-indicator-hover-pill", (e) =>
      setHoverBody(e.payload),
    );
    const offHoverScreen = listen<boolean>(
      "meeting-indicator-hover-screen",
      (e) => setHoverScreen(e.payload),
    );
    // The screen joined, failed to or left (video/mod.rs `tell_pill`).
    const offScreen = listen<boolean>("meeting-screen", (e) =>
      setScreenOn((was) => (was === null ? null : e.payload)),
    );
    const offChoice = listen<ScreenChoice>("meeting-screen-choice", (e) =>
      setChoice(e.payload),
    );
    // The app ends the note ("" ): its clock stands still while the mouse
    // is on the pill (meeting/indicator.rs `flash_no_speech`).
    const offNote = listen<string>("meeting-indicator-note", (e) =>
      setNote(e.payload !== ""),
    );
    return () => {
      offNote.then((fn) => fn());
      offChanged.then((fn) => fn());
      offLevel.then((fn) => fn());
      offHover.then((fn) => fn());
      offHoverBody.then((fn) => fn());
      offHoverScreen.then((fn) => fn());
      offScreen.then((fn) => fn());
      offChoice.then((fn) => fn());
    };
  }, []);

  // The time stands still once stopping.
  useEffect(() => {
    if (stopping) return;
    const timer = window.setInterval(() => setNow(Date.now()), 500);
    return () => window.clearInterval(timer);
  }, [stopping]);

  // The tooltip after half a second of hover.
  useEffect(() => {
    if (!hover || stopping) {
      setTip(false);
      setPressed(false);
      return;
    }
    const timer = window.setTimeout(() => setTip(true), TIP_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [hover, stopping]);

  // "Meeting öffnen" after the same half second over the rest of the pill.
  useEffect(() => {
    if (!hoverBody) {
      setOpenTip(false);
      setBodyDown(false);
      return;
    }
    const timer = window.setTimeout(() => setOpenTip(true), TIP_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [hoverBody]);

  // The screen button's tooltip, after the same half second.
  useEffect(() => {
    if (!hoverScreen || stopping) {
      setScreenTip(false);
      setScreenDown(false);
      return;
    }
    const timer = window.setTimeout(() => setScreenTip(true), TIP_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [hoverScreen, stopping]);

  // "Only after the meeting": 4 s, held while the mouse is on the pill
  // (Robin 2026-11-30: "Hovering on disappearing boxes should always freeze
  // the timer").
  const onPill = hover || hoverBody || hoverScreen;
  useEffect(() => {
    if (!screenNote || onPill) return;
    const timer = window.setTimeout(() => setScreenNote(false), SCREEN_NOTE_MS);
    return () => window.clearTimeout(timer);
  }, [screenNote, onPill]);

  // The window's height: the pill and whichever tooltip shows.
  useLayoutEffect(() => {
    const el = frame.current;
    if (!el) return;
    const observer = new ResizeObserver(() =>
      setHeight(
        Math.max(PILL_HEIGHT, Math.ceil(el.getBoundingClientRect().height)),
      ),
    );
    observer.observe(el);
    return () => observer.disconnect();
  }, [note]);

  useLayoutEffect(() => {
    const el = pill.current;
    if (!el) return;
    const observer = new ResizeObserver(() =>
      setWidth(Math.ceil(el.getBoundingClientRect().width)),
    );
    observer.observe(el);
    return () => observer.disconnect();
    // The note is its own pill element: observe that one while it shows.
  }, [note]);

  useEffect(() => {
    if (width > 0)
      void fitWindow(width, height).catch((e) =>
        console.warn("Fitting the pill window failed:", e),
      );
  }, [width, height]);

  // Shows the new state at once; the capture starts in the background.
  const toggleScreen = async () => {
    const was = screenOn;
    setScreenOn(!was);
    setScreenNote(false);
    const r = await commands.toggleMeetingScreen();
    if (r.status === "ok") {
      setScreenOn(r.data);
    } else {
      setScreenOn(false);
      if (r.error === "screen_not_allowed") setScreenNote(true);
    }
  };

  const stop = async () => {
    setStopping(true);
    const r = await commands.stopMeetingRecording();
    // Failed: the button must work again.
    if (r.status !== "ok") setStopping(false);
  };

  // A press on the waveform or the time: a click opens the meeting, a drag
  // of 4 px or more moves the pill (macOS then owns the mouse until it is
  // let go, so no mouseup arrives for a drag).
  const onBodyDown = (e: React.MouseEvent) => {
    if (e.button !== 0) return;
    press.current = { x: e.screenX, y: e.screenY };
    setBodyDown(true);
  };
  const onBodyMove = (e: React.MouseEvent) => {
    const from = press.current;
    if (!from || (e.buttons & 1) === 0) return;
    if (pressOutcome(from, { x: e.screenX, y: e.screenY }) === "drag") {
      press.current = null;
      setBodyDown(false);
      void getCurrentWindow()
        .startDragging()
        .catch((err) => console.warn("Moving the pill failed:", err));
    }
  };
  const onBodyUp = (e: React.MouseEvent) => {
    const from = press.current;
    press.current = null;
    setBodyDown(false);
    if (!from || pressOutcome(from, { x: e.screenX, y: e.screenY }) !== "click")
      return;
    setOpenTip(false);
    void commands.openMeetingFromPill();
  };

  const bodyClass = [
    "body",
    hoverBody ? "is-hover" : "",
    bodyDown ? "is-down" : "",
  ]
    .filter(Boolean)
    .join(" ");

  const screenClass = [
    "screen",
    screenOn ? "is-on" : "",
    hoverScreen && !stopping ? "is-hover" : "",
    screenDown && !stopping ? "is-down" : "",
  ]
    .filter(Boolean)
    .join(" ");

  const stopClass = [
    "stop",
    hover && !stopping ? "is-hover" : "",
    pressed && !stopping ? "is-down" : "",
  ]
    .filter(Boolean)
    .join(" ");

  if (note)
    return (
      <div ref={frame} className="frame">
        <div ref={pill} className="pill is-note" role="status">
          <span className="note-mark" aria-hidden>
            <SokkiMark size={18} />
          </span>
          <span className="note">{t("sokki.bar.noSpeech")}</span>
        </div>
      </div>
    );

  const screenLabel = screenOn
    ? t("meetingPill.screenOn")
    : t("meetingPill.screenAdd");
  const choiceText = choice ? screenChoiceText(choice, t) : null;

  return (
    <div ref={frame} className="frame">
      <div ref={pill} className={stopping ? "pill is-stopping" : "pill"}>
        <button
          type="button"
          className={bodyClass}
          aria-label={t("meetingPill.open")}
          onMouseDown={onBodyDown}
          onMouseMove={onBodyMove}
          onMouseUp={onBodyUp}
          onMouseLeave={() => {
            press.current = null;
            setBodyDown(false);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              void commands.openMeetingFromPill();
            }
          }}
        >
          <span className="wave">
            <Wave levelRef={level} dim={stopping} />
          </span>
          <span className="time">
            {startedAt ? elapsed(now - startedAt) : "0:00"}
          </span>
          {screenOn && choiceText && (
            <span
              className={choice?.picking ? "choice is-picking" : "choice"}
              data-testid="pill-screen-choice"
            >
              {choiceText}
            </span>
          )}
        </button>
        {screenOn !== null && (
          <button
            type="button"
            className={screenClass}
            onClick={() => void toggleScreen()}
            onMouseDown={() => setScreenDown(true)}
            onMouseUp={() => setScreenDown(false)}
            disabled={stopping}
            aria-label={screenLabel}
            aria-pressed={screenOn}
          >
            <Monitor width={14} height={14} aria-hidden />
          </button>
        )}
        <button
          type="button"
          className={stopClass}
          onClick={() => void stop()}
          onMouseDown={() => setPressed(true)}
          onMouseUp={() => setPressed(false)}
          disabled={stopping}
          aria-label={
            stopping ? t("meetingPill.stopping") : t("meetingPill.stop")
          }
        >
          {stopping ? <span className="spin" /> : <span className="square" />}
        </button>
      </div>
      {screenNote ? (
        <div
          className="tip tip-open tip-wrap"
          role="status"
          style={{ maxWidth: width || undefined }}
        >
          {t("meetingPill.screenAllowFirst")}
        </div>
      ) : (
        <>
          {tip && <div className="tip">{t("meetingPill.stop")}</div>}
          {screenTip && !tip && (
            <div
              className="tip tip-open tip-wrap"
              style={{ maxWidth: width || undefined }}
            >
              {screenLabel}
            </div>
          )}
          {openTip && !tip && !screenTip && (
            <div className="tip tip-open">{t("meetingPill.open")}</div>
          )}
        </>
      )}
    </div>
  );
};

if (import.meta.env.PROD) {
  window.addEventListener("contextmenu", (e) => e.preventDefault());
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <Indicator />
  </React.StrictMode>,
);
