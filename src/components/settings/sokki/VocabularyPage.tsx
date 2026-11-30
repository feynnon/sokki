import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ArrowRight, Plus, X } from "lucide-react";
import {
  commands,
  type Abbreviation,
  type EnglishSpelling,
  type MeetingSettings,
  type RepeatedTypo,
} from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { Input } from "@/components/ui/Input";
import { Kbd, useKeyNames } from "@/components/ui/Kbd";
import { Page, PageHeader } from "./parts";
import { EDIT_WORD_EVENT, takePendingWord } from "@/lib/editWord";

/** One list of names and terms for meetings and dictation. The summary
 * prompt lists them all. Dictation swaps in only words of 6+ letters
 * (`swap_words`): shorter ones turned "Lied" into "Lead" and "mit" into
 * "Meta" in tests. Below the list: what Sokki learned from the user's
 * writing ("Keep what I write") and how the speech model hears it.
 * Abbreviations: short forms written out while typing ("eig" -> "eigentlich",
 * Robin 29.11.2026); a short word in the list can become one. */

/** How Sokki writes English, and the typos the user keeps typing (Robin,
 * 30.11.2026: "ask whether to set US or british english, and keep that";
 * "show when he keeps misspelling a word"). Both are rewritten while typing,
 * like an abbreviation; Backspace right after keeps what was typed. */
const SpellingCard: React.FC<{
  english: EnglishSpelling | null | undefined;
  onChanged: () => Promise<void> | void;
}> = ({ english, onChanged }) => {
  const { t } = useTranslation();
  const [typos, setTypos] = useState<RepeatedTypo[]>([]);
  const load = () =>
    void commands.dictionaryRepeatedTypos().then((x) => setTypos(x ?? []));
  useEffect(load, []);
  const choices: [EnglishSpelling, string][] = [
    ["american", t("sokki.vocabulary.englishAmerican")],
    ["british", t("sokki.vocabulary.englishBritish")],
    ["both", t("sokki.vocabulary.englishBoth")],
  ];
  const setEnglish = async (v: EnglishSpelling) => {
    await commands.changeEnglishSpellingSetting(v);
    await onChanged();
  };
  const fix = async (r: RepeatedTypo) => {
    await (r.fixed
      ? commands.dictionaryRemoveTypoFix(r.typed)
      : commands.dictionaryAddTypoFix(r.typed, r.fix));
    load();
    await onChanged();
  };
  return (
    <section
      className="vb-card p-4 flex flex-col gap-3"
      aria-label={t("sokki.vocabulary.spelling")}
    >
      <div className="flex items-center gap-3">
        <div className="flex-1 flex flex-col gap-0.5">
          <h2 className="text-[13px] text-ink-3">
            {t("sokki.vocabulary.english")}
          </h2>
          <p className="text-[12px] text-ink-3">
            {t("sokki.vocabulary.englishNote")}
          </p>
        </div>
        <div
          role="radiogroup"
          aria-label={t("sokki.vocabulary.english")}
          className="inline-flex flex-none rounded-lg bg-wash border border-line p-0.5"
        >
          {choices.map(([v, label]) => (
            <button
              key={v}
              type="button"
              role="radio"
              aria-checked={(english ?? "both") === v}
              onClick={() => void setEnglish(v)}
              className={`h-7 px-3 rounded-md text-[12px] cursor-pointer ${
                (english ?? "both") === v
                  ? "bg-background-ui text-white"
                  : "text-ink-2 hover:bg-line"
              }`}
            >
              {label}
            </button>
          ))}
        </div>
      </div>
      <div className="flex flex-col gap-1 border-t border-line pt-3">
        <h2 className="text-[13px] text-ink-3">
          {t("sokki.vocabulary.typos")}
        </h2>
        <p className="text-[12px] text-ink-3">
          {t("sokki.vocabulary.typosNote")}
        </p>
        {typos.length === 0 ? (
          <p className="text-[12px] text-ink-3 py-1">
            {t("sokki.vocabulary.typosNone")}
          </p>
        ) : (
          <ul className="flex flex-col">
            {typos.map((r) => (
              <li
                key={r.typed}
                className="flex items-center gap-3 py-1.5 text-[13px]"
              >
                <span className="flex-1 min-w-0 truncate">
                  <span className="line-through decoration-red-400/70 text-ink-2">
                    {r.typed}
                  </span>
                  <span className="text-ink-3"> → </span>
                  <b>{r.fix}</b>
                  {r.count > 0 && (
                    <span className="text-ink-3">
                      {" · "}
                      {t("sokki.vocabulary.typoCount", { count: r.count })}
                    </span>
                  )}
                </span>
                {r.fixed ? (
                  <>
                    <span className="text-[12px] text-ink-3">
                      {t("sokki.vocabulary.typoFixed")}
                    </span>
                    <button
                      type="button"
                      aria-label={t("sokki.vocabulary.typoStop", {
                        word: r.typed,
                      })}
                      onClick={() => void fix(r)}
                      className="grid size-6 place-items-center rounded-full text-ink-3 hover:text-text hover:bg-line cursor-pointer"
                    >
                      <X width={12} height={12} />
                    </button>
                  </>
                ) : (
                  <button
                    type="button"
                    onClick={() => void fix(r)}
                    className="h-7 px-2.5 rounded-lg text-[12px] cursor-pointer text-white bg-background-ui hover:bg-background-ui-hover"
                  >
                    {t("sokki.vocabulary.typoFix")}
                  </button>
                )}
              </li>
            ))}
          </ul>
        )}
      </div>
    </section>
  );
};

/** "Hinzufügen ↩" next to a field: the key as a chip in the button
 * (docs/design/shortcuts.md, Robin picked A on 29 Nov 2026; here: "sonst
 * checke ich das nicht, dass ich enter drücken muss"). */
const AddButton: React.FC<{ onClick: () => void; label: string }> = ({
  onClick,
  label,
}) => {
  const keys = useKeyNames();
  return (
    <button
      type="button"
      onClick={onClick}
      aria-keyshortcuts="Enter"
      className="h-[38px] ps-3.5 pe-2 inline-flex flex-none items-center gap-2 rounded-lg text-[13px] font-medium text-white bg-background-ui hover:bg-background-ui-hover cursor-pointer focus:outline-none focus-visible:ring-2 focus-visible:ring-logo-primary"
    >
      {label}
      <Kbd onFill>{keys.enter}</Kbd>
    </button>
  );
};

/** A word that may be a short form: 2 to 5 small letters. */
const looksShort = (w: string) => /^\p{Ll}{2,5}$/u.test(w);

/** "vllt = vielleicht", also with → or ->. */
const parseAbbreviation = (s: string): Abbreviation | null => {
  const m = s.match(/^\s*(\S+)\s*(?:=|→|->)\s*(.+?)\s*$/);
  return m ? { short: m[1], long: m[2] } : null;
};
export const SokkiVocabularyPage: React.FC = () => {
  const { t } = useTranslation();
  const { settings, refreshSettings } = useSettings();
  const [draft, setDraft] = useState("");
  const [abbrDraft, setAbbrDraft] = useState("");
  const [selectDraft, setSelectDraft] = useState(false);
  const [suggested, setSuggested] = useState<Abbreviation[]>([]);
  const [fromMac, setFromMac] = useState<Abbreviation[]>([]);
  // A word from the dictionary pill's "Bearbeiten …": in the field,
  // selected, to correct and add with Enter.
  useEffect(() => {
    const take = () => {
      const w = takePendingWord();
      if (!w) return;
      setDraft(w);
      setSelectDraft(true);
    };
    take();
    window.addEventListener(EDIT_WORD_EVENT, take);
    return () => window.removeEventListener(EDIT_WORD_EVENT, take);
  }, []);
  // after the word is in the field: focus it and select the word
  useEffect(() => {
    if (!selectDraft) return;
    setSelectDraft(false);
    const el = document.getElementById(
      "vocabulary-input",
    ) as HTMLInputElement | null;
    el?.focus();
    el?.select();
  }, [selectDraft, draft]);
  useEffect(() => {
    void commands
      .dictionaryAbbreviationSuggestions()
      .then((x) => setSuggested(x ?? []));
    void commands.macosTextReplacements().then((x) => setFromMac(x ?? []));
  }, []);
  const meetings = settings?.meetings as MeetingSettings | undefined;
  if (!meetings) return null;
  const words = meetings.glossary;
  const learned = settings?.vocabulary_learned ?? [];
  const heardAs = settings?.vocabulary_heard_as ?? [];
  const abbreviations = settings?.abbreviations ?? [];
  const has = (short: string) => abbreviations.some((a) => a.short === short);
  const newFromMac = fromMac.filter((a) => !has(a.short));

  const saveAbbreviations = async (next: Abbreviation[]) => {
    await commands.dictionarySetAbbreviations(next);
    await refreshSettings();
  };
  const addAbbreviation = (a: Abbreviation) =>
    void saveAbbreviations([
      ...abbreviations.filter((x) => x.short !== a.short),
      a,
    ]);
  const addDraftAbbreviation = () => {
    const a = parseAbbreviation(abbrDraft);
    if (!a) return;
    setAbbrDraft("");
    addAbbreviation(a);
  };
  /** A short word of the list becomes an abbreviation, with Sokki's guess
   * for the long form; without one, the field is filled to finish it. */
  const makeAbbreviation = async (w: string) => {
    const long = await commands.dictionaryAbbreviationGuess(w);
    if (long) {
      addAbbreviation({ short: w, long });
    } else {
      setAbbrDraft(`${w} = `);
      document.getElementById("abbreviation-input")?.focus();
    }
  };

  const save = async (next: string[]) => {
    const unique = Array.from(
      new Set(next.map((w) => w.trim()).filter(Boolean)),
    );
    unique.sort((a, b) =>
      a.localeCompare(b, undefined, { sensitivity: "base" }),
    );
    await commands.setMeetingSettings({ ...meetings, glossary: unique });
    await refreshSettings();
  };
  const add = () => {
    const parts = draft
      .split(",")
      .map((w) => w.trim())
      .filter(Boolean);
    if (parts.length === 0) return;
    setDraft("");
    void save([...words, ...parts]);
  };

  return (
    <Page>
      <PageHeader
        title={t("sokki.vocabulary.title")}
        description={t("sokki.vocabulary.description")}
      />
      <div className="vb-card p-4 flex flex-col gap-4">
        <div className="flex gap-2">
          <Input
            id="vocabulary-input"
            value={draft}
            placeholder={t("sokki.vocabulary.placeholder")}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") add();
            }}
            className="flex-1"
            aria-label={t("sokki.vocabulary.add")}
          />
          <AddButton onClick={add} label={t("sokki.vocabulary.addButton")} />
        </div>
        {words.length === 0 ? (
          <p className="text-[13px] text-ink-3">
            {t("sokki.vocabulary.empty")}
          </p>
        ) : (
          <ul
            className="flex flex-wrap gap-2"
            aria-label={t("sokki.vocabulary.title")}
          >
            {words.map((w) => (
              <li
                key={w}
                className="inline-flex items-center gap-1 rounded-full bg-wash border border-line pl-3 pr-1.5 h-7 text-[13px]"
              >
                {w}
                {looksShort(w) && (
                  <button
                    type="button"
                    aria-label={t("sokki.vocabulary.makeAbbreviation", {
                      word: w,
                    })}
                    title={t("sokki.vocabulary.makeAbbreviation", { word: w })}
                    onClick={() => void makeAbbreviation(w)}
                    className="grid size-5 place-items-center rounded-full text-ink-3 hover:text-text hover:bg-line cursor-pointer"
                  >
                    <ArrowRight width={12} height={12} />
                  </button>
                )}
                <button
                  type="button"
                  aria-label={t("sokki.vocabulary.remove", { word: w })}
                  onClick={() => void save(words.filter((x) => x !== w))}
                  className="grid size-5 place-items-center rounded-full text-ink-3 hover:text-text hover:bg-line cursor-pointer"
                >
                  <X width={12} height={12} />
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
      <section
        className="vb-card p-4 flex flex-col gap-3"
        aria-label={t("sokki.vocabulary.abbreviations")}
      >
        <div className="flex items-center gap-3">
          <h2 className="flex-1 text-[13px] text-ink-3">
            {t("sokki.vocabulary.abbreviations")}
          </h2>
          {newFromMac.length > 0 && (
            <button
              type="button"
              onClick={() =>
                void saveAbbreviations([...abbreviations, ...newFromMac])
              }
              className="h-7 px-2.5 rounded-lg border border-line-strong text-[13px] cursor-pointer hover:bg-line"
            >
              {t("sokki.vocabulary.abbreviationsFromMac", {
                count: newFromMac.length,
              })}
            </button>
          )}
        </div>
        <div className="flex gap-2">
          <Input
            id="abbreviation-input"
            className="flex-1"
            value={abbrDraft}
            placeholder={t("sokki.vocabulary.abbreviationsPlaceholder")}
            onChange={(e) => setAbbrDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") addDraftAbbreviation();
            }}
            aria-label={t("sokki.vocabulary.abbreviationsAdd")}
          />
          <AddButton
            onClick={addDraftAbbreviation}
            label={t("sokki.vocabulary.addButton")}
          />
        </div>
        {abbreviations.length > 0 && (
          <ul className="flex flex-wrap gap-2">
            {abbreviations.map((a) => (
              <li
                key={a.short}
                className="inline-flex items-center gap-1 rounded-full bg-wash border border-line pl-3 pr-1.5 h-7 text-[13px]"
              >
                <span className="font-mono text-[12px] text-ink-2">
                  {a.short}
                </span>
                <span className="text-ink-3">→</span>
                {a.long}
                <button
                  type="button"
                  aria-label={t("sokki.vocabulary.remove", { word: a.short })}
                  onClick={() =>
                    void saveAbbreviations(
                      abbreviations.filter((x) => x.short !== a.short),
                    )
                  }
                  className="grid size-5 place-items-center rounded-full text-ink-3 hover:text-text hover:bg-line cursor-pointer"
                >
                  <X width={12} height={12} />
                </button>
              </li>
            ))}
          </ul>
        )}
        {suggested.some((a) => !has(a.short)) && (
          <>
            <h3 className="text-[12px] text-ink-3">
              {t("sokki.vocabulary.abbreviationsSuggested")}
            </h3>
            <ul className="flex flex-wrap gap-2">
              {suggested
                .filter((a) => !has(a.short))
                .map((a) => (
                  <li key={a.short}>
                    <button
                      type="button"
                      onClick={() => addAbbreviation(a)}
                      className="inline-flex items-center gap-1 rounded-full border border-dashed border-line-strong px-3 h-7 text-[13px] text-ink-2 cursor-pointer hover:bg-line"
                    >
                      <Plus
                        width={12}
                        height={12}
                        className="text-accent-ink"
                      />
                      <span className="font-mono text-[12px]">{a.short}</span>
                      <span className="text-ink-3">→</span>
                      {a.long}
                    </button>
                  </li>
                ))}
            </ul>
          </>
        )}
        <p className="text-[12px] text-ink-3">
          {t("sokki.vocabulary.abbreviationsNote")}
        </p>
      </section>
      <SpellingCard
        english={settings?.english_spelling}
        onChanged={refreshSettings}
      />
      {learned.length > 0 && (
        <section className="vb-card p-4 flex flex-col gap-3">
          <h2 className="text-[13px] text-ink-3">
            {t("sokki.vocabulary.learned")}
          </h2>
          <ul className="flex flex-wrap gap-2">
            {learned.map((w) => (
              <li
                key={w}
                className="inline-flex items-center gap-1 rounded-full bg-wash border border-logo-primary pl-3 pr-1.5 h-7 text-[13px]"
              >
                {w}
                <button
                  type="button"
                  aria-label={t("sokki.vocabulary.remove", { word: w })}
                  onClick={() =>
                    void commands
                      .vocabularyForgetLearned(w)
                      .then(() => refreshSettings())
                  }
                  className="grid size-5 place-items-center rounded-full text-ink-3 hover:text-text hover:bg-line cursor-pointer"
                >
                  <X width={12} height={12} />
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
      {heardAs.length > 0 && (
        <section className="vb-card p-4 flex flex-col gap-3">
          <h2 className="text-[13px] text-ink-3">
            {t("sokki.vocabulary.heardAs")}
          </h2>
          <ul className="flex flex-wrap gap-2">
            {heardAs.map((h) => (
              <li
                key={h.heard}
                className="inline-flex items-center gap-1 rounded-full bg-wash border border-line pl-3 pr-1.5 h-7 text-[13px]"
              >
                <span className="font-mono text-[12px] text-ink-3">
                  {h.heard}
                </span>
                <span className="text-ink-3">→</span>
                {h.word}
                <button
                  type="button"
                  aria-label={t("sokki.vocabulary.remove", { word: h.heard })}
                  onClick={() =>
                    void commands
                      .vocabularyForgetHeardAs(h.heard)
                      .then(() => refreshSettings())
                  }
                  className="grid size-5 place-items-center rounded-full text-ink-3 hover:text-text hover:bg-line cursor-pointer"
                >
                  <X width={12} height={12} />
                </button>
              </li>
            ))}
          </ul>
          <p className="text-[12px] text-ink-3">
            {t("sokki.vocabulary.heardAsNote")}
          </p>
        </section>
      )}
    </Page>
  );
};
