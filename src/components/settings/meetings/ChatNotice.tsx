import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type ChatNoticeMode,
  type MeetingSettings as MeetingSettingsType,
} from "@/bindings";
import { Dropdown } from "../../ui/Dropdown";

/** Where the chat row's gear lands (meeting/chat_notice.rs). */
export const CHAT_NOTICE_ANCHOR = "meeting-chat-notice-setting";

const MODES: ChatNoticeMode[] = ["ask", "always", "never"];

/**
 * "Jedes Mal fragen · Immer posten · Nie" (canvas
 * Chat-Hinweis-Erinnerung-3, Robin's pick 2026-12-06). Also on the
 * Workflows page.
 */
export const ChatNoticeChoice: React.FC<{
  mode: ChatNoticeMode;
  onChange: (mode: ChatNoticeMode) => void;
  className?: string;
}> = ({ mode, onChange, className = "min-w-40" }) => {
  const { t } = useTranslation();
  const label: Record<ChatNoticeMode, string> = {
    ask: t("meetings.settings.chatNoticeAsk"),
    always: t("meetings.settings.chatNoticeAlways"),
    never: t("meetings.settings.chatNoticeNever"),
  };
  return (
    <div data-chat-notice={mode}>
      <Dropdown
        className={className}
        selectedValue={mode}
        options={MODES.map((m) => ({ value: m, label: label[m] }))}
        onSelect={(v) => onChange(v as ChatNoticeMode)}
      />
    </div>
  );
};

/**
 * Sokki's own line for the chat, in the app's language: what the field
 * shows while the user wrote none.
 */
function useDefaultLine(): string {
  const { i18n } = useTranslation();
  const german = i18n.language.startsWith("de");
  const [line, setLine] = useState("");
  useEffect(() => {
    void commands
      .chatNoticeDefaultLine(german)
      .then(setLine)
      .catch(() => setLine(""));
  }, [german]);
  return line;
}

/**
 * Settings › Meetings: the choice, and the line that goes into the chat,
 * which the user can change (Robin, 2026-12-07). Empty or Sokki's own line
 * saves as "" so Sokki's line follows the app's language. The chat row's
 * gear scrolls here and marks it.
 */
export const ChatNoticeSetting: React.FC<{
  meetingSettings: MeetingSettingsType;
  save: (patch: Partial<MeetingSettingsType>) => Promise<void>;
}> = ({ meetingSettings, save }) => {
  const { t } = useTranslation();
  const fallback = useDefaultLine();
  const own = meetingSettings.chat_notice_text ?? "";
  const [draft, setDraft] = useState(own || fallback);
  const [flash, setFlash] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => setDraft(own || fallback), [own, fallback]);
  useEffect(() => {
    const focus = () => {
      ref.current?.scrollIntoView({ block: "center" });
      setFlash(true);
      if (window.location.hash)
        history.replaceState(null, "", window.location.pathname);
    };
    if (window.location.hash.includes(CHAT_NOTICE_ANCHOR)) focus();
    window.addEventListener("sokki-focus-chat-notice", focus);
    return () => window.removeEventListener("sokki-focus-chat-notice", focus);
  }, []);
  useEffect(() => {
    if (!flash) return;
    const id = window.setTimeout(() => setFlash(false), 1800);
    return () => window.clearTimeout(id);
  }, [flash]);
  const commit = () => {
    const text = draft.replace(/\s+/g, " ").trim();
    const next = text === fallback ? "" : text;
    if (!next) setDraft(fallback);
    if (next !== own) void save({ chat_notice_text: next });
  };
  return (
    <div
      ref={ref}
      id={CHAT_NOTICE_ANCHOR}
      className={`flex items-start justify-between gap-8 px-4 py-3 rounded-lg transition-shadow duration-500 ${
        flash ? "ring-2 ring-logo-primary ring-inset" : ""
      }`}
    >
      <div className="min-w-0 flex-1">
        <h3 className="text-[14px] font-medium leading-5">
          {t("meetings.settings.chatNotice")}
        </h3>
        <p className="text-[12.5px] leading-[18px] text-ink-3 mt-0.5">
          {t("meetings.settings.chatNoticeDescription")}
        </p>
        <textarea
          value={draft}
          rows={2}
          maxLength={300}
          spellCheck={false}
          aria-label={t("meetings.settings.chatNoticeText")}
          className="mt-2 block w-full resize-none rounded-lg border border-transparent bg-wash px-3 py-2 text-[12.5px] leading-[18px] text-ink-2 transition-colors hover:border-line-strong focus:border-logo-primary focus:outline-none"
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              e.currentTarget.blur();
            }
          }}
        />
        <p className="text-[12px] leading-[17px] text-ink-3 mt-1">
          {own ? (
            <button
              type="button"
              className="text-accent-ink hover:underline"
              onClick={() => void save({ chat_notice_text: "" })}
            >
              {t("meetings.settings.chatNoticeReset")}
            </button>
          ) : (
            t("meetings.settings.chatNoticeTextHint")
          )}
        </p>
      </div>
      <div className="shrink-0 pt-0.5">
        <ChatNoticeChoice
          mode={meetingSettings.chat_notice ?? "never"}
          onChange={(chat_notice) => void save({ chat_notice })}
        />
      </div>
    </div>
  );
};
