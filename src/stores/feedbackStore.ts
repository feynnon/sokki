import { create } from "zustand";
import { commands, type FeedbackState } from "@/bindings";

/**
 * "Feedback" in the sidebar (src-tauri/src/feedback.rs). The window shows
 * what Rust gathers, step by step; closed, the sidebar row keeps showing
 * it. When everything is together the window opens by itself and asks.
 * Polls while Rust gathers or sends, and while a bounty is being paid in
 * the browser (a few hundred ms is instant enough, and needs no event
 * plumbing).
 */

const POLL_MS = 350;

interface FeedbackStore {
  open: boolean;
  state: FeedbackState | null;
  setOpen: (open: boolean) => void;
  start: (kind: "bug" | "wish", text: string) => Promise<void>;
  refresh: () => Promise<void>;
  reset: () => Promise<void>;
  /** Replaces the state after a send. */
  set: (state: FeedbackState) => void;
  /** Puts a bounty of 2, 5 or 10 € on the ticket just sent. */
  bounty: (euros: number) => Promise<void>;
}

let timer: ReturnType<typeof setTimeout> | null = null;

const busy = (s: FeedbackState | null) =>
  s?.phase === "collecting" ||
  s?.phase === "sending" ||
  (s?.phase === "sent" && s.bounty?.phase === "paying");

export const useFeedback = create<FeedbackStore>((set, get) => {
  const poll = () => {
    if (timer) clearTimeout(timer);
    timer = setTimeout(async () => {
      timer = null;
      await get().refresh();
      if (busy(get().state)) poll();
    }, POLL_MS);
  };
  return {
    open: false,
    state: null,
    setOpen: (open) => set({ open }),
    set: (state) => set({ state }),
    start: async (kind, text) => {
      const state = await commands.feedbackStart(kind, text);
      set({ state, open: true });
      poll();
    },
    bounty: async (euros) => {
      const r = await commands.feedbackBountyStart(euros);
      if (r.status === "error") console.warn("bounty:", r.error);
      await get().refresh();
    },
    refresh: async () => {
      const prev = get().state;
      const state = await commands.feedbackState();
      // All together while the window was closed: it opens and asks.
      const ready = prev?.phase === "collecting" && state.phase === "ready";
      set(ready ? { state, open: true } : { state });
      if (busy(state) && !timer) poll();
    },
    reset: async () => {
      if (timer) clearTimeout(timer);
      timer = null;
      await commands.feedbackReset();
      set({ state: null, open: false });
    },
  };
});
