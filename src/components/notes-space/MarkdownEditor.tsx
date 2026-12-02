/** The notes space's editor: CodeMirror with live preview. Saves as it is
 * typed (debounced) and takes in edits made outside Sokki when the note has
 * no unsaved typing. */
import React, { useEffect, useRef } from "react";
import { EditorState } from "@codemirror/state";
import { EditorView, keymap, placeholder } from "@codemirror/view";
import {
  defaultKeymap,
  history,
  historyKeymap,
  indentWithTab,
} from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { livePreview, previewClicks, previewTheme } from "./livePreview";
import { useNotesSpace } from "@/stores/notesSpaceStore";

/** Wait after the last keystroke before saving. */
const SAVE_AFTER_MS = 400;

export type SaveState = "saved" | "saving" | "error";

interface Props {
  path: string;
  /** Bumped when the note changed on disk. */
  diskVersion: number;
  read: (path: string) => Promise<string | null>;
  write: (path: string, text: string) => Promise<boolean>;
  onWikiLink: (target: string) => void;
  onUrl: (url: string) => void;
  onStats: (words: number, state: SaveState) => void;
  placeholderText: string;
  /** Focus the text once loaded. */
  autoFocus?: boolean;
  /** 1-based line to put the cursor on once loaded (a ⌘K text hit). */
  line?: number | null;
  onLineTaken?: () => void;
}

const countWords = (s: string) =>
  s.match(/[\p{L}\p{N}][\p{L}\p{N}'’-]*/gu)?.length ?? 0;

export const MarkdownEditor: React.FC<Props> = ({
  path,
  diskVersion,
  read,
  write,
  onWikiLink,
  onUrl,
  onStats,
  placeholderText,
  autoFocus,
  line,
  onLineTaken,
}) => {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const saved = useRef<string>("");
  const timer = useRef<number | null>(null);
  const pending = useRef(false);
  // The note's path now: it follows a rename or move without a new editor.
  const pathNow = useRef(path);
  pathNow.current = path;
  // The latest callbacks, for the editor's long-lived listeners.
  const cb = useRef({ onWikiLink, onUrl, onStats, write });
  cb.current = { onWikiLink, onUrl, onStats, write };

  const flush = async (v: EditorView) => {
    const p = pathNow.current;
    if (timer.current !== null) {
      window.clearTimeout(timer.current);
      timer.current = null;
    }
    if (!pending.current) return;
    const text = v.state.doc.toString();
    pending.current = false;
    const ok = await cb.current.write(p, text);
    if (ok) saved.current = text;
    cb.current.onStats(countWords(text), ok ? "saved" : "error");
  };

  // One editor per note.
  useEffect(() => {
    let alive = true;
    let v: EditorView | null = null;
    void read(pathNow.current).then((text) => {
      if (!alive || !host.current) return;
      saved.current = text ?? "";
      v = new EditorView({
        parent: host.current,
        state: EditorState.create({
          doc: saved.current,
          extensions: [
            history(),
            keymap.of([...defaultKeymap, ...historyKeymap, indentWithTab]),
            markdown({ base: markdownLanguage }),
            EditorView.lineWrapping,
            placeholder(placeholderText),
            livePreview,
            previewTheme,
            previewClicks({
              onWikiLink: (t) => cb.current.onWikiLink(t),
              onUrl: (u) => cb.current.onUrl(u),
            }),
            EditorView.updateListener.of((u) => {
              if (!u.docChanged) return;
              pending.current = true;
              cb.current.onStats(countWords(u.state.doc.toString()), "saving");
              if (timer.current !== null) window.clearTimeout(timer.current);
              const ed = u.view;
              timer.current = window.setTimeout(
                () => void flush(ed),
                SAVE_AFTER_MS,
              );
            }),
          ],
        }),
      });
      view.current = v;
      const ed = v;
      useNotesSpace.setState({ flush: () => flush(ed) });
      cb.current.onStats(countWords(saved.current), "saved");
      if (line && line <= v.state.doc.lines) {
        const at = v.state.doc.line(line).from;
        v.dispatch({
          selection: { anchor: at },
          effects: EditorView.scrollIntoView(at, { y: "center" }),
        });
        v.focus();
        onLineTaken?.();
      } else if (autoFocus) v.focus();
    });
    return () => {
      alive = false;
      if (useNotesSpace.getState().flush)
        useNotesSpace.setState({ flush: null });
      if (v) {
        // Leaving the note saves what is typed.
        void flush(v);
        v.destroy();
      }
      view.current = null;
    };
  }, []);

  // A ⌘K text hit in the note that is already open.
  useEffect(() => {
    const v = view.current;
    if (!v || !line || line > v.state.doc.lines) return;
    const at = v.state.doc.line(line).from;
    v.dispatch({
      selection: { anchor: at },
      effects: EditorView.scrollIntoView(at, { y: "center" }),
    });
    v.focus();
    onLineTaken?.();
  }, [line]);

  // An edit from outside: taken in unless the person is mid-typing.
  useEffect(() => {
    if (diskVersion === 0) return;
    const v = view.current;
    if (!v || pending.current) return;
    void read(pathNow.current).then((text) => {
      if (text === null || text === saved.current || pending.current) return;
      if (view.current !== v) return;
      const head = Math.min(v.state.selection.main.head, text.length);
      saved.current = text;
      v.dispatch({
        changes: { from: 0, to: v.state.doc.length, insert: text },
        selection: { anchor: head },
      });
      // Not typed here: nothing to save.
      pending.current = false;
      if (timer.current !== null) window.clearTimeout(timer.current);
      timer.current = null;
      cb.current.onStats(countWords(text), "saved");
    });
  }, [diskVersion]);

  return (
    <div
      ref={host}
      data-testid="notes-editor"
      className="notes-editor select-text cursor-text"
    />
  );
};
