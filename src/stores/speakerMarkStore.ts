import { create } from "zustand";

/** Transcript lines the speaker card points at (design B "Sprecher
 * korrigieren", Robin 16 Dec 2026): while "Das war jemand anderes" is open
 * the lines of `speaker` are marked ("preview"); right after a pick they
 * carry `to` at once and flash ("moved"), before the note reloads. */
export type SpeakerMark = {
  meetingId: string;
  speaker: string;
  mode: "preview" | "moved";
  to?: string;
};

interface SpeakerMarkState {
  mark: SpeakerMark | null;
  setMark: (mark: SpeakerMark | null) => void;
  /** Names Sokki guessed, per meeting id: dotted in the transcript too. */
  guessed: Record<string, string[]>;
  setGuessed: (meetingId: string, names: string[]) => void;
}

export const useSpeakerMark = create<SpeakerMarkState>((set) => ({
  mark: null,
  setMark: (mark) => set({ mark }),
  guessed: {},
  setGuessed: (meetingId, names) =>
    set((s) => ({ guessed: { ...s.guessed, [meetingId]: names } })),
}));
