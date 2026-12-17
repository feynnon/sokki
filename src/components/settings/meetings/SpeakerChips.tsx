import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { MicOff, Pause, Play, Plus, UserMinus, VolumeX } from "lucide-react";
import {
  commands,
  events,
  type Invited,
  type MeetingRecord,
  type NameCandidate,
  type PersonTagInfo,
  type SameGuess,
  type SpeakerNaming,
  type SpeakerProposal,
  type VoiceSampleCheck,
} from "@/bindings";
import { Button } from "@/components/ui/Button";
import { useSettings } from "@/hooks/useSettings";
import { Kbd, useKeyNames } from "@/components/ui/Kbd";
import { parseEmails, useVoiceClip } from "../speakers/voiceClip";
import { PersonTags } from "../speakers/PersonTags";
import { notify } from "@/stores/noticeStore";
import { useSpeakerMark } from "@/stores/speakerMarkStore";
import {
  AllPeopleRow,
  CardShell,
  FIELD,
  CARD_W,
  PANEL_W,
  initials,
  useDismiss,
  type Person,
} from "./speakerParts";
import { SpeakerCard, isGuess } from "./SpeakerCard";
import { FixBar, SameGuessOffer, type Fix } from "./SpeakerFix";

const PLACEHOLDER = /^(Speaker|Sprecher|Sprecherin) \d+$/;

/** "Lena?", "Lena oder Jonas?", "Lena, Jonas +1?" */
function guess(c: NameCandidate[], or: string): string {
  const first = c.map((x) => x.name.split(" ")[0]);
  if (first.length === 1) return `${first[0]}?`;
  if (first.length === 2) return `${first[0]} ${or} ${first[1]}?`;
  return `${first[0]}, ${first[1]} +${first.length - 2}?`;
}

/** What happened to the voice sample when a speaker was given to someone
 * Sokki knows (shown under the chips, with "Rückgängig"). */
type Given = { from: string; to: string; check: VoiceSampleCheck | null };

/** The speakers of a meeting as chips. A click opens the person card: the
 * name (always editable), known people as you type, the addresses. A dot
 * says who gets the notes: green with an address, grey without (Ablauf 3,
 * Robin 29 Nov 2026). Giving a speaker to someone who already spoke merges
 * the two: the case that happens most (one person split in two or three). */
export const SpeakerChips: React.FC<{
  record: MeetingRecord;
  /** The meeting's title as shown, for the breadcrumbs of "Alle Personen". */
  title: string;
  onDone: () => void;
}> = ({ record, title: meetingTitle, onDone }) => {
  const { t } = useTranslation();
  const { settings } = useSettings();
  const user = settings?.meetings?.user_name ?? "";
  const [proposals, setProposals] = useState<SpeakerProposal[]>([]);
  const [people, setPeople] = useState<Person[]>([]);
  const [editing, setEditing] = useState<string | null>(null);
  const [last, setLast] = useState<Given | null>(null);
  // "Kein Sprecher": the chip goes at once, the lines in the background.
  const [gone, setGone] = useState<Record<string, true>>({});
  const [removed, setRemoved] = useState<{
    speaker: string;
    count: number;
  } | null>(null);
  // Where the card hangs: under the clicked chip (also when the chips wrap
  // to a second row), kept inside the column.
  const [at, setAt] = useState({ top: 30, left: 0, arrow: 16 });
  const box = useRef<HTMLDivElement>(null);
  // Names shown at once, before the note catches up.
  const [given, setGiven] = useState<Record<string, string>>({});
  // Each named speaker's first address: a dot and a tooltip on the chip
  // show who gets the notes and where (Robin, 27 Nov: "I see no email").
  const [mail, setMail] = useState<Record<string, string>>({});
  const [noMail, setNoMail] = useState<Record<string, boolean>>({});
  const present = record.present ?? [];
  // Someone added by hand who was there but said nothing (Robin, 4 Dec
  // 2026): "+ Person" at the end of the chips, design A.
  const [adding, setAdding] = useState(false);
  const [presentCard, setPresentCard] = useState<string | null>(null);
  const [added, setAdded] = useState<{ name: string; mail: boolean } | null>(
    null,
  );
  const [invited, setInvited] = useState<Invited[]>([]);
  // How each speaker got its name: a guess has a dotted line (design B,
  // Robin 16 Dec 2026; KNOWN_ISSUES P26).
  const [naming, setNaming] = useState<Record<string, SpeakerNaming>>({});
  // "Das war jemand anderes": what the bar under the chips shows.
  const [fix, setFix] = useState<Fix | null>(null);
  // The meetings the correction changed so far, for "Rückgängig (alle)";
  // a promise, so an undo clicked at once waits for Sokki's answer.
  const fixed = useRef<Promise<string[]>>(Promise.resolve([]));
  // Chips a correction moved, shown at once: the new name, or none when
  // that person spoke here too.
  const [moved, setMoved] = useState<Record<string, string>>({});
  const setMark = useSpeakerMark((s) => s.setMark);
  const key = `${record.id}|${record.speakers.join(",")}|${present.join(",")}|${record.status.kind}`;
  useEffect(() => {
    setFix(null);
  }, [record.id]);
  // The transcript dots the same guessed names as the chips.
  const setGuessed = useSpeakerMark((s) => s.setGuessed);
  const guessedNames = Object.values(naming)
    .filter(
      (n) =>
        isGuess(n) &&
        n.speaker !== user &&
        !moved[n.speaker] &&
        !given[n.speaker],
    )
    .map((n) => n.speaker)
    .sort()
    .join("\n");
  useEffect(() => {
    setGuessed(record.id, guessedNames ? guessedNames.split("\n") : []);
  }, [record.id, guessedNames]);
  useEffect(() => {
    if (record.status.kind !== "done") return;
    let live = true;
    const load = () =>
      void commands
        .meetingSpeakerNaming(record.id)
        .then((r) => {
          if (!live || r?.status !== "ok" || !Array.isArray(r.data)) return;
          setNaming(Object.fromEntries(r.data.map((n) => [n.speaker, n])));
        })
        .catch(() => {});
    load();
    const unlisten = events.meetingChanged.listen((e) => {
      if (e.payload.id === record.id || e.payload.id === "") load();
    });
    return () => {
      live = false;
      void unlisten.then((fn) => fn());
    };
  }, [key]);
  useEffect(() => {
    if (record.status.kind !== "done" || editing) return;
    let live = true;
    const named = [
      ...record.speakers.filter((s) => !PLACEHOLDER.test(s)),
      ...present,
    ];
    const load = () => {
      void Promise.all(
        named.map((s) =>
          commands
            .personEmails(s)
            .then((list) => [s, Array.isArray(list) ? (list[0] ?? "") : ""])
            .catch(() => [s, ""]),
        ),
      ).then((pairs) => {
        if (live) setMail(Object.fromEntries(pairs));
      });
      void Promise.all(
        named.map((s) =>
          commands
            .personMailOptOut(s)
            .then((optOut) => [s, !!optOut] as const)
            .catch(() => [s, false] as const),
        ),
      ).then((pairs) => {
        if (live) setNoMail(Object.fromEntries(pairs));
      });
    };
    load();
    const unlisten = events.meetingChanged.listen(load);
    return () => {
      live = false;
      void unlisten.then((fn) => fn());
    };
  }, [key, editing]);

  useEffect(() => {
    setGiven({});
    setMoved({});
    if (record.status.kind !== "done") return;
    let live = true;
    // A list that can't be read is no proposals: the chips still show.
    void commands
      .meetingSpeakerProposals(record.id)
      .then((r) => {
        if (live && r?.status === "ok")
          setProposals(Array.isArray(r.data) ? r.data : []);
      })
      .catch(() => {
        if (live) setProposals([]);
      });
    // Everyone with a name, once per person, the user first.
    void commands
      .listVoices()
      .then((r) => {
        if (!live || r?.status !== "ok") return;
        const seen = new Set<string>();
        const list: Person[] = [];
        for (const v of r.data?.voices ?? []) {
          if (!v.name || seen.has(v.name)) continue;
          seen.add(v.name);
          list.push({ name: v.name, emails: v.emails ?? [], me: v.is_user });
        }
        list.sort((a, b) => Number(b.me) - Number(a.me));
        setPeople(list);
      })
      .catch(() => {});
    void commands
      .meetingInvited(record.id)
      .then((list) => {
        if (live && Array.isArray(list)) setInvited(list);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [key]);

  if (record.speakers.length === 0 || record.status.kind !== "done")
    return null;
  const or = t("speakers.or");
  const unnamed = record.speakers.some((s) => PLACEHOLDER.test(s));
  const isMe = (s: string) => s === user;

  // The card hangs under the clicked chip (also when the chips wrap to a
  // second row), kept inside the column.
  const place = (chip: HTMLElement, width = PANEL_W) => {
    const room = (box.current?.clientWidth ?? width) - width;
    const left = Math.max(0, Math.min(chip.offsetLeft, room));
    const middle = chip.offsetLeft + chip.offsetWidth / 2 - left;
    setAt({
      top: chip.offsetTop + chip.offsetHeight + 8,
      left,
      arrow: Math.max(12, middle - 5),
    });
    setLast(null);
    setRemoved(null);
    setAdded(null);
  };

  const addPerson = async (name: string, emails: string[]) => {
    setAdding(false);
    const n = name.trim();
    if (!n) return;
    const known = emails.length > 0 || !!mail[n];
    const r = await commands.addMeetingPerson(record.id, n, emails);
    if (r.status === "ok") {
      setAdded({
        name: n,
        mail: known || !!people.find((p) => p.name === n)?.emails.length,
      });
      onDone();
    } else
      notify({
        title: t("speakers.saveFailed"),
        detail: r.error,
        level: "error",
      });
  };
  const removePerson = async (name: string) => {
    setPresentCard(null);
    setAdded(null);
    const r = await commands.removeMeetingPerson(record.id, name);
    if (r.status === "ok") onDone();
    else
      notify({
        title: t("speakers.saveFailed"),
        detail: r.error,
        level: "error",
      });
  };
  const chipBase =
    "h-[22px] px-2 inline-flex items-center rounded-md text-[11px] font-medium cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary";
  const failed = (error: string) =>
    notify({ title: t("speakers.saveFailed"), detail: error, level: "error" });

  // "Bekommt die Zusammenfassung per Mail": the box at once, saved after.
  // Answers the error, or null once saved; `quiet` leaves saying it to the
  // caller (the speaker card says it at the box).
  const setOptOut = (target: string, optOut: boolean, quiet = false) => {
    setNoMail((prev) => ({ ...prev, [target]: optOut }));
    return commands
      .setPersonMailOptOut(target, optOut)
      .then((r) => (r.status === "ok" ? null : r.error))
      .catch((e: unknown) => String(e))
      .then((error) => {
        if (error === null) {
          onDone();
          return null;
        }
        setNoMail((prev) => ({ ...prev, [target]: !optOut }));
        if (!quiet) failed(error);
        return error;
      });
  };

  // "Stimmt": the guess is the user's name now; the dotted line goes at once.
  const confirm = (sp: string) => {
    setEditing(null);
    setFix(null);
    const before = naming[sp];
    if (before)
      setNaming((n) => ({ ...n, [sp]: { ...before, named_by: "user" } }));
    void commands.confirmMeetingSpeaker(record.id, sp).then((r) => {
      if (r.status === "ok") return onDone();
      if (before) setNaming((n) => ({ ...n, [sp]: before }));
      failed(r.error);
    });
  };

  // "Sprecher bearbeiten" with another name: the person, everywhere.
  const renamePerson = (from: string, to: string) => {
    setFix(null);
    // The card was the old name's: it closes with the new name on the chip.
    // A click on another chip saved it on the way: that chip's card stays.
    setEditing((e) => (e === from ? null : e));
    setGiven((g) => ({ ...g, [from]: to }));
    void commands.renamePerson(from, to).then((r) => {
      if (r.status === "ok") return onDone();
      setGiven((g) => {
        const { [from]: _, ...rest } = g;
        return rest;
      });
      failed(r.error);
    });
  };

  // "Das war jemand anderes": the chip, the lines and the bar change at
  // once; Sokki renames in the background and answers with the other
  // meetings where it made the same guess (B4).
  const reassign = (from: string, to: string, emails: string[]) => {
    const n = to.trim();
    if (!n || n === from) return;
    setEditing(null);
    setLast(null);
    setRemoved(null);
    setMoved((m) => ({ ...m, [from]: n }));
    setFix({
      from,
      to: n,
      lines: null,
      check: null,
      elsewhere: [],
      more: 0,
      answered: false,
    });
    setMark({ meetingId: record.id, speaker: from, to: n, mode: "moved" });
    window.setTimeout(() => {
      const m = useSpeakerMark.getState().mark;
      if (m?.mode === "moved" && m.speaker === from) setMark(null);
    }, 3000);
    // A refusal or a broken call: the chip and the bar go back.
    const undone = (error: string) => {
      setMoved((m) => {
        const { [from]: _, ...rest } = m;
        return rest;
      });
      setFix(null);
      setMark(null);
      failed(error);
      return [] as string[];
    };
    fixed.current = commands
      .reassignSpeaker(record.id, from, n, emails)
      .then((r) => {
        if (r.status === "ok") {
          setFix((f) =>
            f && f.from === from
              ? {
                  ...f,
                  lines: r.data.lines,
                  check: r.data.check,
                  elsewhere: r.data.elsewhere ?? [],
                }
              : f,
          );
          onDone();
          return [record.id];
        }
        return undone(r.error);
      })
      .catch((e: unknown) => undone(String(e)));
  };

  // "In N Meetings korrigieren" (B5): the same correction there.
  const correctElsewhere = (f: Fix, picked: SameGuess[]) => {
    setFix((x) => x && { ...x, more: picked.length, answered: true });
    const before = fixed.current;
    fixed.current = before.then(async (ids) => {
      const r = await commands
        .reassignSpeakerElsewhere(
          picked.map((g) => ({
            meeting_id: g.meeting_id,
            speaker: g.speaker,
          })),
          f.to,
        )
        .catch((e: unknown) => ({
          status: "error" as const,
          error: String(e),
        }));
      if (r.status === "ok") {
        // The bar counts the meetings that did change.
        setFix((x) => x && { ...x, more: r.data.length });
        onDone();
        return [...ids, ...r.data];
      }
      setFix((x) => x && { ...x, more: 0 });
      failed(r.error);
      return ids;
    });
  };

  // "Rückgängig" / "Rückgängig (alle)": every meeting it changed.
  const undoFix = () => {
    setFix(null);
    setMoved({});
    setMark(null);
    const undoing = fixed.current;
    void undoing
      .then(async (ids) => {
        // A correction started meanwhile keeps its own undo.
        if (fixed.current === undoing) fixed.current = Promise.resolve([]);
        if (ids.length === 0) return;
        const r = await commands.undoSpeakerCorrection(ids);
        if (r.status === "ok") onDone();
        else failed(r.error);
      })
      .catch((e: unknown) => failed(String(e)));
  };

  const noSpeaker = async (sp: string) => {
    setEditing(null);
    // Another change takes the meeting's one undo: the old bar goes.
    setFix(null);
    setLast(null);
    setGone((g) => ({ ...g, [sp]: true }));
    const r = await commands.notASpeaker(record.id, sp);
    if (r.status === "ok") {
      setRemoved({ speaker: sp, count: r.data });
      onDone();
    } else {
      setGone((g) => {
        const { [sp]: _, ...rest } = g;
        return rest;
      });
      notify({
        title: t("speakers.saveFailed"),
        detail: r.error,
        level: "error",
      });
    }
  };

  return (
    <div ref={box} className="flex flex-col gap-2 relative">
      <div className="flex flex-wrap gap-1.5">
        {/* A name given twice in a meeting before 0.2.68 is one chip. */}
        {[...new Set(record.speakers)]
          .filter((sp) => !gone[sp])
          // Given to someone who speaks here too: one chip, at once.
          .filter((sp) => !(moved[sp] && record.speakers.includes(moved[sp])))
          .map((sp) => {
            const shown = moved[sp] ?? given[sp] ?? sp;
            const p = proposals.find((x) => x.speaker === sp);
            const suggest =
              !given[sp] && !moved[sp] && p && (p.candidates ?? []).length > 0;
            // A name Sokki guessed: dotted, until the user says "Stimmt".
            const guessed =
              !moved[sp] && !given[sp] && !isMe(sp) && isGuess(naming[sp]);
            const me = isMe(shown);
            const optedOut = !!noMail[sp];
            const title = me
              ? t("meetings.renameSpeaker")
              : optedOut
                ? t("speakers.noMailOptOut")
                : mail[sp]
                  ? t("speakers.mailsTo", { email: mail[sp] })
                  : PLACEHOLDER.test(shown)
                    ? t("speakers.noMailNoName")
                    : t("speakers.noMailNoAddress");
            return (
              <button
                key={sp}
                type="button"
                aria-expanded={editing === sp}
                title={
                  guessed ? `${title} · ${t("speakers.card.guessed")}` : title
                }
                data-guessed={guessed || undefined}
                onClick={(e) => {
                  place(
                    e.currentTarget,
                    PLACEHOLDER.test(sp) ? PANEL_W : CARD_W,
                  );
                  setAdding(false);
                  setPresentCard(null);
                  setEditing(editing === sp ? null : sp);
                }}
                className={`${chipBase} ${suggest ? "text-text bg-wash border border-logo-primary" : editing === sp ? "bg-wash text-text ring-1 ring-logo-primary" : "bg-wash text-ink-2 hover:text-text"}`}
              >
                {!suggest && !me && (
                  <span
                    aria-hidden="true"
                    className={`size-1.5 rounded-full me-1.5 shrink-0 ${mail[sp] && !optedOut ? "bg-emerald-400" : "border border-ink-3"}`}
                  />
                )}
                {suggest ? (
                  guess(p.candidates, or)
                ) : guessed ? (
                  <span className="underline decoration-dotted decoration-[1.5px] underline-offset-[3px]">
                    {shown}
                  </span>
                ) : (
                  shown
                )}
              </button>
            );
          })}
        {present
          .filter((n) => !record.speakers.includes(n))
          .map((n) => {
            const optedOut = !!noMail[n];
            const title = optedOut
              ? `${t("speakers.present")} · ${t("speakers.noMailOptOut")}`
              : mail[n]
                ? t("speakers.presentMailsTo", { email: mail[n] })
                : t("speakers.presentNoMail");
            return (
              <button
                key={`present-${n}`}
                type="button"
                aria-expanded={presentCard === n}
                title={title}
                onClick={(e) => {
                  place(e.currentTarget);
                  setEditing(null);
                  setAdding(false);
                  setPresentCard(presentCard === n ? null : n);
                }}
                className={`${chipBase} gap-1.5 border border-dashed border-ink-3 ${presentCard === n ? "text-text ring-1 ring-logo-primary" : "text-ink-2 hover:text-text"}`}
              >
                <span
                  aria-hidden="true"
                  className={`size-1.5 rounded-full shrink-0 ${mail[n] && !optedOut ? "bg-emerald-400" : "border border-ink-3"}`}
                />
                {n}
                <MicOff
                  aria-hidden="true"
                  width={11}
                  height={11}
                  className="text-ink-3"
                />
              </button>
            );
          })}
        <button
          type="button"
          aria-expanded={adding}
          aria-label={t("speakers.addPersonLabel")}
          title={t("speakers.addPersonLabel")}
          onClick={(e) => {
            place(e.currentTarget);
            setEditing(null);
            setPresentCard(null);
            setAdding(!adding);
          }}
          className={`${chipBase} gap-1 ${adding ? "text-text ring-1 ring-logo-primary" : "border border-dashed border-ink-3 text-ink-3 hover:text-text"}`}
        >
          <Plus aria-hidden="true" width={11} height={11} />
          {t("speakers.addPerson")}
        </button>
      </div>
      {added && !editing && !adding && !presentCard && (
        <p className="text-[12px] text-ink-2 flex flex-wrap items-center gap-x-1.5">
          <span>
            {added.mail
              ? t("speakers.addedMail", { name: added.name })
              : t("speakers.addedNoMail", { name: added.name })}
          </span>
          <button
            type="button"
            onClick={() => void removePerson(added.name)}
            className="text-ink-2 underline underline-offset-2 hover:text-text cursor-pointer"
          >
            {t("speakers.undo")}
          </button>
        </p>
      )}
      {adding && (
        <AddPanel
          record={record}
          people={people}
          invited={invited}
          isMe={isMe}
          onAdd={(n, m) => void addPerson(n, m)}
          onClose={() => setAdding(false)}
          at={at}
        />
      )}
      {presentCard && (
        <PresentPanel
          key={presentCard}
          name={presentCard}
          meeting={{ id: record.id, title: meetingTitle }}
          noMail={!!noMail[presentCard]}
          onNoMailChange={(optOut) => {
            const target = presentCard;
            setNoMail((prev) => ({ ...prev, [target]: optOut }));
            void commands.setPersonMailOptOut(target, optOut).then((r) => {
              if (r.status !== "ok") {
                setNoMail((prev) => ({ ...prev, [target]: !optOut }));
                notify({
                  title: t("speakers.saveFailed"),
                  detail: r.error,
                  level: "error",
                });
              } else onDone();
            });
          }}
          onRemove={() => void removePerson(presentCard)}
          onClose={() => setPresentCard(null)}
          onDone={onDone}
          at={at}
        />
      )}
      {unnamed &&
        !editing &&
        !last &&
        !removed &&
        !added &&
        !adding &&
        !fix && <p className="text-[12px] text-ink-3">{t("speakers.hint")}</p>}
      {removed && !editing && (
        <p className="text-[12px] text-ink-2 flex flex-wrap items-center gap-x-1.5">
          <span>
            {t("speakers.noSpeakerDone", {
              speaker: removed.speaker,
              count: removed.count,
            })}
          </span>
          <button
            type="button"
            onClick={async () => {
              const sp = removed.speaker;
              setRemoved(null);
              const r = await commands.undoNaming(record.id, sp, "");
              setGone({});
              if (r.status === "ok") onDone();
              else
                notify({
                  title: t("speakers.saveFailed"),
                  detail: r.error,
                  level: "error",
                });
            }}
            className="text-ink-2 underline underline-offset-2 hover:text-text cursor-pointer"
          >
            {t("speakers.undo")}
          </button>
        </p>
      )}
      {last && !editing && (
        <GivenNote
          given={last}
          onUndo={async () => {
            setLast(null);
            const r = await commands.undoNaming(record.id, last.from, last.to);
            if (r.status === "ok") onDone();
            else
              notify({
                title: t("speakers.saveFailed"),
                detail: r.error,
                level: "error",
              });
          }}
        />
      )}
      {fix && !editing && (
        <>
          <FixBar fix={fix} onUndo={undoFix} />
          {!fix.answered && fix.elsewhere.length > 0 && (
            <SameGuessOffer
              key={`${fix.from}|${fix.to}`}
              fix={fix}
              onApply={(picked) => correctElsewhere(fix, picked)}
              onOnlyHere={() => setFix((f) => f && { ...f, answered: true })}
            />
          )}
        </>
      )}
      {editing && PLACEHOLDER.test(editing) && (
        <NamePanel
          key={editing}
          record={record}
          meetingTitle={meetingTitle}
          speaker={editing}
          candidates={
            proposals.find((x) => x.speaker === editing)?.candidates ?? []
          }
          people={people}
          onNamed={(name) => {
            setFix(null);
            setGiven((g) => ({ ...g, [editing]: name }));
            setEditing(null);
          }}
          onGiven={(g) => {
            setRemoved(null);
            setLast(g);
          }}
          onNoSpeaker={
            record.speakers.length > 1 && !isMe(editing)
              ? () => void noSpeaker(editing)
              : undefined
          }
          isMe={isMe(editing)}
          noMail={!!noMail[editing]}
          onNoMailChange={(optOut) => void setOptOut(editing, optOut)}
          onDone={onDone}
          onClose={() => setEditing(null)}
          at={at}
        />
      )}
      {editing && !PLACEHOLDER.test(editing) && (
        <SpeakerCard
          key={editing}
          record={record}
          meetingTitle={meetingTitle}
          speaker={editing}
          naming={naming[editing]}
          namings={naming}
          people={people}
          invited={invited}
          isMe={isMe}
          noMail={!!noMail[editing]}
          onNoMailChange={(optOut) => setOptOut(editing, optOut, true)}
          onNoSpeaker={
            record.speakers.length > 1 && !isMe(editing)
              ? () => void noSpeaker(editing)
              : undefined
          }
          onConfirm={() => confirm(editing)}
          onRenamed={(to) => renamePerson(editing, to)}
          onReassign={(to, emails) => reassign(editing, to, emails)}
          onDone={onDone}
          onClose={() => setEditing(null)}
          at={at}
        />
      )}
      {!unnamed && !editing && !fix && <VoiceOffer key={key} record={record} />}
    </div>
  );
};

/** One line under the chips after a speaker went to someone Sokki knows:
 * what was merged, whether the voice was learned, and why not. */
const GivenNote: React.FC<{ given: Given; onUndo: () => void }> = ({
  given,
  onUndo,
}) => {
  const { t } = useTranslation();
  const c = given.check;
  return (
    <p className="text-[12px] text-ink-2 flex flex-wrap items-center gap-x-1.5">
      <span>{t("speakers.merged", { from: given.from, to: given.to })}</span>
      {c?.learned && <span className="text-moss">{t("speakers.learned")}</span>}
      {c && !c.learned && c.closer_to && (
        <span className="text-warning">
          {t("speakers.notLearnedCloser", { name: c.closer_to })}
        </span>
      )}
      {c && !c.learned && !c.closer_to && c.reason === "short" && (
        <span className="text-ink-3">{t("speakers.notLearnedShort")}</span>
      )}
      <button
        type="button"
        onClick={onUndo}
        className="text-ink-2 underline underline-offset-2 hover:text-text cursor-pointer"
      >
        {t("speakers.undo")}
      </button>
    </p>
  );
};

/** The person card, hanging from the clicked chip, over the note. The
 * name is always a field: typing shows the people Sokki knows (the voice
 * match and the invited first), a click gives the speaker to one of them.
 * A named speaker's name can be corrected the same way. Addresses below.
 * Everything is kept on Enter, Esc or a click outside; no button
 * (Ablauf 3, Robin 29 Nov 2026). */
const NamePanel: React.FC<{
  record: MeetingRecord;
  meetingTitle: string;
  speaker: string;
  candidates: NameCandidate[];
  people: Person[];
  onNamed: (name: string) => void;
  onGiven: (g: Given) => void;
  onDone: () => void;
  onClose: () => void;
  /** "Kein Sprecher" (echo, noise); missing for the user and a lone speaker. */
  onNoSpeaker?: () => void;
  isMe: boolean;
  noMail: boolean;
  onNoMailChange: (optOut: boolean) => void;
  at: { top: number; left: number; arrow: number };
}> = ({
  record,
  meetingTitle,
  speaker,
  candidates,
  people,
  onNamed,
  onGiven,
  onDone,
  onClose,
  onNoSpeaker,
  isMe,
  noMail,
  onNoMailChange,
  at,
}) => {
  const { t } = useTranslation();
  const clip = useVoiceClip();
  const placeholder = PLACEHOLDER.test(speaker);
  const [name, setName] = useState(placeholder ? "" : speaker);
  const [emails, setEmails] = useState("");
  // The sound, or while it lasts the speaker's sample (48 h by default).
  const audio =
    !record.audio_deleted ||
    (!!record.samples_until && Date.parse(record.samples_until) > Date.now());
  const card = useRef<HTMLDivElement>(null);
  // The person's saved addresses, so the field shows them and a save only
  // happens when they changed.
  const saved = useRef<string[]>([]);
  // The person's tags (design B): shown and edited in the card too.
  const [tags, setTags] = useState<PersonTagInfo[] | null>(null);
  useEffect(() => {
    if (placeholder || isMe) return;
    let live = true;
    void commands
      .personTags(speaker)
      .then((list) => {
        if (live && Array.isArray(list)) setTags(list);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [speaker, placeholder, isMe]);
  useEffect(() => {
    if (placeholder) return;
    let live = true;
    void commands
      .personEmails(speaker)
      .then((list) => {
        if (!live || !Array.isArray(list)) return;
        saved.current = list;
        setEmails((typed) => (typed ? typed : list.join(", ")));
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [speaker, placeholder]);

  // What's typed is saved on Enter and when the card closes (click
  // outside, Esc): an address typed is never lost (Robin, 27 Nov).
  const latest = useRef({ name, emails });
  latest.current = { name, emails };
  const done = useRef(false);

  const give = async (to: string, mails: string[]) => {
    const n = to.trim();
    if (!n || n === speaker) return;
    onNamed(n);
    // Someone Sokki knows, or who spoke here too: the two are one person.
    // Sokki checks the voice before it learns from it (research
    // speaker-merge-profile-2026-11.md).
    const known =
      record.speakers.includes(n) || people.some((p) => p.name === n);
    let check: VoiceSampleCheck | null = null;
    if (known) {
      const c = await commands
        .learnVoiceSample(record.id, speaker, n)
        .catch(() => null);
      if (c?.status === "ok") check = c.data;
    }
    const r = await commands.nameVoice(
      [{ meeting_id: record.id, speaker }],
      n,
      mails,
      // Keeping a new voice is asked once, for everyone, at the end
      // (VoiceOffer).
      false,
    );
    if (r.status === "ok") {
      if (known) onGiven({ from: speaker, to: n, check });
      onDone();
    } else
      notify({
        title: t("speakers.saveFailed"),
        detail: r.error,
        level: "error",
      });
  };

  /** Saves what's typed: a new name names the speaker (with the
   * addresses); the same name with other addresses keeps those. */
  const commit = () => {
    if (done.current) return;
    done.current = true;
    const n = latest.current.name.trim();
    const mails = parseEmails(latest.current.emails);
    if (n && n !== speaker) {
      void give(n, mails);
      return;
    }
    if (placeholder) return;
    const same =
      mails.length === saved.current.length &&
      mails.every((m) => saved.current.includes(m));
    if (same) return;
    saved.current = mails;
    void commands.setPersonEmails(speaker, mails).then((r) => {
      if (r.status !== "ok")
        notify({
          title: t("speakers.saveFailed"),
          detail: r.error,
          level: "error",
        });
    });
  };

  const close = () => {
    commit();
    onClose();
  };
  const closeRef = useRef(close);
  closeRef.current = close;

  useEffect(() => {
    // (Again after React's development double mount, whose cleanup below
    // already committed nothing.)
    done.current = false;
    const down = (e: MouseEvent) => {
      const target = e.target as Node;
      // A chip toggles the card itself.
      const chip = (target as Element).closest?.("[aria-expanded]");
      if (card.current && !card.current.contains(target) && !chip)
        closeRef.current();
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") closeRef.current();
    };
    document.addEventListener("mousedown", down);
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("mousedown", down);
      document.removeEventListener("keydown", key);
      // A chip click or another chip closes the card too: keep what's typed.
      commit();
    };
  }, []);

  const pick = (to: string, mails: string[]) => {
    done.current = true;
    void give(to, mails);
  };
  const onEnter = (e: React.KeyboardEvent) => {
    if (e.key === "Enter") close();
  };
  // ⌫ in an empty name field: "Kein Sprecher" (not a held key's repeats).
  const onNameKey = (e: React.KeyboardEvent) => {
    if (e.key === "Backspace" && !e.repeat && name === "" && onNoSpeaker) {
      e.preventDefault();
      done.current = true;
      onNoSpeaker();
      return;
    }
    onEnter(e);
  };
  const keys = useKeyNames();

  // Who it may be: Sokki's proposals first, then everyone known whose name
  // starts with what's typed (any word), the speakers of this meeting too.
  const typed = name.trim().toLowerCase();
  const changed = name.trim() !== (placeholder ? "" : speaker);
  const starts = (n: string) =>
    !typed ||
    n
      .toLowerCase()
      .split(/\s+/)
      .some((w) => w.startsWith(typed)) ||
    n.toLowerCase().startsWith(typed);
  type Match = { name: string; sub: string; emails: string[] };
  const matches: Match[] = [];
  const add = (m: Match) => {
    if (m.name === speaker || matches.some((x) => x.name === m.name)) return;
    if (matches.length < 5) matches.push(m);
  };
  for (const c of candidates)
    if (starts(c.name))
      add({
        name: c.name,
        sub: [
          c.source === "voice"
            ? t("speakers.fromVoice")
            : t("speakers.invited"),
          c.email,
        ]
          .filter(Boolean)
          .join(" · "),
        emails: c.email ? [c.email] : [],
      });
  if (typed || placeholder) {
    for (const s of record.speakers)
      if (!PLACEHOLDER.test(s) && starts(s)) {
        const p = people.find((x) => x.name === s);
        add({
          name: s,
          sub: p?.me ? t("speakers.itsYou") : t("speakers.alsoHere"),
          emails: p?.emails ?? [],
        });
      }
    if (typed)
      for (const p of people)
        if (starts(p.name))
          add({
            name: p.name,
            sub: p.me ? t("speakers.itsYou") : (p.emails[0] ?? ""),
            emails: p.emails,
          });
  }
  const exact = matches.some((m) => m.name.toLowerCase() === typed);
  const showList = (placeholder || changed) && matches.length > 0;
  // A new person: a button to confirm it, Enter does the same (Robin,
  // 29 Nov 2026).
  const creating = !!typed && !exact && changed;
  // Addresses: for a person, or a new name typed.
  const showMail = !placeholder || (typed && !exact);
  const field =
    "w-full h-8 px-2.5 rounded-md bg-wash border border-line text-[13px] text-text placeholder:text-ink-3 focus:outline-none focus:border-logo-primary";
  const nameField = (
    <input
      autoFocus={placeholder}
      value={name}
      placeholder={t("speakers.namePlaceholder")}
      aria-label={t("speakers.name")}
      onChange={(e) => setName(e.target.value)}
      onKeyDown={onNameKey}
      className={field}
    />
  );
  const mailField = (
    <input
      value={emails}
      placeholder={t("speakers.emails")}
      aria-label={t("speakers.emails")}
      onChange={(e) => setEmails(e.target.value)}
      onKeyDown={onEnter}
      className={field}
    />
  );

  return (
    <div
      ref={card}
      role="dialog"
      aria-label={t("speakers.is", { speaker })}
      style={{ top: at.top, left: at.left, width: PANEL_W }}
      className="vb-card p-3 flex flex-col gap-2.5 absolute z-20 border border-line-strong shadow-[0_16px_40px_rgba(0,0,0,0.45)]"
    >
      <span
        aria-hidden="true"
        style={{ left: at.arrow }}
        className="absolute -top-[6px] size-[10px] rotate-45 bg-[var(--vb-card)] border-l border-t border-line-strong"
      />
      <div className="flex items-center gap-2">
        {audio && (
          <button
            type="button"
            aria-label={t("speakers.play")}
            title={t("speakers.play")}
            onClick={() => void clip.play("chip", record.id, speaker, null)}
            className="size-6 grid place-items-center rounded-full text-white bg-background-ui cursor-pointer shrink-0"
          >
            {clip.playing ? (
              <Pause width={11} height={11} />
            ) : (
              <Play width={11} height={11} className="ms-0.5" />
            )}
          </button>
        )}
        <span className="text-[13px] text-ink-2">
          {placeholder ? t("speakers.is", { speaker }) : t("speakers.name")}
        </span>
      </div>
      {nameField}
      {showList && (
        <div className="flex flex-col -mx-1">
          {matches.map((m) => (
            <button
              key={m.name}
              type="button"
              onClick={() => pick(m.name, m.emails)}
              className="flex items-center gap-2 px-1 py-1 rounded-md text-start hover:bg-wash cursor-pointer"
            >
              <span
                aria-hidden="true"
                className="size-6 rounded-full grid place-items-center bg-wash text-[10px] font-semibold text-ink-2 shrink-0"
              >
                {initials(m.name)}
              </span>
              <span className="flex flex-col min-w-0">
                <span className="text-[13px] font-medium truncate">
                  {m.name}
                </span>
                {m.sub && (
                  <span className="text-[11px] text-ink-3 truncate">
                    {m.sub}
                  </span>
                )}
              </span>
            </button>
          ))}
        </div>
      )}
      {showMail && mailField}
      {!placeholder && !isMe && !changed && tags && (
        <PersonTags name={speaker} tags={tags} compact onChange={setTags} />
      )}
      {!placeholder && !isMe && !changed && (
        <label className="flex items-center gap-2 text-[12px] text-ink-2 cursor-pointer">
          <input
            type="checkbox"
            checked={!noMail}
            onChange={(e) => onNoMailChange(!e.target.checked)}
          />
          <span>{t("speakers.mailSummaries")}</span>
        </label>
      )}
      {onNoSpeaker && !changed && (
        <div className="flex flex-col pt-2 -mx-1 border-t border-line">
          <button
            type="button"
            onClick={() => {
              done.current = true;
              onNoSpeaker();
            }}
            className="flex items-center gap-2 px-1 py-1 rounded-md text-start hover:bg-wash cursor-pointer"
          >
            <span
              aria-hidden="true"
              className="size-6 rounded-full grid place-items-center bg-wash text-ink-2 shrink-0"
            >
              <VolumeX width={13} height={13} />
            </span>
            <span className="flex flex-col min-w-0 flex-1">
              <span className="text-[13px] font-medium">
                {t("speakers.noSpeaker")}
              </span>
              <span className="text-[11px] text-ink-3">
                {t("speakers.noSpeakerHint")}
              </span>
            </span>
            <Kbd>{keys.backspace}</Kbd>
          </button>
        </div>
      )}
      {creating ? (
        <CreateRow onCreate={() => close()} />
      ) : (
        <p className="text-[11px] text-ink-3">{t("speakers.keptOnClose")}</p>
      )}
      {!changed && (
        <AllPeopleRow
          person={placeholder ? undefined : speaker}
          meeting={{ id: record.id, title: meetingTitle }}
          onLeave={close}
        />
      )}
      {clip.error && (
        <p className="text-[12px] text-error select-text">{clip.error}</p>
      )}
    </div>
  );
};

/** "Anlegen ↩" for a new person: the key as a chip in the button
 * (docs/design/shortcuts.md, Robin picked version A on 29 Nov 2026). */
const CreateRow: React.FC<{ onCreate: () => void }> = ({ onCreate }) => {
  const { t } = useTranslation();
  const keys = useKeyNames();
  return (
    <div className="flex justify-end">
      <button
        type="button"
        onClick={onCreate}
        className="h-7 ps-3 pe-1.5 inline-flex items-center gap-2 rounded-[8px] text-[13px] font-medium text-white bg-background-ui hover:bg-background-ui-hover cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-logo-primary"
      >
        {t("speakers.create")}
        <Kbd onFill>{keys.enter}</Kbd>
      </button>
    </div>
  );
};

/** Once every speaker has a name: one question whether Sokki may keep the
 * new voices, with a box per person that starts empty, since consent is
 * theirs (GDPR Art. 7, 9). Answered once per meeting. */
const VoiceOffer: React.FC<{ record: MeetingRecord }> = ({ record }) => {
  const { t } = useTranslation();
  const [names, setNames] = useState<string[]>([]);
  const [ticked, setTicked] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    void commands
      .meetingVoiceOffer(record.id)
      .then((r) => {
        if (live && r?.status === "ok")
          setNames(Array.isArray(r.data) ? r.data : []);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [record.id]);
  if (names.length === 0) return null;

  const answer = async (keep: string[]) => {
    // The card goes at once; the voices are saved in the background.
    setNames([]);
    for (const n of keep) {
      const r = await commands.nameVoice(
        [{ meeting_id: record.id, speaker: n }],
        n,
        [],
        true,
      );
      if (r.status !== "ok") {
        setError(r.error);
        return;
      }
    }
    await commands.voiceOfferDone(record.id);
  };

  return (
    <div className="vb-card p-3 flex flex-col gap-2 max-w-[520px]">
      <div className="text-[13px] font-medium">{t("speakers.offerTitle")}</div>
      <div className="text-[12px] text-ink-3">{t("speakers.offerHint")}</div>
      {names.map((n) => (
        <label key={n} className="flex items-center gap-2 text-[13px]">
          <input
            type="checkbox"
            checked={ticked.includes(n)}
            onChange={(e) =>
              setTicked((x) =>
                e.target.checked ? [...x, n] : x.filter((y) => y !== n),
              )
            }
          />
          {n}
        </label>
      ))}
      <div className="flex gap-2 pt-1">
        <Button
          size="sm"
          disabled={ticked.length === 0}
          onClick={() => void answer(ticked)}
        >
          {t("speakers.offerKeep")}
        </Button>
        <Button size="sm" variant="secondary" onClick={() => void answer([])}>
          {t("speakers.offerLater")}
        </Button>
      </div>
      {error && <p className="text-[12px] text-error select-text">{error}</p>}
    </div>
  );
};

/** "+ Person": who else was there. Typing shows the meeting's invitees
 * first, then everyone Sokki knows; a click adds one, Enter adds what's
 * typed (with addresses for someone new). Esc or a click outside closes
 * without adding (design A, Robin 4 Dec 2026). */
const AddPanel: React.FC<{
  record: MeetingRecord;
  people: Person[];
  invited: Invited[];
  isMe: (name: string) => boolean;
  onAdd: (name: string, emails: string[]) => void;
  onClose: () => void;
  at: { top: number; left: number; arrow: number };
}> = ({ record, people, invited, isMe, onAdd, onClose, at }) => {
  const { t } = useTranslation();
  const keys = useKeyNames();
  const card = useRef<HTMLDivElement>(null);
  const [name, setName] = useState("");
  const [emails, setEmails] = useState("");
  useDismiss(card, onClose);
  const inMeeting = new Set([...record.speakers, ...(record.present ?? [])]);
  const typed = name.trim().toLowerCase();
  const starts = (n: string) =>
    !typed ||
    n.toLowerCase().startsWith(typed) ||
    n
      .toLowerCase()
      .split(/\s+/)
      .some((w) => w.startsWith(typed));
  // `keep`: addresses to keep on the person when added (an invitee's).
  type Match = { name: string; sub: string; keep: string[] };
  const matches: Match[] = [];
  const push = (m: Match) => {
    if (inMeeting.has(m.name) || isMe(m.name)) return;
    if (matches.some((x) => x.name === m.name) || matches.length >= 5) return;
    matches.push(m);
  };
  for (const i of invited)
    if (starts(i.name))
      push({
        name: i.name,
        sub: [t("speakers.invited"), i.email].filter(Boolean).join(" · "),
        keep: i.email ? [i.email] : [],
      });
  if (typed)
    for (const p of people)
      if (!p.me && starts(p.name))
        push({ name: p.name, sub: p.emails[0] ?? "", keep: [] });
  // Enter takes the exact match, else the first (marked) one; with no
  // match at all it's someone new, with an address field.
  const exact = matches.find((m) => m.name.toLowerCase() === typed);
  const chosen = typed ? (exact ?? matches[0]) : undefined;
  const add = () => {
    if (!typed) return;
    if (chosen) onAdd(chosen.name, chosen.keep);
    else onAdd(name, parseEmails(emails));
  };
  const onEnter = (e: React.KeyboardEvent) => {
    if (e.key === "Enter") add();
  };
  return (
    <CardShell label={t("speakers.whoElse")} at={at} card={card}>
      <span className="text-[13px] text-ink-2">{t("speakers.whoElse")}</span>
      <input
        autoFocus
        value={name}
        placeholder={t("speakers.namePlaceholder")}
        aria-label={t("speakers.name")}
        onChange={(e) => setName(e.target.value)}
        onKeyDown={onEnter}
        className={FIELD}
      />
      {matches.length > 0 && (
        <div className="flex flex-col -mx-1">
          {matches.map((m) => (
            <button
              key={m.name}
              type="button"
              onClick={() => onAdd(m.name, m.keep)}
              className={`flex items-center gap-2 px-1 py-1 rounded-md text-start hover:bg-wash cursor-pointer ${m === chosen ? "bg-wash" : ""}`}
            >
              <span
                aria-hidden="true"
                className="size-6 rounded-full grid place-items-center bg-wash text-[10px] font-semibold text-ink-2 shrink-0"
              >
                {initials(m.name)}
              </span>
              <span className="flex flex-col min-w-0">
                <span className="text-[13px] font-medium truncate">
                  {m.name}
                </span>
                {m.sub && (
                  <span className="text-[11px] text-ink-3 truncate">
                    {m.sub}
                  </span>
                )}
              </span>
            </button>
          ))}
        </div>
      )}
      {typed && !chosen && (
        <input
          value={emails}
          placeholder={t("speakers.emails")}
          aria-label={t("speakers.emails")}
          onChange={(e) => setEmails(e.target.value)}
          onKeyDown={onEnter}
          className={FIELD}
        />
      )}
      {typed ? (
        <div className="flex justify-end">
          <button
            type="button"
            onClick={add}
            className="h-7 ps-3 pe-1.5 inline-flex items-center gap-2 rounded-[8px] text-[13px] font-medium text-white bg-background-ui hover:bg-background-ui-hover cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-logo-primary"
          >
            {t("speakers.add")}
            <Kbd onFill>{keys.enter}</Kbd>
          </button>
        </div>
      ) : (
        <p className="text-[11px] text-ink-3">{t("speakers.addHint")}</p>
      )}
    </CardShell>
  );
};

/** The card of someone added by hand: their addresses (kept on close),
 * whether they get the notes, and "Nicht dabei" to take them out. */
const PresentPanel: React.FC<{
  name: string;
  meeting: { id: string; title: string };
  noMail: boolean;
  onNoMailChange: (optOut: boolean) => void;
  onRemove: () => void;
  onClose: () => void;
  onDone: () => void;
  at: { top: number; left: number; arrow: number };
}> = ({
  name,
  meeting,
  noMail,
  onNoMailChange,
  onRemove,
  onClose,
  onDone,
  at,
}) => {
  const { t } = useTranslation();
  const card = useRef<HTMLDivElement>(null);
  const [emails, setEmails] = useState("");
  const saved = useRef<string[]>([]);
  const latest = useRef(emails);
  latest.current = emails;
  useEffect(() => {
    let live = true;
    void commands
      .personEmails(name)
      .then((list) => {
        if (!live || !Array.isArray(list)) return;
        saved.current = list;
        setEmails((typed) => (typed ? typed : list.join(", ")));
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [name]);
  const close = () => {
    const mails = parseEmails(latest.current);
    const same =
      mails.length === saved.current.length &&
      mails.every((m) => saved.current.includes(m));
    if (!same) {
      saved.current = mails;
      void commands.setPersonEmails(name, mails).then((r) => {
        if (r.status !== "ok")
          notify({
            title: t("speakers.saveFailed"),
            detail: r.error,
            level: "error",
          });
        else onDone();
      });
    }
    onClose();
  };
  useDismiss(card, close);
  return (
    <CardShell label={name} at={at} card={card}>
      <div className="flex flex-col">
        <span className="text-[13px] font-medium">{name}</span>
        <span className="text-[11px] text-ink-3 inline-flex items-center gap-1">
          <MicOff aria-hidden="true" width={11} height={11} />
          {t("speakers.present")}
        </span>
      </div>
      <input
        value={emails}
        placeholder={t("speakers.emails")}
        aria-label={t("speakers.emails")}
        onChange={(e) => setEmails(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") close();
        }}
        className={FIELD}
      />
      <label className="flex items-center gap-2 text-[12px] text-ink-2 cursor-pointer">
        <input
          type="checkbox"
          checked={!noMail}
          onChange={(e) => onNoMailChange(!e.target.checked)}
        />
        <span>{t("speakers.mailSummaries")}</span>
      </label>
      <div className="flex flex-col pt-2 -mx-1 border-t border-line">
        <button
          type="button"
          onClick={onRemove}
          className="flex items-center gap-2 px-1 py-1 rounded-md text-start hover:bg-wash cursor-pointer"
        >
          <span
            aria-hidden="true"
            className="size-6 rounded-full grid place-items-center bg-wash text-ink-2 shrink-0"
          >
            <UserMinus width={13} height={13} />
          </span>
          <span className="flex flex-col min-w-0 flex-1">
            <span className="text-[13px] font-medium">
              {t("speakers.notPresent")}
            </span>
            <span className="text-[11px] text-ink-3">
              {t("speakers.notPresentHint")}
            </span>
          </span>
        </button>
      </div>
      <AllPeopleRow person={name} meeting={meeting} onLeave={close} />
    </CardShell>
  );
};
