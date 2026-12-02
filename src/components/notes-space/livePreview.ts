/** Live preview for the notes space's editor, like Obsidian's: the Markdown
 * stays plain on disk, but headings, bold, lists, checkboxes and links show
 * formatted. A line shows its marks (`##`, `**`, `[[ ]]`) only while the
 * cursor is on it, so the text can still be edited as typed. */
import { syntaxTree } from "@codemirror/language";
import { type EditorState, type Range, RangeSet } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  ViewPlugin,
  type ViewUpdate,
  WidgetType,
} from "@codemirror/view";

/** `[[target]]`, `[[target|shown]]`, `[[target#heading]]`. */
export const WIKILINK = /\[\[([^\]\n|]+)(?:\|([^\]\n]*))?\]\]/g;

class CheckboxWidget extends WidgetType {
  constructor(
    readonly checked: boolean,
    readonly pos: number,
  ) {
    super();
  }
  eq(o: CheckboxWidget) {
    return o.checked === this.checked && o.pos === this.pos;
  }
  toDOM() {
    const box = document.createElement("input");
    box.type = "checkbox";
    box.checked = this.checked;
    box.className = "cm-task-box";
    box.dataset.pos = String(this.pos);
    box.setAttribute("aria-label", this.checked ? "done" : "open");
    return box;
  }
  ignoreEvent() {
    return false;
  }
}

class BulletWidget extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const s = document.createElement("span");
    s.className = "cm-bullet";
    s.textContent = "•";
    return s;
  }
}

class RuleWidget extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const s = document.createElement("span");
    s.className = "cm-rule";
    return s;
  }
}

const hide = Decoration.replace({});
const mark = (cls: string, attrs?: Record<string, string>) =>
  Decoration.mark({ class: cls, attributes: attrs });
const line = (cls: string) => Decoration.line({ class: cls });

/** Lines the cursor or selection touches. */
const activeLines = (state: EditorState) => {
  const lines = new Set<number>();
  for (const r of state.selection.ranges) {
    const a = state.doc.lineAt(r.from).number;
    const b = state.doc.lineAt(r.to).number;
    for (let n = a; n <= b; n++) lines.add(n);
  }
  return lines;
};

function build(view: EditorView, focused: boolean): DecorationSet {
  const { state } = view;
  const active = focused ? activeLines(state) : new Set<number>();
  const on = (pos: number) => active.has(state.doc.lineAt(pos).number);
  const out: Range<Decoration>[] = [];

  for (const { from, to } of view.visibleRanges) {
    syntaxTree(state).iterate({
      from,
      to,
      enter: (n) => {
        const name = n.name;
        const h = /^ATXHeading(\d)$/.exec(name);
        if (h) {
          out.push(
            line(`cm-h cm-h${h[1]}`).range(state.doc.lineAt(n.from).from),
          );
          return;
        }
        switch (name) {
          case "HeaderMark": {
            // "## " with its space.
            const end = Math.min(n.to + 1, state.doc.lineAt(n.from).to);
            if (on(n.from)) out.push(mark("cm-md-mark").range(n.from, n.to));
            else out.push(hide.range(n.from, end));
            return;
          }
          case "StrongEmphasis":
            out.push(mark("cm-strong").range(n.from, n.to));
            return;
          case "Emphasis":
            out.push(mark("cm-em").range(n.from, n.to));
            return;
          case "Strikethrough":
            out.push(mark("cm-strike").range(n.from, n.to));
            return;
          case "InlineCode":
            out.push(mark("cm-inline-code").range(n.from, n.to));
            return;
          case "EmphasisMark":
          case "StrikethroughMark":
          case "CodeMark":
            if (n.node.parent?.name === "FencedCode") {
              out.push(mark("cm-md-mark").range(n.from, n.to));
            } else if (on(n.from)) {
              out.push(mark("cm-md-mark").range(n.from, n.to));
            } else if (n.to > n.from) {
              out.push(hide.range(n.from, n.to));
            }
            return;
          case "FencedCode": {
            const a = state.doc.lineAt(n.from).number;
            const b = state.doc.lineAt(n.to).number;
            for (let l = a; l <= b; l++)
              out.push(line("cm-codeblock").range(state.doc.line(l).from));
            return;
          }
          case "Blockquote": {
            const a = state.doc.lineAt(n.from).number;
            const b = state.doc.lineAt(n.to).number;
            for (let l = a; l <= b; l++)
              out.push(line("cm-quote").range(state.doc.line(l).from));
            return;
          }
          case "QuoteMark":
            if (!on(n.from)) {
              const end = Math.min(n.to + 1, state.doc.lineAt(n.from).to);
              out.push(hide.range(n.from, end));
            } else out.push(mark("cm-md-mark").range(n.from, n.to));
            return;
          case "HorizontalRule":
            if (!on(n.from))
              out.push(
                Decoration.replace({ widget: new RuleWidget() }).range(
                  n.from,
                  n.to,
                ),
              );
            return;
          case "Link": {
            // [text](url): the text as a link, the rest hidden.
            const text = state.doc.sliceString(n.from, n.to);
            const m = /^\[([^\]]*)\]\(([^)\s]*)[^)]*\)$/.exec(text);
            if (!m) return;
            const url = m[2];
            const textFrom = n.from + 1;
            const textTo = textFrom + m[1].length;
            out.push(
              mark("cm-url", { "data-url": url }).range(textFrom, textTo),
            );
            if (!on(n.from)) {
              out.push(hide.range(n.from, textFrom));
              out.push(hide.range(textTo, n.to));
            }
            return false;
          }
          case "ListMark": {
            const parent = n.node.parent; // ListItem
            const list = parent?.parent?.name;
            const after = state.doc.sliceString(n.to, n.to + 4);
            const task = /^ \[[ xX]\]/.test(after);
            if (task) {
              const checked = after[2] !== " ";
              const boxEnd = n.to + 4;
              const lineEnd = state.doc.lineAt(n.from).to;
              out.push(
                Decoration.replace({
                  widget: new CheckboxWidget(checked, n.to + 2),
                }).range(n.from, Math.min(boxEnd + 1, lineEnd)),
              );
              if (checked && boxEnd + 1 < lineEnd)
                out.push(mark("cm-task-done").range(boxEnd + 1, lineEnd));
              return;
            }
            if (list === "BulletList") {
              const sel = state.selection.main;
              const touching = sel.from <= n.to && sel.to >= n.from && focused;
              if (!touching)
                out.push(
                  Decoration.replace({ widget: new BulletWidget() }).range(
                    n.from,
                    n.to,
                  ),
                );
            } else out.push(mark("cm-list-num").range(n.from, n.to));
            return;
          }
          case "TaskMarker":
            return;
          default:
            return;
        }
      },
    });

    // [[links]]: not Markdown, so found by their brackets.
    const text = state.doc.sliceString(from, to);
    for (const m of text.matchAll(WIKILINK)) {
      const start = from + (m.index ?? 0);
      const end = start + m[0].length;
      const target = m[1].trim();
      const shown = m[2];
      const innerFrom = start + 2;
      const targetTo = innerFrom + m[1].length;
      if (on(start)) {
        out.push(mark("cm-md-mark").range(start, innerFrom));
        out.push(
          mark("cm-wikilink", { "data-link": target }).range(
            innerFrom,
            end - 2,
          ),
        );
        out.push(mark("cm-md-mark").range(end - 2, end));
      } else {
        out.push(hide.range(start, innerFrom));
        if (shown !== undefined) {
          out.push(hide.range(innerFrom, targetTo + 1));
          out.push(
            mark("cm-wikilink", { "data-link": target }).range(
              targetTo + 1,
              end - 2,
            ),
          );
        } else {
          out.push(
            mark("cm-wikilink", { "data-link": target }).range(
              innerFrom,
              end - 2,
            ),
          );
        }
        out.push(hide.range(end - 2, end));
      }
    }
  }
  return RangeSet.of(
    out.filter((r) => r.from <= r.to),
    true,
  );
}

export const livePreview = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = build(view, view.hasFocus);
    }
    update(u: ViewUpdate) {
      if (
        u.docChanged ||
        u.viewportChanged ||
        u.selectionSet ||
        u.focusChanged ||
        syntaxTree(u.startState) !== syntaxTree(u.state)
      )
        this.decorations = build(u.view, u.view.hasFocus);
    }
  },
  { decorations: (v) => v.decorations },
);

/** Clicks on a checkbox toggle it in the text; clicks on a link open it. */
export const previewClicks = (handlers: {
  onWikiLink: (target: string) => void;
  onUrl: (url: string) => void;
}) =>
  EditorView.domEventHandlers({
    mousedown: (e, view) => {
      const el = e.target as HTMLElement;
      if (
        el instanceof HTMLInputElement &&
        el.classList.contains("cm-task-box")
      ) {
        e.preventDefault();
        const pos = Number(el.dataset.pos);
        const ch = view.state.doc.sliceString(pos, pos + 1);
        view.dispatch({
          changes: { from: pos, to: pos + 1, insert: ch === " " ? "x" : " " },
        });
        return true;
      }
      const link = el.closest<HTMLElement>(".cm-wikilink");
      if (link?.dataset.link && e.button === 0) {
        e.preventDefault();
        handlers.onWikiLink(link.dataset.link);
        return true;
      }
      const url = el.closest<HTMLElement>(".cm-url");
      if (url?.dataset.url && e.button === 0 && (e.metaKey || !view.hasFocus)) {
        e.preventDefault();
        handlers.onUrl(url.dataset.url);
        return true;
      }
      return false;
    },
  });

export const previewTheme = EditorView.theme({
  "&": {
    color: "var(--color-text)",
    backgroundColor: "transparent",
    fontSize: "15px",
  },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": {
    fontFamily: "var(--font-ui)",
    lineHeight: "1.65",
    overflow: "visible",
  },
  ".cm-content": { padding: "0 0 40vh", caretColor: "var(--color-text)" },
  ".cm-line": { padding: "0" },
  ".cm-cursor": { borderLeftColor: "var(--color-text)" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection":
    {
      backgroundColor:
        "color-mix(in srgb, var(--color-logo-primary) 30%, transparent) !important",
    },
  ".cm-h": { fontWeight: "650", fontFamily: "var(--font-display)" },
  ".cm-h1": { fontSize: "1.75em", lineHeight: "1.3", paddingTop: "0.4em" },
  ".cm-h2": { fontSize: "1.3em", lineHeight: "1.4", paddingTop: "0.5em" },
  ".cm-h3": { fontSize: "1.12em", paddingTop: "0.4em" },
  ".cm-h4, .cm-h5, .cm-h6": { fontSize: "1em" },
  ".cm-md-mark": { color: "var(--color-ink-3)" },
  ".cm-strong": { fontWeight: "650" },
  ".cm-em": { fontStyle: "italic" },
  ".cm-strike, .cm-task-done": {
    textDecoration: "line-through",
    color: "var(--color-ink-3)",
  },
  ".cm-inline-code": {
    fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace",
    fontSize: "0.9em",
    background: "var(--color-wash)",
    borderRadius: "4px",
    padding: "1px 3px",
  },
  ".cm-codeblock": {
    fontFamily: "ui-monospace, SFMono-Regular, Menlo, monospace",
    fontSize: "0.88em",
    background: "var(--color-wash)",
    padding: "0 8px !important",
  },
  ".cm-quote": {
    borderLeft: "3px solid var(--color-line-strong)",
    paddingLeft: "12px !important",
    color: "var(--color-ink-2)",
  },
  ".cm-wikilink, .cm-url": {
    color: "var(--color-accent-ink)",
    textDecoration: "underline",
    textDecorationColor:
      "color-mix(in srgb, var(--color-accent-ink) 45%, transparent)",
    textUnderlineOffset: "3px",
    cursor: "pointer",
  },
  ".cm-bullet": {
    display: "inline-block",
    width: "1em",
    color: "var(--color-ink-2)",
  },
  ".cm-list-num": { color: "var(--color-ink-2)" },
  ".cm-task-box": {
    margin: "0 7px 0 1px",
    verticalAlign: "-2px",
    width: "14px",
    height: "14px",
    cursor: "pointer",
    accentColor: "var(--color-logo-primary)",
  },
  ".cm-rule": {
    display: "inline-block",
    width: "100%",
    borderTop: "1px solid var(--color-line-strong)",
    verticalAlign: "middle",
  },
  ".cm-placeholder": { color: "var(--color-ink-3)" },
});
