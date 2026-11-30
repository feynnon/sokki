import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Loader2, Play, Square } from "lucide-react";
import { commands, type MeetingRecord } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { Switch } from "@/components/ui/Switch";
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

/** "Keep this meeting's recording": a per-meeting exception to
 * `meetings.keep_audio_days`, from the start of the recording until the
 * audio is gone. Hidden when recordings are kept anyway. */
export const KeepRecording: React.FC<{
  record: MeetingRecord;
  onChanged: () => void;
}> = ({ record, onChanged }) => {
  const { t } = useTranslation();
  const { settings } = useSettings();
  const days = settings?.meetings?.keep_audio_days ?? 0;
  const [keep, setKeep] = useState(!!record.keep_audio);
  useEffect(() => setKeep(!!record.keep_audio), [record.id, record.keep_audio]);
  if (record.audio_deleted || record.sample || days >= 36500) return null;
  const flip = async (on: boolean) => {
    setKeep(on); // at once; the store follows
    const r = await commands.setMeetingKeepAudio(record.id, on);
    if (r.status !== "ok") setKeep(!on);
    onChanged();
  };
  const hint = keep
    ? t("meetings.details.keepAudioKept")
    : days === 0
      ? t("meetings.details.keepAudioHintNow")
      : t("meetings.details.keepAudioHintDays", { count: days });
  return (
    <div className="flex items-center gap-3" data-keep-audio={keep}>
      <Switch
        checked={keep}
        onChange={(on) => void flip(on)}
        ariaLabelledBy={`keep-${record.id}`}
      />
      <div className="flex flex-col">
        <span id={`keep-${record.id}`} className="text-[13px] text-text">
          {t("meetings.details.keepAudio")}
        </span>
        <span className="text-[12px] text-ink-3">{hint}</span>
      </div>
    </div>
  );
};
