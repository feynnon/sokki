import { create } from "zustand";
import { listen } from "@tauri-apps/api/event";
import { commands, events, type MeetingRecord } from "@/bindings";

/** Below this RMS (-55 dBFS, the pill's floor) a track counts as silent. */
export const SILENCE_RMS = 10 ** (-55 / 20);
/** Which track Sokki hears nothing from; Rust decides when
 * (`meeting/silence.rs`). The call hint replaces the 20-s test that
 * Robin approved on 2026-11-23, with the same text. */
export type SilenceHint = "mic" | "call";

/** A level as a bar height 0…1, as the pill draws it. */
export function levelHeight(rms: number): number {
  if (rms <= 0) return 0;
  const db = 20 * Math.log10(rms);
  return Math.min(1, Math.max(0, (db + 55) / 40)) ** 0.6;
}

/** The folders under "Notizen" in the sidebar, like Mail's mailboxes
 * (design C · Ordner, Robin 2026-11-29). */
export type NoteFolder = "all" | "meetings" | "notes";

/** Whether a record belongs in a folder. */
export const inFolder = (m: MeetingRecord, f: NoteFolder) =>
  f === "all" || (f === "notes") === !!m.note_only;

/** A folder's records in the list's order: a running meeting first, then
 * newest first. */
export const listOrder = (meetings: MeetingRecord[], f: NoteFolder) =>
  meetings
    .filter((m) => inFolder(m, f))
    .sort(
      (a, b) =>
        Number(b.status.kind === "recording") -
          Number(a.status.kind === "recording") ||
        Date.parse(b.started_at) - Date.parse(a.started_at),
    );

/** Why a record can't be deleted now, or null. Rust refuses the same
 * (`delete_meeting`). */
export const deleteBlock = (
  m: MeetingRecord,
): "recording" | "processing" | null =>
  m.status.kind === "recording" || m.status.kind === "processing"
    ? m.status.kind
    : null;

interface MeetingState {
  /** Newest first, as the app lists them. */
  meetings: MeetingRecord[];
  loaded: boolean;
  recording: boolean;
  /** A start or stop is on its way. */
  busy: boolean;
  /** The last meeting recorded without its screen (Screen Recording not
   * allowed yet): the idle bar offers "Allow now". */
  screenOffer: boolean;
  /** "Allow now": macOS's prompt; it reopens Sokki once allowed. */
  allowScreen: () => Promise<void>;
  dismissScreenOffer: () => void;
  /** The meeting shown in the Meetings reader. */
  selectedId: string | null;
  mic: number;
  system: number;
  /** While recording: when each track last had sound (ms), or the start. */
  micHeardAt: number;
  systemHeardAt: number;
  /** How long the call track has been exact zeros or empty (ms). */
  systemDeadMs: number;
  /** "Sokki hears nothing" while it applies (`meeting/silence.rs` decides:
   * no speech from the microphone, or no sound from a detected call). */
  hint: SilenceHint | null;
  /** The microphone the meeting records from. */
  micName: string | null;
  reload: () => Promise<void>;
  start: () => Promise<void>;
  stop: () => Promise<void>;
  startWithScreen: () => Promise<void>;
  select: (id: string | null) => void;
  /** A place to open in the reader: a search result's turn. The reader
   * shows the transcript there and clears it. */
  jump: {
    id: string;
    startMs: number | null;
    view?: "transcript" | "notes" | "summary";
  } | null;
  clearJump: () => void;
  /** The folder the list shows. */
  folder: NoteFolder;
  setFolder: (f: NoteFolder) => void;
  /** "+ Notiz": a new note, shown at once. */
  newNote: () => Promise<void>;
  /** "Aufnahme starten" in a note: it becomes a meeting. */
  startFromNote: (id: string) => Promise<void>;
  /** Deletes a meeting or note: gone from the list at once, the files
   * follow. If it was open, the row below it opens (or the one above).
   * Resolves to Rust's error, if it refused. */
  remove: (id: string) => Promise<string | null>;
}

export const useMeetingStore = create<MeetingState>((set, get) => ({
  meetings: [],
  loaded: false,
  recording: false,
  busy: false,
  screenOffer: false,
  selectedId: null,
  mic: 0,
  system: 0,
  micHeardAt: 0,
  systemHeardAt: 0,
  systemDeadMs: 0,
  hint: null,
  micName: null,

  reload: async () => {
    const [list, recording, screenOffer] = await Promise.all([
      commands.listMeetings(),
      commands.isMeetingRecording(),
      // Never asked mid-meeting: macOS would reopen Sokki and end it.
      commands.screenOffer().catch(() => false),
    ]);
    const was = get().recording;
    const now = Date.now();
    set({
      ...(list.status === "ok" ? { meetings: list.data } : {}),
      loaded: true,
      recording,
      screenOffer: !recording && screenOffer,
      ...(recording && !was ? { micHeardAt: now, systemHeardAt: now } : {}),
      ...(!recording
        ? { mic: 0, system: 0, systemDeadMs: 0, hint: null, micName: null }
        : {}),
    });
  },

  start: async () => {
    if (get().busy || get().recording) return;
    set({ busy: true });
    try {
      const r = await commands.startMeetingRecording();
      // Recording shows as soon as the app says so, not after the list.
      if (r.status === "ok") {
        const now = Date.now();
        set({ recording: true, micHeardAt: now, systemHeardAt: now });
      } else console.error(r.error);
      await get().reload();
    } finally {
      set({ busy: false });
    }
  },

  stop: async () => {
    if (get().busy || !get().recording) return;
    set({ busy: true });
    try {
      const r = await commands.stopMeetingRecording();
      if (r.status === "ok") set({ recording: false, mic: 0, system: 0 });
      else console.error(r.error);
      await get().reload();
    } finally {
      set({ busy: false });
    }
  },

  /** "Meeting with screen": the meeting plus a full video of the screen. */
  startWithScreen: async () => {
    if (get().busy || get().recording) return;
    set({ busy: true });
    try {
      const r = await commands.startMeetingWithScreen();
      // Without Screen Recording Sokki asks macOS first and starts the
      // meeting by itself once it is allowed (video::start_or_ask).
      if (r.status === "error" && r.error !== "screen_permission_pending")
        console.error(r.error);
      await get().reload();
    } finally {
      set({ busy: false });
    }
  },

  allowScreen: async () => {
    set({ screenOffer: false });
    await commands.screenOfferDismiss();
    await commands.requestScreenPermission();
  },
  dismissScreenOffer: () => {
    set({ screenOffer: false });
    void commands.screenOfferDismiss();
  },

  select: (id) => set({ selectedId: id }),
  jump: null,
  clearJump: () => set({ jump: null }),

  // The meeting list shows meetings only: notes without a recording live in
  // the notes space since Eingang A (Robin 2026-12-02).
  folder: "meetings",
  setFolder: (folder) => set({ folder }),

  newNote: async () => {
    const r = await commands.newNote();
    if (r.status !== "ok") return console.error(r.error);
    // A new note shows in a folder that holds notes.
    if (get().folder === "meetings") set({ folder: "all" });
    set({ selectedId: r.data });
    await get().reload();
  },

  remove: async (id) => {
    const { meetings, folder, selectedId } = get();
    const order = listOrder(meetings, folder);
    // The reader shows the selected record, or the first one.
    const shown = order.find((m) => m.id === selectedId) ?? order[0];
    let next = selectedId;
    if (shown?.id === id) {
      const i = order.findIndex((m) => m.id === id);
      next = (order[i + 1] ?? order[i - 1])?.id ?? null;
    }
    set({ meetings: meetings.filter((m) => m.id !== id), selectedId: next });
    const r = await commands.deleteMeeting(id);
    await get().reload();
    if (r.status === "error") {
      console.error(r.error);
      return r.error;
    }
    return null;
  },

  startFromNote: async (id) => {
    if (get().busy || get().recording) return;
    set({ busy: true });
    try {
      const r = await commands.startMeetingFromNote(id);
      if (r.status === "ok") {
        const now = Date.now();
        set({
          recording: true,
          micHeardAt: now,
          systemHeardAt: now,
          selectedId: r.data,
          ...(get().folder === "notes" ? { folder: "all" as const } : {}),
        });
      } else console.error(r.error);
      await get().reload();
    } finally {
      set({ busy: false });
    }
  },
}));

/** The running meeting, if one records. */
export const recordingMeeting = (meetings: MeetingRecord[]) =>
  meetings.find((m) => m.status.kind === "recording") ?? null;

/** Opens a meeting's transcript at a moment (ms from its start), as a
 * search result does; or its own notes or summary. */
export function openMeetingAt(
  id: string,
  startMs: number | null,
  view: "transcript" | "notes" | "summary" = "transcript",
) {
  useMeetingStore.setState({ jump: { id, startMs, view } });
  openMeeting(id);
}

/** Shows a meeting in Meetings (App switches section on this event, and
 * Meetings leaves its settings for the list on "sokki-open-meeting"). */
export function openMeeting(id: string) {
  useMeetingStore.getState().select(id);
  window.dispatchEvent(new CustomEvent("sokki-open-meeting", { detail: id }));
  window.dispatchEvent(
    new CustomEvent("sokki-open-section", { detail: "meetings" }),
  );
}

/** What Rust sends when a click on the recording pill opens a meeting
 * (`meeting::indicator::open_meeting`). */
export interface OpenMeetingEvent {
  id: string | null;
  source: string;
  clicked_at_ms: number;
}

/** What is on screen: the section (App's `data-section`) and the meeting
 * page (the reader's `data-meeting-page`). */
export function shownPage(doc: Document = document): {
  section: string;
  shown: string | null;
} {
  const section =
    doc.querySelector<HTMLElement>("[data-section]")?.dataset.section ?? "";
  const shown =
    doc.querySelector<HTMLElement>("[data-meeting-page]")?.dataset
      .meetingPage ?? null;
  return { section, shown };
}

/** Gives up waiting for the page after this long and reports what shows. */
const SHOWN_TIMEOUT_MS = 3000;

/** Opens the meeting at once, then reports (and Rust logs) how long from
 * the click until its page was on screen. */
export function onOpenMeeting(e: OpenMeetingEvent) {
  if (e.id) openMeeting(e.id);
  else
    window.dispatchEvent(
      new CustomEvent("sokki-open-section", { detail: "meetings" }),
    );
  const started = Date.now();
  const check = () => {
    const page = shownPage();
    const done = page.section === "meetings" && page.shown === e.id;
    if (!done && Date.now() - started < SHOWN_TIMEOUT_MS) {
      // A hidden window gets no animation frames (test mode, a window
      // still coming up); a timer still runs there.
      if (document.visibilityState === "visible") requestAnimationFrame(check);
      else window.setTimeout(check, 16);
      return;
    }
    void commands.meetingPageShown(
      e.source,
      e.id,
      page.section,
      page.shown,
      Date.now() - e.clicked_at_ms,
    );
  };
  requestAnimationFrame(check);
  // In case no frame comes (hidden window), the timer path starts it.
  if (document.visibilityState !== "visible") window.setTimeout(check, 16);
}

/** Follows the app: meeting changes and, while recording, the levels.
 * Returns the cleanup. Mounted once by App. */
export function watchMeetings(): () => void {
  const store = useMeetingStore;
  void store.getState().reload();
  const offChanged = events.meetingChanged.listen(
    () => void store.getState().reload(),
  );
  // A click on the recording pill.
  const offOpen = listen<OpenMeetingEvent>("open-meeting", (e) =>
    onOpenMeeting(e.payload),
  );
  // A row's gear (meeting/reminder.rs): Meetings › Settings at the
  // reminder switch, or at the chat notice choice (`focus` "chat").
  // The hash makes a Meetings page that mounts for it open there.
  const offReminderSettings = listen<{ focus?: string }>(
    "open-meeting-settings",
    (e) => {
      const chat = e.payload?.focus === "chat";
      window.location.hash = chat
        ? "meeting-chat-notice-setting"
        : "meeting-reminders-setting";
      window.dispatchEvent(
        new CustomEvent("sokki-open-section", { detail: "meetings" }),
      );
      window.dispatchEvent(
        new CustomEvent("sokki-open-meeting-settings", {
          detail: chat ? "chat" : "reminders",
        }),
      );
    },
  );
  const offLevel = listen<{
    mic: number;
    system: number;
    system_dead_ms?: number;
    hint?: SilenceHint | null;
    mic_name?: string | null;
  }>("meeting-level", (e) => {
    if (!store.getState().recording) return;
    const now = Date.now();
    const { mic, system, system_dead_ms, hint, mic_name } = e.payload;
    store.setState((s) => ({
      mic,
      system,
      systemDeadMs: system_dead_ms ?? 0,
      hint: hint ?? null,
      micName: mic_name ?? null,
      micHeardAt: mic > SILENCE_RMS ? now : s.micHeardAt,
      systemHeardAt: system > SILENCE_RMS ? now : s.systemHeardAt,
    }));
  });
  return () => {
    offChanged.then((fn) => fn());
    offOpen.then((fn) => fn());
    offReminderSettings.then((fn) => fn());
    offLevel.then((fn) => fn());
  };
}
