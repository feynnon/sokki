/** The page's side of the iPhone app. On Android the page talks to
 * `window.Sokki…` objects that MainActivity.kt puts there, and gets answers at
 * once. A Tauri call takes a moment, so here the same objects answer from a
 * copy of the app's state: Rust puts the first one into the page
 * (`window.__sokkiIos`, src-tauri/src/ios.rs), Swift sends each change
 * (`ios/App/Bridge.swift`). */
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

interface State {
  device: string; // "iPhone"
  uses24Hour: boolean;
  /** "on": switched on, but it hasn't run with Full Access yet. */
  keyboard: "off" | "on" | "active";
  micAllowed: boolean;
  keyboardDictations: number;
  /** Words to pick above the keys. */
  suggestions: boolean;
  silenced: boolean;
  recording: boolean;
}

const page = window as unknown as {
  __sokkiIos?: State;
  __sokkiPairLink?: () => void;
  __sokkiRecord?: () => void;
} & Record<string, unknown>;

export const isIos = () => !!page.__sokkiIos;
export const iosState = () => page.__sokkiIos;

const call = <T = void>(name: string, args: Record<string, unknown> = {}) =>
  invoke<T>("ios_call", { name, args });
const tell = (name: string, args?: Record<string, unknown>) =>
  void call(name, args).catch((e) => console.error(name, e));

interface Started {
  id: string;
  startedAt: number;
  error?: string;
}

function bytes(b64: string) {
  return Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
}

const MIME = "audio/aac";

/** The part of MediaRecorder the page uses, over the app's own recorder
 * (ios/App/MeetingRecorder.swift). That one goes on while the phone is locked;
 * iOS may stop this page meanwhile, which then catches up from the file. */
export class NativeRecorder {
  readonly mimeType = MIME;
  ondataavailable: ((e: { data: Blob }) => void) | null = null;
  onstop: (() => void) | null = null;
  private at = 0;
  private timer = 0;
  private reading: Promise<void> | null = null;

  private constructor(
    private id: string,
    readonly startedAt: Date,
  ) {}

  /** Starts recording, or joins the recording that is running already. */
  static async open() {
    const r = await call<Started>("recordStart");
    if (r.error) throw new Error(r.error);
    return new NativeRecorder(r.id, new Date(r.startedAt));
  }

  start(everyMs: number) {
    this.timer = window.setInterval(() => void this.read(), everyMs);
  }

  stop() {
    window.clearInterval(this.timer);
    void (async () => {
      try {
        await call("recordStop");
        await this.read();
        // The last seconds may have come after a read that was under way.
        await this.read();
      } finally {
        this.onstop?.();
      }
    })();
  }

  /** The page keeps the recording now (storage.ts): the app's file can go. */
  saved() {
    tell("recordSaved", { id: this.id });
  }

  private read() {
    this.reading ??= (async () => {
      try {
        for (;;) {
          const r = await call<{ data: string; end: boolean }>("recordRead", {
            id: this.id,
            offset: this.at,
          });
          const data = bytes(r.data);
          if (data.length) {
            this.at += data.length;
            this.ondataavailable?.({ data: new Blob([data], { type: MIME }) });
          }
          if (r.end) return;
        }
      } finally {
        this.reading = null;
      }
    })();
    return this.reading;
  }
}

/** Recordings the page never took over, because the app ended first. */
export async function leftRecordings(
  keep: (audio: Blob, startedAt: Date, seconds: number) => Promise<unknown>,
) {
  if (!isIos()) return;
  const left =
    await call<{ id: string; startedAt: number; seconds: number }[]>(
      "recordLeft",
    );
  for (const r of left) {
    const parts: Uint8Array<ArrayBuffer>[] = [];
    for (let at = 0, end = false; !end; ) {
      const p = await call<{ data: string; end: boolean }>("recordRead", {
        id: r.id,
        offset: at,
      });
      const data = bytes(p.data);
      parts.push(data);
      at += data.length;
      end = p.end;
    }
    await keep(
      new Blob(parts, { type: MIME }),
      new Date(r.startedAt),
      r.seconds,
    );
    tell("recordSaved", { id: r.id });
  }
}

/** The Dictate tab's microphone; the audio goes from Swift straight to Rust. */
export async function startNativeMic(): Promise<() => Promise<void>> {
  const r = await call<{ error?: string }>("micStart");
  if (r.error) throw new Error(r.error);
  return () => call("micStop");
}

export const keyboard = {
  openSettings: () => tell("openSettings"),
  allowMic: () => tell("allowMic"),
  suggest: (on: boolean) => tell("suggestions", { on }),
};

/** Puts the `window.Sokki…` objects in place, before the page starts. */
export function installIos() {
  const state = page.__sokkiIos;
  if (!state) return;
  const now = () => page.__sokkiIos ?? state;
  let ticket: string | null = null;
  let record = false;

  page.SokkiLinks = {
    takeTicket: () => {
      const t = ticket;
      ticket = null;
      return t;
    },
    share: (text: string) => tell("share", { text }),
    keyboardDictations: () => now().keyboardDictations,
  };
  page.SokkiScreen = {
    keepOn: (on: boolean) => tell("keepOn", { on }),
    uses24Hour: () => now().uses24Hour,
  };
  page.SokkiRecorder = {
    takeStart: () => {
      const r = record;
      record = false;
      return r;
    },
    recording: () => {},
    silenced: () => now().silenced,
  };
  page.SokkiNotes = {
    watch: (id: string) => tell("notesWatch", { id }),
    seen: (id: string) => tell("notesSeen", { id }),
    askPermission: () => tell("notesAsk"),
    share: (title: string, text: string) => tell("share", { title, text }),
    copy: (text: string) => tell("copy", { text }),
  };

  // A pairing link or "Record meeting" that opened the app: the app keeps it
  // until the page asks, as the page may not have been there yet.
  const pending = async () => {
    const p = await call<{ ticket: string | null; record: boolean }>("pending");
    if (p.ticket) {
      ticket = p.ticket;
      page.__sokkiPairLink?.();
    }
    if (p.record) {
      record = true;
      page.__sokkiRecord?.();
    }
  };
  void listen<{ state?: State; pending?: boolean }>("ios", (e) => {
    if (e.payload.state) {
      page.__sokkiIos = e.payload.state;
      window.dispatchEvent(new Event("sokki-ios"));
    }
    if (e.payload.pending) void pending();
  }).then(pending);
}
