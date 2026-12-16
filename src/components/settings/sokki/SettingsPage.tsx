import { hasMeetings } from "@/lib/platform";
import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { getVersion } from "@tauri-apps/api/app";
import { ChevronRight, ArrowLeft, Compass } from "lucide-react";
import { useSettings } from "@/hooks/useSettings";
import { useOsType } from "@/hooks/useOsType";
import type { OverlayStyle, ShortcutActivation } from "@/bindings";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import { SettingContainer } from "@/components/ui/SettingContainer";
import { ShortcutInput } from "../ShortcutInput";
import { AutostartToggle } from "../AutostartToggle";
import { ThemeSelector } from "../ThemeSelector";
import { AppLanguageSelector } from "../AppLanguageSelector";
import { PasteMethodSetting } from "../PasteMethod";
import { ClipboardHandlingSetting } from "../ClipboardHandling";
import { AutoSubmit } from "../AutoSubmit";
import { AppendTrailingSpace } from "../AppendTrailingSpace";
import { FillerWordRemoval } from "../FillerWordRemoval";
import { DictationCleanup } from "../DictationCleanup";
import { DictationCleanupCli } from "../DictationCleanupCli";
import { Autocorrect } from "../Autocorrect";
import { VoiceActivityDetection } from "../VoiceActivityDetection";
import { ModelUnloadTimeoutSetting } from "../ModelUnloadTimeout";
import { TranslateToEnglish } from "../TranslateToEnglish";
import { AppDataDirectory } from "../AppDataDirectory";
import { LogDirectory } from "../debug/LogDirectory";
import { KeepRecordings } from "./KeepRecordings";
import { PrivacyGroup } from "./PrivacyGroup";
import { SoundGroup } from "./SoundPage";
import { SharingGroup } from "./SharingGroup";
import { DataGroup } from "./DataGroup";
import { MilestoneCard, SPONSORS_LIVE } from "./MilestoneCard";
import { AiProgramsGroup } from "./AiProgramsGroup";
import { DeveloperGroup } from "./DeveloperGroup";
import { Page, PageHeader, Segmented } from "./parts";
import { CoachGroup } from "./CoachGroup";
import { TasksPageToggle } from "../tasks/TasksPageToggle";
import { openCoach } from "../coach/open";
import { PromptPage } from "../prompts/PromptPage";
import { SettingsNav, SETTINGS_PARTS } from "../prompts/SettingsNav";
import { PromptsIndex } from "../prompts/PromptsIndex";
import { SpeakersPage } from "../speakers/SpeakersPage";
import { SokkiVocabularyPage } from "./VocabularyPage";
import {
  peekSettingsPage,
  takeSettingsPage,
  SettingsCrumbs,
  SETTINGS_PAGE_EVENT,
  type SettingsPageTarget,
} from "./settingsPages";
import { peekPrompt, takePrompt, type PromptTarget } from "../prompts/prompts";
import {
  peekSettingsFocus,
  takeSettingsFocus,
  SETTINGS_ANCHOR,
  type SettingsFocus,
} from "./settingsFocus";

/** Classic / Mini / None, as Superwhisper calls it. */
const RecordingWindow: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting } = useSettings();
  const style = (getSetting("overlay_style") ?? "live") as OverlayStyle;
  return (
    <SettingContainer
      title={t("sokki.settings.window")}
      description={t("sokki.settings.windowDescription")}
      grouped
    >
      <Segmented<OverlayStyle>
        label={t("sokki.settings.window")}
        value={style}
        onChange={(v) => void updateSetting("overlay_style", v)}
        options={[
          { value: "live", label: t("sokki.settings.windowLive") },
          { value: "minimal", label: t("sokki.settings.windowMini") },
          { value: "none", label: t("sokki.settings.windowNone") },
        ]}
      />
    </SettingContainer>
  );
};

/** How the dictation key works; the line under it explains the chosen one. */
const DictationMode: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting } = useSettings();
  const mode = (getSetting("shortcut_activation") ??
    "hold_or_toggle") as ShortcutActivation;
  const explain: Record<ShortcutActivation, string> = {
    hold_or_toggle: t("sokki.settings.modeAutoDescription"),
    push_to_talk: t("sokki.settings.modeHoldDescription"),
    toggle: t("sokki.settings.modeTapDescription"),
  };
  return (
    <SettingContainer
      title={t("sokki.settings.mode")}
      description={explain[mode]}
      grouped
    >
      <Segmented<ShortcutActivation>
        label={t("sokki.settings.mode")}
        value={mode}
        onChange={(v) => void updateSetting("shortcut_activation", v)}
        options={[
          { value: "hold_or_toggle", label: t("sokki.settings.modeAuto") },
          { value: "push_to_talk", label: t("sokki.settings.modeHold") },
          { value: "toggle", label: t("sokki.settings.modeTap") },
        ]}
      />
    </SettingContainer>
  );
};

const OverlayPosition: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting } = useSettings();
  const pos = getSetting("overlay_position") === "top" ? "top" : "bottom";
  return (
    <SettingContainer
      title={t("settings.advanced.overlay.position.title")}
      description={t("settings.advanced.overlay.position.description")}
      grouped
    >
      <Segmented<"top" | "bottom">
        label={t("settings.advanced.overlay.position.title")}
        value={pos}
        onChange={(v) => void updateSetting("overlay_position", v)}
        options={[
          {
            value: "top",
            label: t("settings.advanced.overlay.position.options.top"),
          },
          {
            value: "bottom",
            label: t("settings.advanced.overlay.position.options.bottom"),
          },
        ]}
      />
    </SettingContainer>
  );
};

/** One part of the long page: its groups, spaced like the page's. */
const PART = "flex flex-col gap-7 scroll-mt-4 empty:hidden";

/** Sokki's settings: look, shortcuts, app; the rest behind Advanced. */
export const SokkiSettingsPage: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const osType = useOsType();
  // Discard is only offered where a dictation keeps running after the key
  // is let go (Auto after a tap, and Tap); in Hold, letting go ends it.
  const activation = (getSetting("shortcut_activation") ??
    "hold_or_toggle") as ShortcutActivation;
  const [advanced, setAdvanced] = useState(false);
  // Opened from another page at one group (the coach's gear): a bar back
  // stays on top, the group glows once.
  const [from, setFrom] = useState<SettingsFocus | null>(peekSettingsFocus);
  const [glow, setGlow] = useState(false);
  useEffect(() => {
    const arrive = () => {
      const f = takeSettingsFocus();
      if (!f) return;
      setAdvanced(false);
      setFrom(f);
      setGlow(false);
      window.requestAnimationFrame(() => {
        document
          .getElementById(SETTINGS_ANCHOR[f.group])
          ?.scrollIntoView({ block: "start", behavior: "smooth" });
        // The glow starts once the scroll has arrived.
        window.setTimeout(() => setGlow(true), 450);
      });
    };
    arrive();
    window.addEventListener("sokki-settings-focus", arrive);
    return () => window.removeEventListener("sokki-settings-focus", arrive);
  }, []);
  useEffect(() => {
    if (!glow) return;
    const id = window.setTimeout(() => setGlow(false), 2000);
    return () => window.clearTimeout(id);
  }, [glow]);
  // Einstellungen › Prompts: a page of its own, also opened from a
  // meeting's summary.
  const [prompt, setPrompt] = useState<PromptTarget | null>(peekPrompt);
  useEffect(() => {
    const open = () => {
      const p = takePrompt();
      if (!p) return;
      setPrompt(p);
      setPage(null);
    };
    open();
    window.addEventListener("sokki-settings-prompt", open);
    return () => window.removeEventListener("sokki-settings-prompt", open);
  }, []);
  // Personen, Wörterbuch and the prompts' list: pages of their own (Leiste
  // 1, Robin 8.12.2026), opened from the sub-sidebar or another page.
  const [page, setPage] = useState<SettingsPageTarget | null>(peekSettingsPage);
  useEffect(() => {
    const open = () => {
      const p = takeSettingsPage();
      if (!p) return;
      setPrompt(null);
      setAdvanced(false);
      setPage(p);
    };
    open();
    window.addEventListener(SETTINGS_PAGE_EVENT, open);
    return () => window.removeEventListener(SETTINGS_PAGE_EVENT, open);
  }, []);
  const [section, setSection] = useState<string>(SETTINGS_PARTS[0]);
  const scroller = useRef<HTMLDivElement>(null);
  const jumpTo = (id: string) => {
    setPrompt(null);
    setPage(null);
    setAdvanced(false);
    setSection(id);
    // Twice: back from a page, the long page is drawn first.
    window.requestAnimationFrame(() =>
      window.requestAnimationFrame(() =>
        document.getElementById(id)?.scrollIntoView({ block: "start" }),
      ),
    );
  };
  const toSettings = () => {
    setPrompt(null);
    setPage(null);
    setAdvanced(false);
  };
  // The group at the top of what is shown is the one marked in the nav.
  const onScroll = () => {
    const box = scroller.current;
    if (!box || prompt || page || advanced) return;
    const top = box.getBoundingClientRect().top + 80;
    const atEnd = box.scrollTop + box.clientHeight >= box.scrollHeight - 2;
    // At the very end the last groups can't reach the top: keep the click's.
    if (atEnd) return;
    let now: string = SETTINGS_PARTS[0];
    for (const id of SETTINGS_PARTS) {
      const el = document.getElementById(id);
      if (el && el.getBoundingClientRect().top <= top) now = id;
    }
    setSection(now);
  };
  const [version, setVersion] = useState("");
  useEffect(() => {
    void getVersion()
      .then(setVersion)
      .catch(() => {});
  }, []);

  const frame = (content: React.ReactNode, bare = false) => (
    <div className="flex min-h-0 flex-1" data-settings>
      <SettingsNav
        section={prompt || page ? null : section}
        page={prompt ? "prompts" : (page?.page ?? null)}
        onSection={jumpTo}
        onPage={(p) => {
          setPrompt(null);
          setAdvanced(false);
          setPage({ page: p });
        }}
      />
      {bare ? (
        <div className="flex min-w-0 flex-1 flex-col" data-settings-page>
          {content}
        </div>
      ) : (
        <div
          ref={scroller}
          onScroll={onScroll}
          className="relative min-w-0 flex-1 overflow-y-auto overflow-x-hidden px-8"
          data-settings-scroll
        >
          {content}
        </div>
      )}
    </div>
  );

  if (prompt) {
    return frame(
      <PromptPage
        key={prompt.name}
        target={prompt}
        onBack={toSettings}
        // Opened from the list of prompts: back to it too.
        via={
          prompt.meeting
            ? undefined
            : {
                label: t("prompts.group"),
                onClick: () => {
                  setPrompt(null);
                  setPage({ page: "prompts" });
                },
              }
        }
      />,
    );
  }

  if (page?.page === "people") {
    return frame(
      <SpeakersPage
        key={page.person ?? ""}
        person={page.person}
        crumbs={
          <SettingsCrumbs
            meeting={page.meeting}
            onSettings={toSettings}
            current={t("speakers.people")}
          />
        }
      />,
      true,
    );
  }

  if (page?.page === "vocabulary") {
    return frame(
      <SokkiVocabularyPage
        crumbs={
          <SettingsCrumbs
            onSettings={toSettings}
            current={t("sokki.nav.vocabulary")}
          />
        }
      />,
    );
  }

  if (page?.page === "prompts") {
    return frame(
      <PromptsIndex
        onOpen={(name) => setPrompt({ name })}
        crumbs={
          <SettingsCrumbs
            onSettings={toSettings}
            current={t("prompts.group")}
          />
        }
      />,
    );
  }

  if (advanced) {
    return frame(
      <Page>
        <button
          type="button"
          onClick={() => setAdvanced(false)}
          className="self-start inline-flex items-center gap-1.5 text-[13px] text-ink-2 hover:text-text px-1 cursor-pointer"
        >
          <ArrowLeft width={14} height={14} />
          {t("sokki.settings.title")}
        </button>
        <PageHeader
          title={t("sokki.settings.advanced")}
          description={t("sokki.settings.advancedDescription")}
        />
        <SettingsGroup title={t("sokki.settings.textInput")}>
          <PasteMethodSetting descriptionMode="inline" grouped />
          <ClipboardHandlingSetting descriptionMode="inline" grouped />
          <AutoSubmit descriptionMode="inline" grouped />
          <AppendTrailingSpace descriptionMode="inline" grouped />
        </SettingsGroup>
        <SettingsGroup title={t("sokki.settings.transcription")}>
          <FillerWordRemoval descriptionMode="inline" grouped />
          <VoiceActivityDetection descriptionMode="inline" grouped />
          <TranslateToEnglish descriptionMode="inline" grouped />
          <ModelUnloadTimeoutSetting descriptionMode="inline" grouped />
        </SettingsGroup>
        <SettingsGroup title={t("sokki.settings.application")}>
          <OverlayPosition />
          <AppDataDirectory descriptionMode="inline" grouped />
          <LogDirectory grouped />
        </SettingsGroup>
      </Page>,
    );
  }

  return frame(
    <Page>
      {from && (
        <nav
          className="sticky top-0 z-10 -mt-4 -mb-3 flex h-11 items-center gap-1.5 border-b border-line bg-background/90 px-1 text-[13px] text-ink-2 backdrop-blur"
          data-settings-crumb
        >
          <button
            type="button"
            onClick={() => openCoach({ kind: "profile" })}
            aria-label={t("coach.settings.crumbLabel")}
            className="-ml-2 inline-flex items-center gap-1.5 rounded-[7px] px-2 py-1 text-text cursor-pointer hover:bg-wash focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
          >
            <Compass width={14} height={14} aria-hidden="true" />
            {t("coach.title")}
          </button>
          <ChevronRight width={13} height={13} aria-hidden="true" />
          <span aria-current="page">{t("sokki.settings.title")}</span>
        </nav>
      )}
      <PageHeader title={t("sokki.settings.title")} />
      {/* The parts the sub-sidebar names (Leiste 1): Allgemein, Diktat,
          Meetings, Coach, Daten & Teilen, Entwickler. */}
      <div id="settings-part-general" className={PART}>
        <SettingsGroup
          title={t("sokki.settings.appearance")}
          anchor="sokki-settings-appearance"
        >
          <ThemeSelector descriptionMode="inline" grouped />
          <RecordingWindow />
          <AppLanguageSelector descriptionMode="inline" grouped />
        </SettingsGroup>
        <div id="sokki-settings-sound" className="scroll-mt-14">
          <SoundGroup />
        </div>
        <SettingsGroup
          title={t("sokki.settings.application")}
          anchor="sokki-settings-application"
        >
          <AutostartToggle descriptionMode="inline" grouped />
          <KeepRecordings />
        </SettingsGroup>
      </div>
      <div id="settings-part-dictation" className={PART}>
        <SettingsGroup
          title={t("sokki.settings.dictation")}
          anchor="sokki-settings-dictation"
        >
          <ShortcutInput
            shortcutId="transcribe"
            grouped
            descriptionMode="inline"
            title={t("sokki.settings.startDictation")}
            description=""
          />
          <DictationMode />
          <DictationCleanup descriptionMode="inline" grouped />
          <DictationCleanupCli descriptionMode="inline" grouped />
          {activation !== "push_to_talk" && (
            <ShortcutInput
              shortcutId="cancel"
              grouped
              descriptionMode="inline"
              title={t("sokki.settings.discardDictation")}
              description=""
            />
          )}
        </SettingsGroup>
        {(osType === "macos" || osType === "windows") && (
          <SettingsGroup
            title={t("sokki.settings.typing")}
            anchor="sokki-settings-typing"
          >
            <Autocorrect descriptionMode="inline" grouped />
          </SettingsGroup>
        )}
      </div>
      <div id="settings-part-meetings" className={PART}>
        {hasMeetings(osType) && (
          <SettingsGroup
            title={t("sokki.settings.meetings")}
            anchor="sokki-settings-meetings"
          >
            <ShortcutInput
              shortcutId="meeting"
              grouped
              descriptionMode="inline"
              title={t("sokki.settings.startMeeting")}
              description={t("sokki.settings.startMeetingDescription")}
            />
            <TasksPageToggle />
          </SettingsGroup>
        )}
      </div>
      <div id="settings-part-coach" className={PART}>
        {hasMeetings(osType) && <CoachGroup glow={glow} />}
      </div>
      <div id="settings-part-data" className={PART}>
        {osType === "macos" && <PrivacyGroup />}
        <div id="sokki-settings-sharing" className="scroll-mt-14 empty:hidden">
          <SharingGroup />
        </div>
        <DataGroup />
        {SPONSORS_LIVE && <MilestoneCard />}
      </div>
      <div id="settings-part-developer" className={PART}>
        <div id="sokki-settings-ai" className="scroll-mt-14 empty:hidden">
          <AiProgramsGroup />
        </div>
        <div
          id="sokki-settings-developer"
          className="scroll-mt-14 empty:hidden"
        >
          <DeveloperGroup />
        </div>
      </div>
      <button
        type="button"
        onClick={() => setAdvanced(true)}
        className="vb-card flex items-center justify-between px-4 min-h-[52px] text-[14px] font-medium cursor-pointer hover:bg-wash text-start focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
      >
        {t("sokki.settings.advanced")}
        <ChevronRight width={16} height={16} className="text-ink-3" />
      </button>
      <p className="px-1 text-xs text-ink-3">
        {t("sokki.settings.version", { version })} ·{" "}
        {t("sokki.settings.basedOn")}
      </p>
    </Page>,
  );
};
