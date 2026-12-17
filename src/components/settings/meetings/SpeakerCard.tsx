import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  ArrowLeftRight,
  Check,
  ChevronLeft,
  CircleAlert,
  ChevronRight,
  Pause,
  Pencil,
  Play,
  Plus,
  Search,
  VolumeX,
  X,
} from "lucide-react";
import {
  commands,
  type Invited,
  type MeetingRecord,
  type PersonTagInfo,
  type SpeakerNaming,
} from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { useHovered, useHoverTimer } from "@/lib/hoverTimer";
import { Kbd, useKeyNames } from "@/components/ui/Kbd";
import { notify } from "@/stores/noticeStore";
import { useSpeakerMark } from "@/stores/speakerMarkStore";
import { parseEmails, useVoiceClip } from "../speakers/voiceClip";
import { PersonTags } from "../speakers/PersonTags";
import {
  AllPeopleRow,
  CARD_W,
  CardShell,
  initials,
  useDismiss,
  type CardAt,
  type Person,
} from "./speakerParts";

const PLACEHOLDER = /^(Speaker|Sprecher|Sprecherin) \d+$/;

/** A name Sokki gave by itself to someone on none of the meeting's lists
 * (KNOWN_ISSUES P26). Someone on the invite or the call's list is no
 * guess: no dotted line, no "Stimmt" (Robin, 17 Dec 2026: "let's just use
 * it for speakers that were NOT on the invite list"). */
export const isGuess = (n?: SpeakerNaming | null) =>
  !n?.on_list &&
  (n?.named_by === "voice" ||
    n?.named_by === "call_app" ||
    n?.named_by === "guest_list");

/** "9 Sek.", "11 Min.": how long someone speaks. */
export function useSpeechTime() {
  const { t } = useTranslation();
  return (s: number | null | undefined) => {
    if (s == null) return "";
    return s < 60
      ? t("speakers.card.seconds", { count: Math.max(1, Math.round(s)) })
      : t("speakers.card.minutes", { count: Math.round(s / 60) });
  };
}

type View = "home" | "edit" | "other";

/**
 * The card of a named speaker (design B "Zwei Wege, je eine Ansicht",
 * Robin 16 Dec 2026: "B ist perfekt!"). It says who Sokki recognised here
 * and how (a guess in orange, with one click "Stimmt"), then two ways:
 * "Sprecher bearbeiten" changes the person everywhere, "Das war jemand
 * anderes" gives this speaker to someone else in this meeting only.
 */
export const SpeakerCard: React.FC<{
  record: MeetingRecord;
  meetingTitle: string;
  speaker: string;
  naming?: SpeakerNaming;
  /** How every speaker of the meeting got its name. */
  namings: Record<string, SpeakerNaming>;
  people: Person[];
  invited: Invited[];
  isMe: (name: string) => boolean;
  noMail: boolean;
  /** Answers the error, or null once saved; the card says it at the box. */
  onNoMailChange: (optOut: boolean) => Promise<string | null>;
  /** "Kein Sprecher"; missing for the user and a lone speaker. */
  onNoSpeaker?: () => void;
  onConfirm: () => void;
  /** "Sprecher bearbeiten" with another name: the person everywhere. */
  onRenamed: (to: string) => void;
  /** "Das war jemand anderes": someone else, this meeting only. */
  onReassign: (to: string, emails: string[]) => void;
  onDone: () => void;
  onClose: () => void;
  at: CardAt;
}> = (p) => {
  const { t } = useTranslation();
  const [view, setView] = useState<View>("home");
  const card = useRef<HTMLDivElement>(null);
  // The edit view keeps what's typed on close (Esc, a click outside).
  const commit = useRef<() => void>(() => {});
  const close = () => {
    commit.current();
    p.onClose();
  };
  useDismiss(card, close);
  const setMark = useSpeakerMark((s) => s.setMark);
  // "Das war jemand anderes" open: the speaker's lines are marked.
  useEffect(() => {
    if (view !== "other") return;
    setMark({ meetingId: p.record.id, speaker: p.speaker, mode: "preview" });
    return () => {
      const m = useSpeakerMark.getState().mark;
      if (m?.mode === "preview") setMark(null);
    };
  }, [view, p.record.id, p.speaker]);
  const label =
    view === "edit"
      ? t("speakers.card.edit")
      : view === "other"
        ? t("speakers.card.other")
        : p.speaker;
  return (
    <CardShell
      label={label}
      at={p.at}
      card={card}
      width={CARD_W}
      className="leading-[1.35]"
    >
      {view === "home" && <Home {...p} onView={setView} onLeave={close} />}
      {view === "edit" && (
        <Edit
          {...p}
          commitRef={commit}
          onBack={() => {
            commit.current();
            commit.current = () => {};
            setView("home");
          }}
          onLeave={close}
        />
      )}
      {view === "other" && <Other {...p} onBack={() => setView("home")} />}
    </CardShell>
  );
};

type Props = React.ComponentProps<typeof SpeakerCard>;

/** The how under "Hier erkannt": a guess in orange. */
const How: React.FC<{ naming?: SpeakerNaming; me: boolean }> = ({
  naming,
  me,
}) => {
  const { t } = useTranslation();
  const by = me ? "me" : naming?.named_by;
  const text =
    by === "voice"
      ? naming?.on_list === "invited"
        ? t("speakers.card.voiceInvited")
        : naming?.on_list === "in_call"
          ? t("speakers.card.voiceInCall")
          : naming?.invited === false
            ? `${t("speakers.card.byVoice")} · ${t("speakers.card.notInvited")}`
            : t("speakers.card.byVoice")
      : by === "guest_list"
        ? t("speakers.card.byGuestList")
        : by === "call_app"
          ? t("speakers.card.byCallApp")
          : by === "user"
            ? t("speakers.card.byUser")
            : by === "me"
              ? t("speakers.itsYou")
              : null;
  if (!text) return null;
  const guess = isGuess(naming) && !me;
  return (
    <span
      data-named-by={by}
      className={`inline-flex items-center gap-1.5 text-[11.5px] ${guess ? "text-warning" : "text-ink-3"}`}
    >
      {guess && (
        <span aria-hidden="true" className="size-1.5 rounded-full bg-current" />
      )}
      {text}
    </span>
  );
};

/** One of the two ways: an icon, a title, what it changes, a chevron. */
const PathRow: React.FC<{
  icon: React.ReactNode;
  title: string;
  sub: string;
  onClick: () => void;
}> = ({ icon, title, sub, onClick }) => (
  <button
    type="button"
    onClick={onClick}
    className="-mx-1 flex items-center gap-2.5 rounded-lg bg-wash px-2 py-2 text-start cursor-pointer hover:bg-[color-mix(in_srgb,var(--color-text)_10%,transparent)] focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
  >
    <span
      aria-hidden="true"
      className="grid size-[26px] shrink-0 place-items-center rounded-[7px] bg-logo-primary/15 text-accent-ink"
    >
      {icon}
    </span>
    <span className="flex min-w-0 flex-1 flex-col">
      <span className="text-[13px] font-medium text-text">{title}</span>
      <span className="truncate text-[11.5px] text-ink-3">{sub}</span>
    </span>
    <ChevronRight
      width={14}
      height={14}
      aria-hidden="true"
      className="text-ink-3"
    />
  </button>
);

/** "Alle Personen", at the foot of the first two views. "Kein Sprecher"
 * is one of the answers in "Das war jemand anderes" (Robin, 17 Dec 2026:
 * "Das war kein Sprecher should move into Das war jemand anderes"). */
const Foot: React.FC<Props & { onLeave: () => void }> = (p) => {
  const me = p.isMe(p.speaker);
  return (
    <AllPeopleRow
      person={me ? undefined : p.speaker}
      meeting={{ id: p.record.id, title: p.meetingTitle }}
      onLeave={p.onLeave}
    />
  );
};

/** B1: "Hier erkannt: Mara Lind", how, and the two ways. */
const Home: React.FC<
  Props & { onView: (v: View) => void; onLeave: () => void }
> = (p) => {
  const { t } = useTranslation();
  const clip = useVoiceClip();
  const me = p.isMe(p.speaker);
  const audio =
    !p.record.audio_deleted ||
    (!!p.record.samples_until &&
      Date.parse(p.record.samples_until) > Date.now());
  return (
    <>
      <div className="flex items-center gap-2.5">
        {audio && (
          <button
            type="button"
            aria-label={t("speakers.play")}
            title={t("speakers.play")}
            onClick={() => void clip.play("card", p.record.id, p.speaker, null)}
            className="grid size-7 shrink-0 cursor-pointer place-items-center rounded-full bg-background-ui text-white"
          >
            {clip.playing ? (
              <Pause width={12} height={12} />
            ) : (
              <Play width={12} height={12} className="ms-0.5" />
            )}
          </button>
        )}
        <span className="flex min-w-0 flex-1 flex-col gap-0.5">
          <span className="text-[12px] text-ink-3">
            {t("speakers.card.recognised")}
          </span>
          <span className="flex items-center gap-2">
            <span className="min-w-0 flex-1 truncate text-[14px] font-semibold text-text">
              {p.speaker}
            </span>
            {isGuess(p.naming) && !me && (
              <button
                type="button"
                title={t("speakers.card.confirmTitle")}
                onClick={p.onConfirm}
                className="h-6 shrink-0 cursor-pointer rounded-[7px] bg-wash px-2.5 text-[12px] font-medium text-text hover:bg-[color-mix(in_srgb,var(--color-text)_12%,transparent)] focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
              >
                {t("speakers.card.confirm")}
              </button>
            )}
          </span>
          <How naming={p.naming} me={me} />
        </span>
      </div>
      <PathRow
        icon={<Pencil width={14} height={14} />}
        title={t("speakers.card.edit")}
        sub={t("speakers.card.editSub")}
        onClick={() => p.onView("edit")}
      />
      <PathRow
        icon={<ArrowLeftRight width={14} height={14} />}
        title={t("speakers.card.other")}
        sub={
          p.onNoSpeaker
            ? t("speakers.card.otherSubOrNone")
            : t("speakers.card.otherSub")
        }
        onClick={() => p.onView("other")}
      />
      <Foot {...p} />
      {clip.error && (
        <p className="text-[12px] text-error select-text">{clip.error}</p>
      )}
    </>
  );
};

/** A view's head: back, a title, what it changes. */
const Back: React.FC<{ title: string; sub: string; onBack: () => void }> = ({
  title,
  sub,
  onBack,
}) => {
  const { t } = useTranslation();
  return (
    <div className="-mx-3 -mt-0.5 flex items-center gap-2 border-b border-line px-3 pb-2.5">
      <button
        type="button"
        aria-label={t("speakers.card.back")}
        title={t("speakers.card.back")}
        onClick={onBack}
        className="grid size-6 shrink-0 cursor-pointer place-items-center rounded-md bg-wash text-ink-2 hover:text-text focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
      >
        <ChevronLeft width={14} height={14} />
      </button>
      <span className="flex min-w-0 flex-col">
        <span className="text-[13.5px] font-semibold text-text">{title}</span>
        <span className="truncate text-[11.5px] text-ink-3">{sub}</span>
      </span>
    </div>
  );
};

/** What became of a change in the edit view: kept (the mark fades), or
 * not, with a retry. `seq` starts the mark again for the next save. */
type Saved =
  | { ok: true; seq: number }
  | { ok: false; seq: number; retry: () => void };

/** "Gespeichert ✓" at the field that changed, once Sokki kept it; it fades
 * after 2 s and stands still under the mouse (docs/design/disappearing.md).
 * "Nicht gespeichert · Nochmal" stays until the retry works. Design A,
 * Robin 17 Dec 2026: "A, top!". */
export const SAVED_MS = 2000;
const SaveMark: React.FC<{ state?: Saved; field: string }> = ({
  state,
  field,
}) => {
  const { t } = useTranslation();
  const [hovered, hover] = useHovered();
  const [fading, setFading] = useState<number | null>(null);
  const [gone, setGone] = useState<number | null>(null);
  useHoverTimer(state?.ok ? state.seq : null, SAVED_MS, hovered, () =>
    setFading(state?.seq ?? null),
  );
  if (!state || gone === state.seq) return null;
  if (state.ok)
    return (
      <span
        {...hover}
        role="status"
        data-saved={field}
        onTransitionEnd={() => setGone(state.seq)}
        className={`inline-flex shrink-0 items-center gap-1 text-[11px] font-medium text-moss transition-opacity duration-300 ${fading === state.seq ? "opacity-0" : "opacity-100"}`}
      >
        <Check width={11} height={11} strokeWidth={2.6} aria-hidden="true" />
        {t("speakers.card.saved")}
      </span>
    );
  return (
    <span
      role="alert"
      data-not-saved={field}
      className="inline-flex shrink-0 items-center gap-1.5 text-[11px] font-medium text-error"
    >
      <CircleAlert width={11} height={11} aria-hidden="true" />
      {t("speakers.card.notSaved")} ·
      <button
        type="button"
        onClick={state.retry}
        className="cursor-pointer text-text underline underline-offset-2 hover:no-underline"
      >
        {t("speakers.card.retry")}
      </button>
    </span>
  );
};

/** A box with a line under it, as the settings draw one; what became of
 * the last change on the right. */
const Tick: React.FC<{
  label: string;
  sub?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
  saved?: Saved;
  field: string;
}> = ({ label, sub, checked, disabled, onChange, saved, field }) => (
  <div className="flex flex-col gap-0.5">
    <div className="flex items-start justify-between gap-2">
      <label
        className={`flex items-start gap-2 text-[12.5px] leading-4 ${disabled ? "cursor-default text-ink-3" : "cursor-pointer text-text"}`}
      >
        <input
          type="checkbox"
          checked={checked}
          disabled={disabled}
          onChange={(e) => onChange(e.target.checked)}
          className="mt-px"
        />
        <span className="flex flex-col">
          {label}
          {sub && <span className="text-[11px] text-ink-3">{sub}</span>}
        </span>
      </label>
      {saved?.ok && <SaveMark state={saved} field={field} />}
    </div>
    {/* "Nicht gespeichert · Nochmal" is longer: under the line. */}
    {saved && !saved.ok && (
      <span className="ps-[21px]">
        <SaveMark state={saved} field={field} />
      </span>
    )}
  </div>
);

/** B2: the person, everywhere: name, addresses, voice, mail, tags. Kept on
 * Enter, back, Esc or a click outside, as the name card does. */
const Edit: React.FC<
  Props & {
    commitRef: React.MutableRefObject<() => void>;
    onBack: () => void;
    onLeave: () => void;
  }
> = (p) => {
  const { t } = useTranslation();
  const me = p.isMe(p.speaker);
  const onlyMyVoice = useSettings().settings?.meetings?.only_my_voice ?? false;
  const [name, setName] = useState(p.speaker);
  const [mails, setMails] = useState<string[]>([]);
  const [focusLast, setFocusLast] = useState(false);
  const saved = useRef<string[]>([]);
  const [remembered, setRemembered] = useState(!!p.naming?.remembered);
  const [tags, setTags] = useState<PersonTagInfo[] | null>(null);
  useEffect(() => {
    let live = true;
    void commands
      .personEmails(p.speaker)
      .then((list) => {
        if (!live || !Array.isArray(list)) return;
        saved.current = list;
        // Rows added or typed before the list came stay, after it.
        setMails((cur) => [
          ...list,
          ...cur.filter((m) => !list.includes(m.trim())),
        ]);
      })
      .catch(() => {});
    if (!me)
      void commands
        .personTags(p.speaker)
        .then((list) => {
          if (live && Array.isArray(list)) setTags(list);
        })
        .catch(() => {});
    return () => {
      live = false;
    };
  }, [p.speaker, me]);
  // Follows Sokki when its answer changes, not on every reload: a reload
  // from before the switch was saved doesn't flip it back. A switch Sokki
  // couldn't keep goes back in `remember`.
  useEffect(() => {
    setRemembered(!!p.naming?.remembered);
  }, [p.naming?.remembered]);

  const latest = useRef({ name, mails });
  latest.current = { name, mails };
  const done = useRef(false);
  const fail = (error: string) =>
    notify({ title: t("speakers.saveFailed"), detail: error, level: "error" });
  // While the view shows, a save's outcome goes at its field; once it's
  // gone (back, Esc, a click outside), a failure is a notice.
  const shown = useRef(true);
  useEffect(() => {
    shown.current = true;
    return () => {
      shown.current = false;
    };
  }, []);
  const [marks, setMarks] = useState<Record<string, Saved>>({});
  const seq = useRef(0);
  /** Says what became of a save at its field, after Sokki answered. */
  const mark = (field: string, error: string | null, retry: () => void) => {
    if (!shown.current) {
      if (error !== null) fail(error);
      return;
    }
    const n = ++seq.current;
    setMarks((m) => ({
      ...m,
      [field]:
        error === null ? { ok: true, seq: n } : { ok: false, seq: n, retry },
    }));
  };
  /** The addresses' save in flight: a new name waits for it. */
  const pending = useRef<Promise<unknown> | null>(null);
  /** Keeps the addresses when they changed: on leaving them, on ×, and on
   * leaving the view. `then` hears whether they were kept; without it a
   * kept list reloads the meeting. Answers whether a call went out. */
  const saveEmails = (
    raw: string[] = latest.current.mails,
    then?: (ok: boolean) => void,
  ): boolean => {
    const list = parseEmails(raw.join(","));
    const same =
      list.length === saved.current.length &&
      list.every((m) => saved.current.includes(m));
    if (same) return false;
    const prev = saved.current;
    saved.current = list;
    const call = commands
      .setPersonEmails(p.speaker, list)
      .then((r) => (r.status === "ok" ? null : r.error))
      .catch((e: unknown) => String(e))
      .then((error) => {
        // Not kept: said, and saved again on the next try.
        if (error !== null && saved.current === list) saved.current = prev;
        mark("emails", error, () => void saveEmails());
        if (then) then(error === null);
        else if (error === null) p.onDone();
      });
    pending.current = call;
    return true;
  };
  /** On Enter, back, Esc or a click outside: the addresses if they changed,
   * then a new name everywhere. */
  const save = () => {
    if (done.current) return;
    done.current = true;
    const n = latest.current.name.trim();
    // "Speaker 2" is no person's name: Sokki keeps the old one.
    const renamed = !!n && n !== p.speaker && !PLACEHOLDER.test(n);
    // The new name after the addresses: one result. It goes also when they
    // failed, as it was typed (second review, 16 Dec 2026).
    const sent = saveEmails(latest.current.mails, (ok) => {
      if (!ok) done.current = false;
      if (renamed) p.onRenamed(n);
      else if (ok) p.onDone();
    });
    if (!sent && renamed) {
      const wait = pending.current;
      if (wait) void wait.then(() => p.onRenamed(n));
      else p.onRenamed(n);
    }
  };
  p.commitRef.current = save;
  useEffect(() => {
    done.current = false;
    return () => {
      // Another chip or the meeting closes the card: keep what's typed.
      save();
    };
  }, []);

  const remember = (on: boolean) => {
    setRemembered(on);
    const r = on
      ? commands.nameVoice(
          [{ meeting_id: p.record.id, speaker: p.speaker }],
          p.speaker,
          [],
          true,
        )
      : commands.forgetPersonVoice(p.speaker);
    void r
      .then((x) => (x.status === "ok" ? null : x.error))
      .catch((e: unknown) => String(e))
      .then((error) => {
        if (error !== null) setRemembered(!on);
        else p.onDone();
        mark("remember", error, () => remember(on));
      });
  };
  const mail = (on: boolean) => {
    void p
      .onNoMailChange(!on)
      .then((error) => mark("mail", error, () => mail(on)));
  };
  const first = p.speaker.split(" ")[0] ?? p.speaker;
  const guess = isGuess(p.naming) && !me;
  const count = parseEmails(mails.join(",")).length;
  const enter = (e: React.KeyboardEvent) => {
    if (e.key === "Enter") p.onLeave();
  };
  return (
    <>
      <Back
        title={t("speakers.card.edit")}
        sub={t("speakers.card.editHead", {
          name: p.speaker,
          count: Math.max(1, p.naming?.meetings ?? 1),
        })}
        onBack={p.onBack}
      />
      <label className="flex flex-col gap-1 text-[11.5px] text-ink-2">
        {t("speakers.name")}
        <input
          value={name}
          aria-label={t("speakers.name")}
          onChange={(e) => setName(e.target.value)}
          onKeyDown={enter}
          className="h-8 w-full rounded-md border border-line bg-wash px-2.5 text-[13px] text-text focus:border-logo-primary focus:outline-none"
        />
      </label>
      <div
        className="flex flex-col gap-1"
        // Leaving the addresses keeps them (a move between them doesn't).
        onBlur={(e) => {
          if (!e.currentTarget.contains(e.relatedTarget as Node | null))
            saveEmails();
        }}
      >
        <span className="flex items-center justify-between gap-2 text-[11.5px] text-ink-2">
          {t("speakers.emails")}
          <SaveMark state={marks.emails} field="emails" />
        </span>
        {mails.map((m, i) => (
          <div key={i} className="relative flex items-center">
            <input
              value={m}
              autoFocus={focusLast && i === mails.length - 1}
              aria-label={t("speakers.card.email", { n: i + 1 })}
              placeholder={t("speakers.card.emailPlaceholder")}
              onChange={(e) =>
                setMails((list) =>
                  list.map((x, j) => (j === i ? e.target.value : x)),
                )
              }
              onKeyDown={enter}
              className="h-[30px] min-w-0 flex-1 rounded-[7px] border border-transparent bg-wash ps-2.5 pe-8 text-[12.5px] text-text placeholder:text-ink-3 focus:border-logo-primary focus:outline-none"
            />
            <button
              type="button"
              aria-label={t("speakers.card.removeEmail", { email: m })}
              title={t("speakers.card.removeEmail", { email: m })}
              onClick={() => {
                const next = mails.filter((_, j) => j !== i);
                setMails(next);
                saveEmails(next);
              }}
              className="absolute end-1 grid size-6 cursor-pointer place-items-center rounded-md text-ink-3 hover:text-text"
            >
              <X width={12} height={12} />
            </button>
          </div>
        ))}
        <button
          type="button"
          onClick={() => {
            setFocusLast(true);
            setMails((list) => [...list, ""]);
          }}
          className="inline-flex h-6 cursor-pointer items-center gap-1.5 self-start text-[12.5px] font-medium text-accent-ink hover:underline"
        >
          <Plus width={12} height={12} aria-hidden="true" />
          {t("speakers.card.addEmail")}
        </button>
      </div>
      {(me || !onlyMyVoice) && (
        <Tick
          label={t("speakers.card.remember")}
          sub={
            remembered
              ? t("speakers.card.rememberOn", { name: first })
              : guess
                ? t("speakers.card.rememberGuess")
                : t("speakers.card.rememberOff", { name: first })
          }
          checked={remembered}
          // A guessed voice is learned only after "Stimmt": it may be
          // someone else's (second review, 16 Dec 2026).
          disabled={guess && !remembered}
          onChange={remember}
          saved={marks.remember}
          field="remember"
        />
      )}
      {!me && (
        <Tick
          label={t("speakers.card.mail")}
          sub={
            count === 0
              ? t("speakers.card.mailNoAddress")
              : t("speakers.card.mailTo", { count })
          }
          checked={!p.noMail}
          onChange={mail}
          saved={marks.mail}
          field="mail"
        />
      )}
      {!me && tags && (
        // The mark under the tags: beside them it would narrow the
        // domain question.
        <div className="flex flex-col gap-1">
          <PersonTags
            name={p.speaker}
            tags={tags}
            compact
            onChange={setTags}
            onSaved={(error, retry) => mark("tags", error, retry)}
          />
          <span className="self-end">
            <SaveMark state={marks.tags} field="tags" />
          </span>
        </div>
      )}
      <Foot {...p} onLeave={p.onLeave} />
    </>
  );
};

/** One person to pick in "Das war jemand anderes". */
type Pick = { name: string; sub: string; emails: string[] };

/** B3: someone else, this meeting only. Who speaks here too first (the
 * guest still missing among them), then the invited, everyone Sokki
 * knows, someone new, and last nobody: "Kein Sprecher" (echo or noise).
 * A click or ↩ picks; the lines are marked. */
const Other: React.FC<Props & { onBack: () => void }> = (p) => {
  const { t } = useTranslation();
  const keys = useKeyNames();
  const time = useSpeechTime();
  const [typed, setTyped] = useState("");
  const [sel, setSel] = useState(0);
  const q = typed.trim().toLowerCase();
  const starts = (n: string) =>
    !q ||
    n.toLowerCase().startsWith(q) ||
    n
      .toLowerCase()
      .split(/\s+/)
      .some((w) => w.startsWith(q));
  const taken = new Set<string>([p.speaker]);
  const here: Pick[] = [];
  for (const s of [...new Set(p.record.speakers)]) {
    if (taken.has(s) || PLACEHOLDER.test(s) || !starts(s)) continue;
    taken.add(s);
    const n = p.namings[s];
    const person = p.people.find((x) => x.name === s);
    here.push({
      name: s,
      sub: p.isMe(s)
        ? t("speakers.itsYou")
        : [time(n?.speech_s), n?.invited ? t("speakers.invited") : ""]
            .filter(Boolean)
            .join(" · "),
      emails: person?.emails ?? [],
    });
  }
  // The guest still missing first (Sokki's proposal): invited, speaks here.
  here.sort(
    (a, b) =>
      Number(!!p.namings[b.name]?.invited && !p.isMe(b.name)) -
      Number(!!p.namings[a.name]?.invited && !p.isMe(a.name)),
  );
  const invited: Pick[] = [];
  for (const i of p.invited) {
    if (taken.has(i.name) || p.isMe(i.name) || !starts(i.name)) continue;
    taken.add(i.name);
    invited.push({
      name: i.name,
      sub: i.email ?? "",
      emails: i.email ? [i.email] : [],
    });
  }
  const everyone: Pick[] = [];
  for (const x of p.people) {
    if (taken.has(x.name) || x.me || !starts(x.name)) continue;
    if (everyone.length >= (q ? 5 : 3)) break;
    taken.add(x.name);
    everyone.push({ name: x.name, sub: x.emails[0] ?? "", emails: x.emails });
  }
  const exact = [...taken].some((n) => n.toLowerCase() === q);
  const fresh: Pick | null =
    q && !exact && !PLACEHOLDER.test(typed.trim())
      ? { name: typed.trim(), sub: "", emails: [] }
      : null;
  // Nobody: the lines were echo or noise. Not while a name is typed.
  const none: Pick | null =
    !q && p.onNoSpeaker
      ? { name: t("speakers.noSpeaker"), sub: "", emails: [] }
      : null;
  const all = [
    ...here,
    ...invited,
    ...everyone,
    ...(fresh ? [fresh] : []),
    ...(none ? [none] : []),
  ];
  const active = all[Math.min(sel, all.length - 1)];
  useEffect(() => setSel(0), [q]);
  const pick = (x: Pick) =>
    x === none ? p.onNoSpeaker?.() : p.onReassign(x.name, x.emails);
  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setSel((s) => Math.max(0, Math.min(s + 1, all.length - 1)));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setSel((s) => Math.max(s - 1, 0));
    } else if (e.key === "Enter" && active && !e.nativeEvent.isComposing) {
      e.preventDefault();
      pick(active);
    }
  };
  const row = (x: Pick, isNew = false) => {
    const on = x === active;
    return (
      <button
        key={`${isNew ? "new" : "p"}-${x.name}`}
        type="button"
        data-pick={x.name}
        // ↓ past the list's edge: the picked row scrolls into view.
        ref={on ? (el) => el?.scrollIntoView({ block: "nearest" }) : undefined}
        onMouseEnter={() => setSel(all.indexOf(x))}
        onClick={() => pick(x)}
        className={`-mx-1 flex items-center gap-2 rounded-md px-1 py-1 text-start cursor-pointer ${on ? "bg-wash" : ""}`}
      >
        <span
          aria-hidden="true"
          className="grid size-6 shrink-0 place-items-center rounded-full bg-wash text-[10px] font-semibold text-ink-2"
        >
          {isNew ? <Plus width={12} height={12} /> : initials(x.name)}
        </span>
        <span className="flex min-w-0 flex-1 flex-col">
          <span
            className={`truncate text-[13px] ${isNew ? "text-ink-2" : "font-medium"}`}
          >
            {isNew
              ? t("speakers.card.newPersonNamed", { name: x.name })
              : x.name}
          </span>
          {x.sub && (
            <span className="truncate text-[11px] text-ink-3">{x.sub}</span>
          )}
        </span>
        {on && <Kbd>{keys.enter}</Kbd>}
      </button>
    );
  };
  const group = (title: string, list: Pick[]) =>
    list.length > 0 && (
      <div className="flex flex-col gap-0.5">
        <span className="pt-1 text-[10.5px] font-semibold tracking-[0.06em] text-ink-3 uppercase">
          {title}
        </span>
        {list.map((x) => row(x))}
      </div>
    );
  return (
    <>
      <Back
        title={t("speakers.card.other")}
        sub={t("speakers.card.otherHead", { name: p.speaker })}
        onBack={p.onBack}
      />
      <div className="relative">
        <Search
          width={13}
          height={13}
          aria-hidden="true"
          className="absolute start-2.5 top-1/2 -translate-y-1/2 text-ink-3"
        />
        <input
          autoFocus
          value={typed}
          placeholder={t("speakers.card.search")}
          aria-label={t("speakers.card.search")}
          onChange={(e) => setTyped(e.target.value)}
          onKeyDown={onKey}
          className="h-8 w-full rounded-md border border-line bg-wash ps-7 pe-2.5 text-[13px] text-text placeholder:text-ink-3 focus:border-logo-primary focus:outline-none"
        />
      </div>
      <div className="flex max-h-[300px] flex-col gap-1 overflow-y-auto">
        {group(t("speakers.card.speaksHere"), here)}
        {group(t("speakers.card.invited"), invited)}
        {group(t("speakers.allPeople"), everyone)}
        {fresh ? (
          row(fresh, true)
        ) : (
          <span className="-mx-1 flex items-center gap-2 px-1 py-1 text-[13px] text-ink-2">
            <span
              aria-hidden="true"
              className="grid size-6 shrink-0 place-items-center rounded-full bg-wash text-ink-2"
            >
              <Plus width={12} height={12} />
            </span>
            {t("speakers.card.newPerson")}
          </span>
        )}
      </div>
      {none && (
        <div className="-mx-1 flex flex-col border-t border-line px-1 pt-1.5">
          <button
            type="button"
            data-pick="none"
            onMouseEnter={() => setSel(all.indexOf(none))}
            onClick={() => pick(none)}
            className={`-mx-1 flex items-center gap-2 rounded-md px-1 py-1 text-start cursor-pointer ${none === active ? "bg-wash" : ""}`}
          >
            <span
              aria-hidden="true"
              className="grid size-6 shrink-0 place-items-center rounded-full bg-wash text-ink-2"
            >
              <VolumeX width={13} height={13} />
            </span>
            <span className="flex min-w-0 flex-1 flex-col">
              <span className="text-[13px] font-medium">{none.name}</span>
              <span className="text-[11px] text-ink-3">
                {t("speakers.noSpeakerHint")}
              </span>
            </span>
            {none === active && <Kbd>{keys.enter}</Kbd>}
          </button>
        </div>
      )}
      <p className="text-[11.5px] leading-4 text-ink-3">
        {t("speakers.card.onlyHere", { name: p.speaker })}
      </p>
    </>
  );
};
