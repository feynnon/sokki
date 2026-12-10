import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  events,
  type MeetingClips,
  type MeetingSettings,
  type VoiceDataStats,
} from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { Dropdown } from "@/components/ui/Dropdown";
import { Button } from "@/components/ui/Button";
import { SettingContainer } from "@/components/ui/SettingContainer";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import { ToggleSwitch } from "@/components/ui/ToggleSwitch";
import { duration } from "./DataGroup";

/** How long a meeting's sound stays after its note is written. 0: deleted
 * right after the note (`meetings.keep_audio_days`). */
export const AUDIO_DAYS = [0, 3, 14, 90, 36500] as const;
const VIDEO_DAYS = [7, 30, 90, 365, 0] as const;
const CLIPS: MeetingClips[] = ["days30", "none", "keep"];

/** Settings › Daten & Teilen › Datenschutz: everything Sokki keeps of a
 * meeting, each in one plain line, for a business user who records client
 * meetings and has to put Sokki into their data-protection agreement
 * (10 Dec 2026, docs/research/privacy-for-business-2026-12.md; design
 * `Datenschutz-1-Eine-Gruppe`). The sound, the user's own sound clips, the
 * voices Sokki recognises, the videos and the notes mail. */
export const PrivacyGroup: React.FC = () => {
  const { t } = useTranslation();
  const { settings, refreshSettings } = useSettings();
  const meetings = settings?.meetings as MeetingSettings | undefined;
  const [stats, setStats] = useState<VoiceDataStats | null>(null);

  const load = useCallback(async () => {
    const r = await commands.voiceDataStats();
    if (r.status === "ok") setStats(r.data);
  }, []);
  useEffect(() => {
    void load();
    const unlisten = events.meetingChanged.listen(() => void load());
    return () => {
      void unlisten.then((fn) => fn());
    };
  }, [load]);

  if (!meetings) return null;
  const save = async (patch: Partial<MeetingSettings>) => {
    await commands.setMeetingSettings({ ...meetings, ...patch });
    await refreshSettings();
    // Turning clips off deletes them in the background.
    window.setTimeout(() => void load(), 800);
  };

  const audioDays = meetings.keep_audio_days ?? 0;
  const sampleHours = meetings.speaker_sample_hours ?? 48;
  // Right after the note comes in two kinds: with a sample of each speaker
  // for 48 hours (the default, Robin 10 Dec 2026), or with no sound at all.
  const audioValue =
    audioDays === 0 ? (sampleHours > 0 ? "after" : "nothing") : String(audioDays);
  const audioLabel = (d: number) =>
    d >= 36500
      ? t("sokki.privacy.audio.forever")
      : t("sokki.privacy.audio.days", { count: d });
  const audioOptions = [
    { value: "after", label: t("sokki.privacy.audio.afterNote") },
    { value: "nothing", label: t("sokki.privacy.audio.afterNoteNoSample") },
    ...AUDIO_DAYS.filter((d) => d > 0).map((d) => ({
      value: String(d),
      label: audioLabel(d),
    })),
  ];
  if (audioDays > 0 && !AUDIO_DAYS.some((d) => d === audioDays))
    audioOptions.push({
      value: String(audioDays),
      label: audioLabel(audioDays),
    });
  const chooseAudio = (v: string) =>
    v === "after"
      ? save({
          keep_audio_days: 0,
          speaker_sample_hours: sampleHours > 0 ? sampleHours : 48,
        })
      : v === "nothing"
        ? save({ keep_audio_days: 0, speaker_sample_hours: 0 })
        : save({ keep_audio_days: Number(v) });

  const videoDays = meetings.keep_video_days ?? 90;
  const videoLabel = (d: number) =>
    d === 0
      ? t("meetings.settings.keepVideoForever")
      : d === 365
        ? t("meetings.settings.keepVideoYear")
        : t("meetings.settings.keepVideoDays", { count: d });
  const videoOptions = VIDEO_DAYS.map((d) => ({
    value: String(d),
    label: videoLabel(d),
  }));
  if (!VIDEO_DAYS.some((d) => d === videoDays))
    videoOptions.unshift({
      value: String(videoDays),
      label: videoLabel(videoDays),
    });

  const clips = meetings.meeting_clips ?? "days30";
  const clipSeconds = stats?.seconds_by_source?.meeting ?? 0;
  const mailOn = meetings.mail_notes_auto;
  const mailText = !mailOn
    ? t("sokki.privacy.mail.off")
    : meetings.mail_transcript
      ? t("sokki.privacy.mail.onTranscript")
      : t("sokki.privacy.mail.on");

  return (
    <SettingsGroup
      title={t("sokki.privacy.title")}
      description={t("sokki.privacy.description")}
      anchor="sokki-settings-privacy"
    >
      <SettingContainer
        title={t("sokki.privacy.audio.title")}
        description={
          audioValue === "after"
            ? t("sokki.privacy.audio.descriptionSample", {
                count: sampleHours,
              })
            : t("sokki.privacy.audio.description")
        }
        descriptionMode="inline"
        grouped
      >
        <div data-privacy-audio={audioValue}>
          <Dropdown
            className="min-w-52"
            selectedValue={audioValue}
            options={audioOptions}
            onSelect={(v) => void chooseAudio(v)}
          />
        </div>
      </SettingContainer>
      <SettingContainer
        title={t("sokki.privacy.clips.title")}
        description={
          clipSeconds > 0
            ? t("sokki.privacy.clips.descriptionKept", {
                duration: duration(clipSeconds),
              })
            : t("sokki.privacy.clips.description")
        }
        descriptionMode="inline"
        grouped
        details={{
          label: t("sokki.privacy.clips.detailsLabel"),
          content: t("sokki.privacy.clips.details"),
        }}
      >
        <div data-privacy-clips={clips}>
          <Dropdown
            className="min-w-44"
            selectedValue={clips}
            options={CLIPS.map((c) => ({
              value: c,
              label: t(`sokki.privacy.clips.${c}`),
            }))}
            onSelect={(v) => void save({ meeting_clips: v as MeetingClips })}
          />
        </div>
      </SettingContainer>
      <div data-privacy-voice={meetings.only_my_voice ? "on" : "off"}>
        <ToggleSwitch
          checked={meetings.only_my_voice ?? false}
          onChange={(v) => void save({ only_my_voice: v })}
          label={t("sokki.privacy.voice.title")}
          description={t("sokki.privacy.voice.description")}
          descriptionMode="inline"
          grouped
          details={{
            label: t("sokki.privacy.voice.detailsLabel"),
            content: t("sokki.privacy.voice.details"),
          }}
        />
      </div>
      <SettingContainer
        title={t("sokki.privacy.video.title")}
        description={t("sokki.privacy.video.description")}
        descriptionMode="inline"
        grouped
      >
        <div data-privacy-video={videoDays}>
          <Dropdown
            className="min-w-40"
            selectedValue={String(videoDays)}
            options={videoOptions}
            onSelect={(v) => void save({ keep_video_days: Number(v) })}
          />
        </div>
      </SettingContainer>
      <SettingContainer
        title={t("sokki.privacy.mail.title")}
        description={mailText}
        descriptionMode="inline"
        grouped
      >
        <div data-privacy-mail={mailOn ? "on" : "off"}>
          <Button
            variant="secondary"
            size="sm"
            onClick={() =>
              window.dispatchEvent(
                new CustomEvent("sokki-open-section", { detail: "workflows" }),
              )
            }
          >
            {t("sokki.privacy.mail.change")}
          </Button>
        </div>
      </SettingContainer>
    </SettingsGroup>
  );
};
