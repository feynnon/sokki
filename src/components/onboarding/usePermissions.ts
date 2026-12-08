import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { platform } from "@tauri-apps/plugin-os";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  checkAccessibilityPermission,
  checkMicrophonePermission,
  requestAccessibilityPermission,
  requestMicrophonePermission,
} from "tauri-plugin-macos-permissions-api";
import { notify } from "@/stores/noticeStore";
import { commands } from "@/bindings";
import { useSettingsStore } from "@/stores/settingsStore";
import { useOnboardingStore, type Uses } from "./onboardingStore";

type PermissionStatus = "checking" | "needed" | "waiting" | "granted";
type PermissionPlatform = "macos" | "windows" | "other";

export interface Permissions {
  platform: PermissionPlatform;
  microphone: PermissionStatus;
  accessibility: PermissionStatus;
  /** The first check is done. */
  checked: boolean;
  /** System Audio Recording (macOS). macOS can't say whether it was
   * allowed, so "granted" means it was asked. */
  systemSound: PermissionStatus;
  /** Screen Recording (macOS, meetings): optional, never needed to go on
   * (Robin 8.12.2026: "Im Idealfall holen wir uns das go dafür beim
   * Onboarding … falls der User die Erlaubnis nicht gibt, dann müssen wir
   * auch Ruhe geben"). Allowing it makes macOS quit and reopen Sokki; setup
   * comes back on this screen. */
  screen: PermissionStatus;
  /** Something still needs allowing for these uses (decided by the first
   * check, so the screen stays in the flow once everything is allowed). */
  neededFor: (uses: Uses) => boolean;
  /** Everything these uses need is allowed (or asked, for system sound). */
  allGrantedFor: (uses: Uses) => boolean;
  /** Asked once already: asking again opens the OS settings instead. */
  microphoneAsked: boolean;
  /** Accessibility was asked for and is still not allowed on return from
   * System Settings: macOS likely holds an older Sokki's entry (another
   * signature, e.g. 0.2.12's), and switching that entry on never helps. */
  accessibilityRetry: boolean;
  requestMicrophone: () => Promise<void>;
  requestAccessibility: () => Promise<void>;
  requestSystemSound: () => Promise<void>;
  requestScreen: () => Promise<void>;
}

const MAX_POLLING_ERRORS = 3;
// No answer seen this long after asking: offer the button again.
const WAITING_TIMEOUT_MS = 15_000;

/**
 * Test mode (`SOKKI_TEST_FIRST_RUN`, scripts/test-first-run.sh): macOS is
 * never asked; nothing is allowed at first and asking allows it at once.
 */
const simulated = {
  on: null as Promise<boolean> | null,
  acc: false,
  mic: false,
  screen: false,
};
const isSimulated = () =>
  (simulated.on ??= commands.testSimulatedPermissions().catch(() => false));

/** macOS's answers: `[accessibility, microphone]`. */
const readMac = async (): Promise<[boolean, boolean]> =>
  (await isSimulated())
    ? [simulated.acc, simulated.mic]
    : Promise.all([
        checkAccessibilityPermission(),
        checkMicrophonePermission(),
      ]);

const currentPlatform = (): PermissionPlatform => {
  const p = platform();
  return p === "macos" ? "macos" : p === "windows" ? "windows" : "other";
};

/**
 * Microphone (macOS, Windows) and Accessibility (macOS) permissions: check,
 * request, then poll until granted. Granting Accessibility initializes input
 * so no relaunch is needed.
 */
export const usePermissions = (preview: boolean): Permissions => {
  const { t } = useTranslation();
  const refreshAudioDevices = useSettingsStore((s) => s.refreshAudioDevices);
  const refreshOutputDevices = useSettingsStore((s) => s.refreshOutputDevices);
  const [os] = useState(currentPlatform);
  const [microphone, setMicrophone] = useState<PermissionStatus>("checking");
  const [accessibility, setAccessibility] =
    useState<PermissionStatus>("checking");
  const systemSoundAsked = useOnboardingStore((s) => s.systemSoundAsked);
  const setOnboarding = useOnboardingStore((s) => s.set);
  const systemSound: PermissionStatus = systemSoundAsked ? "granted" : "needed";
  const [screen, setScreen] = useState<PermissionStatus>("checking");
  /** The first check's answers: what the flow shows doesn't change later. */
  const [first, setFirst] = useState<{
    mic: boolean;
    acc: boolean;
    sound: boolean;
    screen?: boolean;
  } | null>(null);
  const [microphoneAsked, setMicrophoneAsked] = useState(false);
  const [accessibilityRetry, setAccessibilityRetry] = useState(false);
  const pollingRef = useRef<ReturnType<typeof setInterval> | null>(null);
  /** What was asked for: polling ends once those are allowed. */
  const askedRef = useRef({ mic: false, acc: false });
  const errorCountRef = useRef(0);

  const isMacOS = os === "macos";
  const isWindows = os === "windows";
  // Typo fixes read the field you type in, through Accessibility, like
  // dictation's paste; only dictation and meetings listen.
  const needsMic = (uses: Uses) => uses.dictation || uses.meetings;
  const needsAcc = (uses: Uses) => uses.dictation || uses.autocorrect;
  const allGrantedFor = (uses: Uses) =>
    isMacOS
      ? (!needsMic(uses) || microphone === "granted") &&
        (!needsAcc(uses) || accessibility === "granted") &&
        // Screen isn't asked in setup: the first "Meeting with screen" asks.
        (!uses.meetings || systemSound === "granted")
      : isWindows
        ? microphone === "granted"
        : true;
  const neededFor = (uses: Uses) =>
    !!first &&
    ((needsMic(uses) && !first.mic) ||
      (isMacOS && needsAcc(uses) && !first.acc) ||
      (isMacOS && uses.meetings && !first.sound) ||
      // Optional, but setup is where Sokki asks for it (Robin 8.12.2026).
      (isMacOS && uses.meetings && first.screen === false));

  const hasWindowsMicrophoneAccess = useCallback(async () => {
    const status = await commands.getWindowsMicrophonePermissionStatus();
    return !status.supported || status.overall_access !== "denied";
  }, []);

  const initializeAfterAccessibility = () =>
    Promise.all([
      commands.initializeEnigo(),
      commands.initializeShortcuts(),
    ]).catch((e) => {
      console.warn("Failed to initialize after permission grant:", e);
    });

  const stopPolling = () => {
    if (pollingRef.current) {
      clearInterval(pollingRef.current);
      pollingRef.current = null;
    }
  };

  const onAllGranted = useCallback(async () => {
    await Promise.all([refreshAudioDevices(), refreshOutputDevices()]);
  }, [refreshAudioDevices, refreshOutputDevices]);

  // The first check: decides whether the Permissions screen is part of the flow.
  useEffect(() => {
    if (preview) {
      setAccessibility(isMacOS ? "needed" : "granted");
      setMicrophone(os === "other" ? "granted" : "needed");
      setScreen(isMacOS ? "needed" : "granted");
      setFirst({
        mic: os === "other",
        acc: !isMacOS,
        sound: !isMacOS,
        screen: !isMacOS,
      });
      return;
    }
    if (os === "other") {
      setAccessibility("granted");
      setMicrophone("granted");
      setScreen("granted");
      setFirst({ mic: true, acc: true, sound: true });
      return;
    }
    const check = async () => {
      if (isMacOS) {
        try {
          const [acc, mic] = await readMac();
          const scr = (await isSimulated())
            ? simulated.screen
            : await commands.screenPermission().catch(() => true);
          if (acc) await initializeAfterAccessibility();
          setAccessibility(acc ? "granted" : "needed");
          setMicrophone(mic ? "granted" : "needed");
          setScreen(scr ? "granted" : "needed");
          setFirst({ mic, acc, sound: systemSoundAsked, screen: scr });
          if (acc && mic) await onAllGranted();
        } catch (error) {
          console.error("Failed to check macOS permissions:", error);
          notify({ title: t("onboarding.permissions.errors.checkFailed") });
          setAccessibility("needed");
          setMicrophone("needed");
          setScreen("needed");
          setFirst({ mic: false, acc: false, sound: systemSoundAsked });
        }
        return;
      }
      setAccessibility("granted");
      setScreen("granted");
      try {
        const mic = await hasWindowsMicrophoneAccess();
        setMicrophone(mic ? "granted" : "needed");
        setFirst({ mic, acc: true, sound: true });
        if (mic) await onAllGranted();
      } catch (error) {
        console.warn("Failed to check Windows microphone permissions:", error);
        setMicrophone("granted");
        setFirst({ mic: true, acc: true, sound: true });
        await onAllGranted();
      }
    };
    check();
    // The first check runs once.
  }, []);

  const startPolling = useCallback(() => {
    if (pollingRef.current) return;
    pollingRef.current = setInterval(async () => {
      try {
        if (isWindows) {
          if (await hasWindowsMicrophoneAccess()) {
            setMicrophone("granted");
            stopPolling();
            await onAllGranted();
          }
          errorCountRef.current = 0;
          return;
        }
        const [acc, mic] = await readMac();
        setAccessibility((prev) => {
          if (acc && prev !== "granted") initializeAfterAccessibility();
          return acc ? "granted" : prev;
        });
        setMicrophone((prev) => (mic ? "granted" : prev));
        const asked = askedRef.current;
        if ((!asked.acc || acc) && (!asked.mic || mic)) {
          stopPolling();
          await onAllGranted();
        }
        errorCountRef.current = 0;
      } catch (error) {
        console.error("Error checking permissions:", error);
        errorCountRef.current += 1;
        if (errorCountRef.current >= MAX_POLLING_ERRORS) {
          stopPolling();
          notify({ title: t("onboarding.permissions.errors.checkFailed") });
        }
      }
    }, 1000);
  }, [hasWindowsMicrophoneAccess, isWindows, onAllGranted, t]);

  useEffect(() => stopPolling, []);

  // A waiting row whose answer was no (or never came): ask again.
  const recheckWaiting = useCallback(async () => {
    try {
      if (isWindows) {
        const mic = await hasWindowsMicrophoneAccess();
        setMicrophone((prev) =>
          prev === "waiting" ? (mic ? "granted" : "needed") : prev,
        );
        return;
      }
      if (!isMacOS) return;
      const [acc, mic] = await readMac();
      setAccessibility((prev) => {
        if (prev !== "waiting") return prev;
        if (!acc) setAccessibilityRetry(true);
        return acc ? "granted" : "needed";
      });
      setMicrophone((prev) =>
        prev === "waiting" ? (mic ? "granted" : "needed") : prev,
      );
    } catch (error) {
      console.warn("Failed to recheck permissions:", error);
    }
  }, [hasWindowsMicrophoneAccess, isMacOS, isWindows]);

  const waiting = microphone === "waiting" || accessibility === "waiting";
  useEffect(() => {
    if (preview || !waiting) return;
    const unlisten = getCurrentWindow().onFocusChanged(({ payload }) => {
      if (payload) recheckWaiting();
    });
    // Only while Sokki is in front: away in Settings, the row keeps waiting.
    const timer = setTimeout(() => {
      if (document.hasFocus()) recheckWaiting();
    }, WAITING_TIMEOUT_MS);
    return () => {
      clearTimeout(timer);
      unlisten.then((off) => off());
    };
  }, [preview, waiting, recheckWaiting]);

  const requestAccessibility = async () => {
    if (preview) return;
    try {
      if (await isSimulated()) simulated.acc = true;
      else await requestAccessibilityPermission();
      askedRef.current.acc = true;
      setAccessibility("waiting");
      startPolling();
    } catch (error) {
      console.error("Failed to request accessibility permission:", error);
      notify({ title: t("onboarding.permissions.errors.requestFailed") });
    }
  };

  const requestMicrophone = async () => {
    if (preview) return;
    try {
      // macOS prompts once; after that, only System Settings can allow it.
      if (await isSimulated()) simulated.mic = true;
      else if (isWindows || microphoneAsked)
        await commands.openMicrophonePrivacySettings();
      else {
        await requestMicrophonePermission();
        // A prompt takes focus from Sokki; still in front a moment later
        // means there was none (denied before), so go back to asking.
        setTimeout(() => {
          if (document.hasFocus()) recheckWaiting();
        }, 1000);
      }
      setMicrophoneAsked(true);
      askedRef.current.mic = true;
      setMicrophone("waiting");
      startPolling();
    } catch (error) {
      console.error("Failed to request microphone permission:", error);
      notify({ title: t("onboarding.permissions.errors.requestFailed") });
    }
  };

  // Screen Recording: macOS's prompt the first time, System Settings after
  // that. The running Sokki may not see the grant until macOS reopens it,
  // so the row waits; after the reopen setup comes back here, allowed.
  const screenPoll = useRef<ReturnType<typeof setInterval> | null>(null);
  useEffect(
    () => () => {
      if (screenPoll.current) clearInterval(screenPoll.current);
    },
    [],
  );
  const requestScreen = async () => {
    if (preview) return;
    if (await isSimulated()) {
      simulated.screen = true;
      setScreen("granted");
      return;
    }
    const r = await commands.requestScreenPermission();
    if (r.status === "ok" && r.data) {
      setScreen("granted");
      return;
    }
    setScreen("waiting");
    if (screenPoll.current) return;
    screenPoll.current = setInterval(async () => {
      if (await commands.screenPermission().catch(() => false)) {
        setScreen("granted");
        if (screenPoll.current) clearInterval(screenPoll.current);
        screenPoll.current = null;
      }
    }, 1000);
  };

  const requestSystemSound = async () => {
    if (preview) return;
    if (await isSimulated()) {
      setOnboarding({ systemSoundAsked: true });
      return;
    }
    const r = await commands.requestSystemAudioPermission();
    if (r.status === "error") {
      console.error("Failed to ask for system sound:", r.error);
      notify({ title: t("onboarding.permissions.errors.requestFailed") });
      return;
    }
    setOnboarding({ systemSoundAsked: true });
  };

  return {
    platform: os,
    microphone,
    accessibility,
    systemSound,
    screen,
    checked:
      microphone !== "checking" &&
      accessibility !== "checking" &&
      first !== null,
    neededFor,
    allGrantedFor,
    microphoneAsked,
    accessibilityRetry,
    requestMicrophone,
    requestAccessibility,
    requestSystemSound,
    requestScreen,
  };
};
