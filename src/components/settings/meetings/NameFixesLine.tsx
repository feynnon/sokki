import React, { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Globe } from "lucide-react";
import { commands, type MeetingRecord, type NameFixRecord } from "@/bindings";

/** Under a summary: the names the summary's model corrected, already
 * applied in summary and transcript. Each chip says "heard → name" and
 * takes it back with one click; a taken-back chip is struck through and
 * "Wiederherstellen" makes it again (design A3, Robin 18.12.2026). Shows
 * at once; the note is rewritten in the background. */
export const NameFixesLine: React.FC<{ record: MeetingRecord }> = ({
  record,
}) => {
  const { t } = useTranslation();
  const [local, setLocal] = useState<NameFixRecord[] | null>(null);
  const [failed, setFailed] = useState(false);
  // Changes go to the backend one after the other (each rewrites the
  // note); every click shows at once.
  const queue = useRef<Promise<unknown>>(Promise.resolve());
  // A new list from the backend (processed again, another window) wins;
  // the same list fetched again (a list refresh) keeps the chip as shown.
  const key = JSON.stringify(record.name_fixes ?? []);
  const [from, setFrom] = useState(key);
  // While clicks are still on their way, the chips stay as clicked.
  const pending = useRef(0);
  if (from !== key && pending.current === 0) {
    setFrom(key);
    setLocal(null);
  }
  const fixes = local ?? record.name_fixes ?? [];
  if (fixes.length === 0) return null;
  const active = fixes.filter((f) => !f.undone).length;

  const set = (index: number | null, undo: boolean) => {
    // A failed call takes back only its own chips, to how they were.
    const was = new Map(fixes.map((f, i) => [i, f.undone]));
    const undoClick = () => {
      setLocal((now) =>
        (now ?? fixes).map((f, i) =>
          index === null || i === index
            ? { ...f, undone: was.get(i) ?? f.undone }
            : f,
        ),
      );
      setFailed(true);
    };
    const shown = fixes.map((f, i) =>
      index === null || i === index ? { ...f, undone: undo } : f,
    );
    setFailed(false);
    setLocal(shown);
    pending.current += 1;
    queue.current = queue.current.then(() =>
      commands
        .setNameFixUndone(record.id, index, undo)
        .then((r) => {
          if (r.status === "ok") {
            // Keep what later clicks already show.
            setLocal((now) =>
              (now ?? r.data).map((f, i) => ({
                ...r.data[i],
                undone: f.undone,
              })),
            );
          } else {
            undoClick();
          }
        })
        .catch(() => undoClick())
        .finally(() => {
          pending.current -= 1;
        }),
    );
  };

  const link =
    "ms-2 cursor-pointer text-logo-primary hover:underline bg-transparent border-0 p-0";
  return (
    <div className="mt-4 flex flex-col gap-[7px]" data-name-fixes>
      <div className="flex items-center gap-[7px] text-[12px] text-ink-3">
        <Globe width={13} height={13} aria-hidden="true" />
        <span>{t("nameFixes.header")}</span>
        {fixes.length > 1 && (
          <button
            type="button"
            className="ms-auto cursor-pointer bg-transparent border-0 p-0 text-ink-3 hover:text-text"
            onClick={() => set(null, active > 0)}
          >
            {active > 0 ? t("nameFixes.undoAll") : t("nameFixes.redoAll")}
          </button>
        )}
      </div>
      <ul className="m-0 p-0 list-none flex flex-wrap gap-[5px]">
        {fixes.map((f, i) => (
          <li
            key={`${f.heard}-${f.name}`}
            data-name-fix={f.name}
            data-undone={f.undone ? "true" : undefined}
            title={f.searched ? t("nameFixes.searched") : undefined}
            className={`inline-flex items-center h-6 px-[9px] rounded-full text-[12px] ${
              f.undone
                ? "border border-dashed border-line-strong text-ink-3"
                : "border border-line text-ink-2"
            }`}
          >
            <span className={f.undone ? "line-through" : undefined}>
              {f.heard} <span className="text-ink-3">→</span> {f.name}
            </span>
            <button
              type="button"
              className={link}
              onClick={() => set(i, !f.undone)}
            >
              {f.undone ? t("nameFixes.redo") : t("nameFixes.undo")}
            </button>
          </li>
        ))}
      </ul>
      {failed && (
        <p role="alert" className="m-0 text-[12px] text-error">
          {t("nameFixes.failed")}
        </p>
      )}
    </div>
  );
};
