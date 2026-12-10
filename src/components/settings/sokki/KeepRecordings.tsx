import React from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type MeetingSettings,
  type RecordingRetentionPeriod,
} from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { Dropdown } from "@/components/ui/Dropdown";
import { SettingContainer } from "@/components/ui/SettingContainer";

/** One choice for how long dictation and meeting recordings are kept. */
const CHOICES = [
  { value: "days3", days: 3, key: "days3" },
  { value: "weeks2", days: 14, key: "weeks2" },
  { value: "months3", days: 90, key: "months3" },
  { value: "never", days: 36500, key: "forever" },
] as const;

/** Meetings' sound goes right after the note; dictations unchanged. */
const AFTER_NOTE = "after_note";

export const KeepRecordings: React.FC = () => {
  const { t } = useTranslation();
  const { settings, getSetting, updateSetting, refreshSettings } =
    useSettings();
  const meetingAudioDays = (settings?.meetings as MeetingSettings | undefined)
    ?.keep_audio_days;
  // 0: meetings lose their sound right after the note (Robin, 10 Dec
  // 2026: "Tonspuren direkt nach dem transcript gelöscht"). Dictations
  // keep their own period then.
  const current =
    meetingAudioDays === 0
      ? AFTER_NOTE
      : (getSetting("recording_retention_period") ?? "preserve_limit");
  const options = [
    { value: AFTER_NOTE, label: t("sokki.keep.afterNote") },
    ...CHOICES.map((c) => ({
      value: c.value as string,
      label: t(`sokki.keep.${c.key}`),
    })),
  ];
  if (current !== AFTER_NOTE && !CHOICES.some((c) => c.value === current)) {
    options.unshift({
      value: current,
      label: t("sokki.keep.latest", {
        count: getSetting("history_limit") ?? 5,
      }),
    });
  }
  const choose = async (value: string) => {
    const meetings = settings?.meetings as MeetingSettings | undefined;
    if (value === AFTER_NOTE) {
      if (meetings) {
        await commands.setMeetingSettings({ ...meetings, keep_audio_days: 0 });
        await refreshSettings();
      }
      return;
    }
    const c = CHOICES.find((x) => x.value === value);
    if (!c) return;
    // Stored as "days3" etc. (serde), though the generated type says "days_3".
    await updateSetting(
      "recording_retention_period",
      c.value as unknown as RecordingRetentionPeriod,
    );
    if (meetings) {
      await commands.setMeetingSettings({
        ...meetings,
        keep_audio_days: c.days,
      });
      await refreshSettings();
    }
  };
  return (
    <SettingContainer
      title={t("sokki.keep.title")}
      description={t("sokki.keep.description")}
      grouped
    >
      <Dropdown
        className="min-w-52"
        selectedValue={current}
        options={options}
        onSelect={(v) => void choose(v)}
      />
    </SettingContainer>
  );
};
