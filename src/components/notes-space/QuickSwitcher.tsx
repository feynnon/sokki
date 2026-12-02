/** ⌘K inside the notes space: jump to a note by name, or find text in all
 * notes (`sokki_vault::Index::search`). ↑↓ pick, ↩ opens, esc closes. */
import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { File, Search, TextSearch } from "lucide-react";
import { commands, type Hit } from "@/bindings";
import { Kbd, useKeyNames } from "@/components/ui/Kbd";
import { nameOf, parentOf, useNotesSpace } from "@/stores/notesSpaceStore";

export const QuickSwitcher: React.FC = () => {
  const { t } = useTranslation();
  const keys = useKeyNames();
  const openNote = useNotesSpace((s) => s.openNote);
  const close = () => useNotesSpace.getState().setSwitcher(false);
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<Hit[]>([]);
  const [pick, setPick] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);

  useEffect(() => input.current?.focus(), []);

  useEffect(() => {
    let alive = true;
    void commands.notesSpaceSearch(query, 40).then((r) => {
      if (!alive || r.status !== "ok") return;
      setHits(r.data);
      setPick(0);
    });
    return () => {
      alive = false;
    };
  }, [query]);

  useEffect(() => {
    list.current
      ?.querySelector<HTMLElement>(`[data-index="${pick}"]`)
      ?.scrollIntoView({ block: "nearest" });
  }, [pick]);

  const choose = (h: Hit | undefined) => {
    if (!h) return;
    openNote(h.path, h.kind === "text" ? (h.line ?? undefined) : undefined);
  };

  const names = hits.filter((h) => h.kind === "name");
  const texts = hits.filter((h) => h.kind === "text");
  const ordered = [...names, ...texts];

  const row = (h: Hit, i: number) => (
    <button
      type="button"
      key={`${h.kind}:${h.path}:${h.line ?? 0}`}
      data-index={i}
      role="option"
      aria-selected={i === pick}
      onMouseMove={() => setPick(i)}
      onClick={() => choose(h)}
      className={`w-full flex items-start gap-2.5 rounded-lg px-2.5 py-1.5 text-start cursor-pointer ${i === pick ? "bg-line" : ""}`}
    >
      {h.kind === "name" ? (
        <File width={14} height={14} className="shrink-0 mt-[3px] text-ink-3" />
      ) : (
        <TextSearch
          width={14}
          height={14}
          className="shrink-0 mt-[3px] text-ink-3"
        />
      )}
      <span className="min-w-0 flex-1 flex flex-col">
        <span className="flex items-baseline gap-2 min-w-0">
          <span className="truncate text-[13.5px] text-text">
            {nameOf(h.path)}
          </span>
          {parentOf(h.path) && (
            <span className="truncate text-[12px] text-ink-3">
              {parentOf(h.path)}
            </span>
          )}
        </span>
        {h.snippet && (
          <span className="truncate text-[12.5px] text-ink-2">{h.snippet}</span>
        )}
      </span>
      {i === pick && (
        <span className="shrink-0 mt-[1px]">
          <Kbd>{keys.enter}</Kbd>
        </span>
      )}
    </button>
  );

  return (
    <div
      className="fixed inset-0 z-50 flex justify-center pt-[12vh] bg-black/30"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) close();
      }}
    >
      <div
        role="dialog"
        aria-label={t("notesSpace.search")}
        className="w-[560px] max-w-[calc(100%-32px)] h-fit max-h-[60vh] flex flex-col rounded-xl border border-line bg-background shadow-2xl overflow-hidden"
      >
        <div className="flex items-center gap-2 px-3 h-11 border-b border-line">
          <Search width={15} height={15} className="shrink-0 text-ink-3" />
          <input
            ref={input}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t("notesSpace.searchPlaceholder")}
            aria-label={t("notesSpace.search")}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown") {
                e.preventDefault();
                setPick((p) => Math.min(p + 1, ordered.length - 1));
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setPick((p) => Math.max(p - 1, 0));
              } else if (e.key === "Enter") {
                e.preventDefault();
                choose(ordered[pick]);
              } else if (e.key === "Escape") {
                e.preventDefault();
                e.stopPropagation();
                close();
              }
            }}
            className="flex-1 bg-transparent text-[14px] text-text placeholder:text-ink-3 focus:outline-none select-text"
          />
          <Kbd>{keys.esc}</Kbd>
        </div>
        <div
          ref={list}
          role="listbox"
          className="flex-1 min-h-0 overflow-y-auto p-1.5"
        >
          {ordered.length === 0 && (
            <p className="px-2.5 py-3 text-[13px] text-ink-3">
              {t("notesSpace.noHits")}
            </p>
          )}
          {names.length > 0 && query.trim() && (
            <p className="px-2.5 pt-1.5 pb-1 text-[11.5px] text-ink-3">
              {t("notesSpace.hitsNames")}
            </p>
          )}
          {names.map((h, i) => row(h, i))}
          {texts.length > 0 && (
            <p className="px-2.5 pt-2.5 pb-1 text-[11.5px] text-ink-3">
              {t("notesSpace.hitsText")}
            </p>
          )}
          {texts.map((h, i) => row(h, names.length + i))}
        </div>
      </div>
    </div>
  );
};
