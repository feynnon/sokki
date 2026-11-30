import { useEffect, useRef, useState } from "react";

/**
 * The one clock for everything that goes away by itself (the page's side of
 * `src-tauri/src/hover_timer.rs`; the rule: docs/design/disappearing.md).
 * Robin (2026-11-30): "Hovering on disappearing boxes should always freeze
 * the timer."
 *
 * While the mouse is on the surface the time stands still. When it leaves,
 * the time goes on from where it stood, but never with less than
 * `HOVER_GRACE_MS`, so a box doesn't vanish the instant the mouse leaves.
 */
export const HOVER_GRACE_MS = 1000;

/** What a bar needs to draw the time left (same shape as Rust's). */
export interface HoldStatus {
  held: boolean;
  left_ms: number;
  total_ms: number;
}

export class HoverTimer {
  readonly total: number;
  /** Time left when it last started running (or now, while held). */
  private leftAt: number;
  /** Since when it runs; null while held. */
  private since: number | null;

  constructor(totalMs: number, now: number) {
    this.total = totalMs;
    this.leftAt = totalMs;
    this.since = now;
  }

  get held(): boolean {
    return this.since === null;
  }

  /** The mouse came onto the surface: the time stands still. */
  hold(now: number): void {
    if (this.since === null) return;
    this.leftAt = Math.max(0, this.leftAt - (now - this.since));
    this.since = null;
  }

  /** The mouse left: the time goes on, at least the grace. */
  release(now: number): void {
    if (this.since !== null) return;
    this.leftAt = Math.max(this.leftAt, Math.min(HOVER_GRACE_MS, this.total));
    this.since = now;
  }

  setHeld(over: boolean, now: number): void {
    if (over) this.hold(now);
    else this.release(now);
  }

  left(now: number): number {
    if (this.since === null) return this.leftAt;
    return Math.max(0, this.leftAt - (now - this.since));
  }

  expired(now: number): boolean {
    return !this.held && this.left(now) <= 0;
  }

  status(now: number): HoldStatus {
    return {
      held: this.held,
      left_ms: Math.round(this.left(now)),
      total_ms: this.total,
    };
  }
}

/** A hold status plus a number that changes with every hold and release
 * (a bar's React `key`, so its animation starts again from `left_ms`). */
export type HoldState = HoldStatus & { seq: number };

/**
 * Calls `onEnd` `totalMs` after `run` was set, standing still while
 * `hovered`. A new `run` value starts the time again; `null`, `undefined`
 * or `false` turns it off. Returns the status for a bar, or null when off.
 */
export function useHoverTimer(
  run: unknown,
  totalMs: number,
  hovered: boolean,
  onEnd: () => void,
): HoldState | null {
  const [state, setState] = useState<{
    timer: HoverTimer | null;
    seq: number;
  }>({ timer: null, seq: 0 });
  const endRef = useRef(onEnd);
  endRef.current = onEnd;
  const hoveredRef = useRef(hovered);
  hoveredRef.current = hovered;
  const off = run === null || run === undefined || run === false;

  useEffect(() => {
    if (off) {
      setState((s) => ({ timer: null, seq: s.seq + 1 }));
      return;
    }
    const now = Date.now();
    const timer = new HoverTimer(totalMs, now);
    if (hoveredRef.current) timer.hold(now);
    setState((s) => ({ timer, seq: s.seq + 1 }));
  }, [run, off, totalMs]);

  useEffect(() => {
    const timer = state.timer;
    if (!timer || timer.held === hovered) return;
    timer.setHeld(hovered, Date.now());
    setState((s) => ({ timer, seq: s.seq + 1 }));
  }, [hovered, state.timer]);

  useEffect(() => {
    const timer = state.timer;
    if (!timer || timer.held) return;
    const id = window.setTimeout(
      () => endRef.current(),
      timer.left(Date.now()),
    );
    return () => window.clearTimeout(id);
  }, [state]);

  if (!state.timer) return null;
  return { ...state.timer.status(Date.now()), seq: state.seq };
}

/** Whether the mouse is on an element: props to spread on it. */
export function useHovered(): [
  boolean,
  { onMouseEnter: () => void; onMouseLeave: () => void },
] {
  const [hovered, setHovered] = useState(false);
  return [
    hovered,
    {
      onMouseEnter: () => setHovered(true),
      onMouseLeave: () => setHovered(false),
    },
  ];
}
