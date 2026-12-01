import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Loader2, Play, Square } from "lucide-react";
import { commands } from "@/bindings";
import { formatStamp } from "./MeetingDetails";

/** How much one press plays: enough to hear the moment and what follows. */
const SPAN_S = 120;

let playing: HTMLAudioElement | null = null;

/** Plays a meeting from a moment, while its recording exists. One clip
 * at a time in the whole window. Reused by search results and by sharing
 * one meeting (card ask-meetings, then B). */
export const PlayFrom: React.FC<{
  meetingId: string;
  startS: number;
  endS?: number;
  className?: string;
}> = ({ meetingId, startS, endS, className }) => {
  const { t } = useTranslation();
  const [state, setState] = useState<"loading" | "on" | null>(null);
  const mine = useRef<HTMLAudioElement | null>(null);
  useEffect(() => () => mine.current?.pause(), []);
  useEffect(() => {
    mine.current?.pause();
    setState(null);
  }, [meetingId, startS]);
  const at = formatStamp(startS);
  const toggle = async () => {
    if (state) {
      mine.current?.pause();
      setState(null);
      return;
    }
    playing?.pause();
    setState("loading"); // shown at once; the sound follows
    const r = await commands.meetingClip(
      meetingId,
      startS,
      endS ?? startS + SPAN_S,
    );
    if (r.status !== "ok") return setState(null);
    const audio = new Audio(r.data);
    playing = audio;
    mine.current = audio;
    audio.onended = () => setState(null);
    audio.onpause = () => setState(null);
    try {
      await audio.play();
      setState("on");
    } catch {
      setState(null);
    }
  };
  return (
    <button
      type="button"
      data-play-from={at}
      onClick={() => void toggle()}
      className={`h-8 inline-flex items-center gap-2 rounded-lg bg-wash px-3 text-[13px] font-medium text-text hover:bg-line cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary ${className ?? ""}`}
    >
      {state === "loading" ? (
        <Loader2 width={14} height={14} className="animate-spin" />
      ) : state === "on" ? (
        <Square width={12} height={12} fill="currentColor" />
      ) : (
        <Play width={13} height={13} fill="currentColor" />
      )}
      {state === "on"
        ? t("meetings.details.playStop")
        : t("meetings.details.playFrom", { time: at })}
    </button>
  );
};
