/** The notes space (design "Notizraum A · Reinschlüpfen", Robin 2026-12-02):
 * Sokki's window turns into a folder tree and a note, nothing else. No
 * recording hint here ("wir haben ja die Pille"). Back: "‹ Sokki", Esc, ⇧⌘N. */
import React, {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import {
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  File,
  Folder,
  FolderOpen,
  FolderPlus,
  Search,
  SquarePen,
} from "lucide-react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { commands, type Entry } from "@/bindings";
import { Kbd } from "@/components/ui/Kbd";
import { SokkiMark } from "@/components/icons/SokkiLogo";
import { useOsType } from "@/hooks/useOsType";
import { usePressAway } from "@/hooks/usePressAway";
import { notify } from "@/stores/noticeStore";
import { nameOf, parentOf, useNotesSpace } from "@/stores/notesSpaceStore";
import { MarkdownEditor, type SaveState } from "./MarkdownEditor";
import { QuickSwitcher } from "./QuickSwitcher";

const iconBtn =
  "size-7 flex items-center justify-center rounded-md text-ink-2 hover:bg-wash hover:text-text cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary";

/** Notes in a folder and below it, for the count on a closed folder. */
const countNotes = (entries: Entry[]) => {
  const n = new Map<string, number>();
  for (const e of entries) {
    if (e.dir) continue;
    let p = parentOf(e.path);
    while (p) {
      n.set(p, (n.get(p) ?? 0) + 1);
      p = parentOf(p);
    }
  }
  return n;
};

type Menu = { path: string | null; dir: boolean; x: number; y: number };

const ContextMenu: React.FC<{
  menu: Menu;
  onClose: () => void;
  onRename: (path: string) => void;
  onNewFolder: (parent: string) => void;
}> = ({ menu, onClose, onRename, onNewFolder }) => {
  const { t } = useTranslation();
  const ref = useRef<HTMLDivElement>(null);
  const newNote = useNotesSpace((s) => s.newNote);
  const remove = useNotesSpace((s) => s.remove);
  const [pos, setPos] = useState({ left: menu.x, top: menu.y });
  usePressAway(true, ref, onClose);
  useEffect(() => {
    const el = ref.current;
    if (el) {
      const r = el.getBoundingClientRect();
      setPos({
        left: Math.max(4, Math.min(menu.x, window.innerWidth - r.width - 4)),
        top: Math.max(4, Math.min(menu.y, window.innerHeight - r.height - 4)),
      });
      el.querySelector<HTMLElement>("[role=menuitem]")?.focus();
    }
    const close = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", close, true);
    return () => window.removeEventListener("keydown", close, true);
  }, [menu, onClose]);
  const folder =
    menu.path === null ? "" : menu.dir ? menu.path : parentOf(menu.path);
  const item = (label: string, act: () => void, danger = false) => (
    <button
      type="button"
      role="menuitem"
      onClick={() => {
        onClose();
        act();
      }}
      className={`flex w-full items-center rounded-lg px-2 py-1.5 text-[13px] text-start cursor-pointer hover:bg-wash focus:outline-none focus-visible:bg-wash ${danger ? "text-error" : ""}`}
    >
      {label}
    </button>
  );
  return (
    <div
      ref={ref}
      role="menu"
      aria-label={t("notesSpace.menu")}
      onContextMenu={(e) => e.preventDefault()}
      className="fixed z-50 w-52 rounded-xl border border-line bg-background p-1 shadow-lg"
      style={pos}
    >
      {item(
        t("notesSpace.newNote"),
        () => void newNote(t("notesSpace.untitled"), folder),
      )}
      {item(t("notesSpace.newFolder"), () => onNewFolder(folder))}
      {menu.path !== null && (
        <>
          <div className="my-1 h-px bg-line" />
          {item(t("notesSpace.rename"), () => onRename(menu.path!))}
          {item(
            t("notesSpace.reveal"),
            () => void commands.notesSpaceReveal(menu.path!),
          )}
          <div className="my-1 h-px bg-line" />
          {item(
            t("notesSpace.delete"),
            () =>
              void remove(menu.path!).then((err) => {
                if (err)
                  notify({ title: t("notesSpace.deleteFailed"), detail: err });
              }),
            true,
          )}
        </>
      )}
      {menu.path === null && (
        <>
          <div className="my-1 h-px bg-line" />
          {item(
            t("notesSpace.reveal"),
            () => void commands.notesSpaceReveal(""),
          )}
        </>
      )}
    </div>
  );
};

/** A name typed in place: a new folder, or a rename. */
const NameField: React.FC<{
  initial: string;
  onDone: (name: string | null) => void;
  depth: number;
}> = ({ initial, onDone, depth }) => {
  const ref = useRef<HTMLInputElement>(null);
  const done = useRef(false);
  useEffect(() => {
    ref.current?.focus();
    ref.current?.select();
  }, []);
  const finish = (v: string | null) => {
    if (done.current) return;
    done.current = true;
    onDone(v);
  };
  return (
    <div
      className="flex items-center h-7 pe-2"
      style={{ paddingInlineStart: 8 + depth * 14 + 18 }}
    >
      <input
        ref={ref}
        defaultValue={initial}
        aria-label="name"
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === "Enter") finish(e.currentTarget.value.trim() || null);
          if (e.key === "Escape") finish(null);
        }}
        onBlur={(e) => finish(e.currentTarget.value.trim() || null)}
        className="w-full h-6 rounded-md border border-logo-primary bg-background px-1.5 text-[13px] text-text focus:outline-none select-text"
      />
    </div>
  );
};

export const NotesSpace: React.FC = () => {
  const { t } = useTranslation();
  const mac = useOsType() === "macos";
  const s = useNotesSpace();
  const [menu, setMenu] = useState<Menu | null>(null);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [creating, setCreating] = useState<string | null>(null);
  const [stats, setStats] = useState<{ words: number; state: SaveState }>({
    words: 0,
    state: "saved",
  });
  const [drag, setDrag] = useState<{
    path: string;
    over: string | null;
  } | null>(null);
  const closeMenu = useCallback(() => setMenu(null), []);

  const counts = useMemo(() => countNotes(s.entries), [s.entries]);
  const visible = useMemo(
    () =>
      s.entries.filter((e) => {
        let p = parentOf(e.path);
        while (p) {
          if (!s.expanded.includes(p)) return false;
          p = parentOf(p);
        }
        return true;
      }),
    [s.entries, s.expanded],
  );

  // Keys inside the space: Esc back, ⌘K switcher, ⌘N new note.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = mac ? e.metaKey : e.ctrlKey;
      if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        e.stopImmediatePropagation();
        s.setSwitcher(true);
      } else if (
        mod &&
        !e.shiftKey &&
        !e.altKey &&
        e.key.toLowerCase() === "n"
      ) {
        e.preventDefault();
        e.stopImmediatePropagation();
        void s.newNote(t("notesSpace.untitled"));
      } else if (e.key === "Escape" && !useNotesSpace.getState().switcher) {
        const el = document.activeElement;
        if (el instanceof HTMLInputElement) return;
        e.preventDefault();
        s.setOpen(false);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [mac, t]);

  // Dragging a row onto a folder moves it there (the top: empty space in
  // the tree). Pointer events, so it also works where the webview keeps
  // HTML drag and drop for files.
  const justDragged = useRef(false);
  const startDrag = (path: string, x0: number, y0: number) => {
    let dragging = false;
    let over: string | null = null;
    const move = (e: PointerEvent) => {
      if (!dragging) {
        if (Math.hypot(e.clientX - x0, e.clientY - y0) < 5) return;
        dragging = true;
      }
      const el = document.elementFromPoint(e.clientX, e.clientY);
      const row = el?.closest<HTMLElement>("[data-drop]");
      over = row ? (row.dataset.drop ?? null) : null;
      setDrag({ path, over });
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      if (!dragging) return;
      justDragged.current = true;
      window.setTimeout(() => (justDragged.current = false), 0);
      setDrag(null);
      if (
        over !== null &&
        over !== parentOf(path) &&
        over !== path &&
        !over.startsWith(`${path}/`)
      ) {
        void s.move(path, over).then((err) => {
          if (err) notify({ title: t("notesSpace.moveFailed"), detail: err });
        });
      }
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const chooseFolder = async () => {
    const dir = await openDialog({ directory: true, multiple: false });
    if (typeof dir === "string") await s.setRoot(dir);
  };

  const onWikiLink = async (target: string) => {
    const from = s.current ?? "";
    const r = await commands.notesSpaceResolveLink(target, from);
    if (r.status === "ok" && r.data) {
      s.openNote(r.data);
      return;
    }
    // Like Obsidian: a link to a note that doesn't exist yet makes it, next
    // to the note it is in.
    const name = target.split("#")[0].split("/").pop() ?? target;
    const made = await commands.notesSpaceCreateNote(parentOf(from), name);
    if (made.status === "ok") {
      await s.refresh();
      s.openNote(made.data);
    }
  };

  const crumbs = s.current ? s.current.replace(/\.md$/i, "").split("/") : [];

  return (
    <div
      data-testid="notes-space"
      className="notes-space-in flex-1 min-w-0 flex h-full"
    >
      {/* The tree */}
      <nav
        aria-label={t("notesSpace.tree")}
        className="w-64 shrink-0 flex flex-col h-full border-e border-line"
        style={{ background: "var(--vb-sidebar)" }}
      >
        <div className="h-[52px] shrink-0 flex items-center gap-1 ps-3 pe-2">
          <button
            type="button"
            onClick={() => s.setOpen(false)}
            title={t("notesSpace.backHint")}
            aria-label={t("notesSpace.backLabel")}
            className="h-7 inline-flex items-center gap-1 rounded-lg ps-1 pe-2 text-[13px] text-ink-2 bg-wash hover:text-text cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
          >
            <ChevronLeft width={14} height={14} />
            <SokkiMark className="h-3.5 w-auto" />
            <span>{t("notesSpace.back")}</span>
          </button>
          <div className="flex-1" />
          <button
            type="button"
            className={iconBtn}
            onClick={() => s.setSwitcher(true)}
            title={`${t("notesSpace.search")} (${mac ? "⌘K" : "Ctrl+K"})`}
            aria-label={t("notesSpace.search")}
          >
            <Search width={15} height={15} />
          </button>
          <button
            type="button"
            className={iconBtn}
            onClick={() => setCreating(s.current ? parentOf(s.current) : "")}
            title={t("notesSpace.newFolder")}
            aria-label={t("notesSpace.newFolder")}
          >
            <FolderPlus width={15} height={15} />
          </button>
          <button
            type="button"
            className={iconBtn}
            onClick={() => void s.newNote(t("notesSpace.untitled"))}
            title={`${t("notesSpace.newNote")} (${mac ? "⌘N" : "Ctrl+N"})`}
            aria-label={t("notesSpace.newNote")}
          >
            <SquarePen width={15} height={15} />
          </button>
        </div>
        <div
          role="tree"
          aria-label={s.rootName}
          data-drop=""
          className={`flex-1 min-h-0 overflow-y-auto px-2 pb-3 ${drag?.over === "" ? "bg-logo-primary/10" : ""}`}
          onContextMenu={(e) => {
            if (e.target !== e.currentTarget) return;
            e.preventDefault();
            setMenu({ path: null, dir: true, x: e.clientX, y: e.clientY });
          }}
        >
          {creating === "" && (
            <NameField
              initial={t("notesSpace.newFolderName")}
              depth={0}
              onDone={(name) => {
                setCreating(null);
                if (name) void s.newFolder("", name);
              }}
            />
          )}
          {s.loaded && s.entries.length === 0 && !creating && (
            <p className="px-2 py-3 text-[13px] text-ink-3">
              {t("notesSpace.empty")}
            </p>
          )}
          {visible.map((e) => {
            const depth = e.path.split("/").length - 1;
            const open = e.dir && s.expanded.includes(e.path);
            const on = !e.dir && s.current === e.path;
            const dropping = e.dir && drag?.over === e.path;
            if (renaming === e.path)
              return (
                <NameField
                  key={e.path}
                  initial={nameOf(e.path)}
                  depth={depth}
                  onDone={(name) => {
                    setRenaming(null);
                    if (name && name !== nameOf(e.path))
                      void s.rename(e.path, name).then((err) => {
                        if (err)
                          notify({
                            title: t("notesSpace.renameFailed"),
                            detail: err,
                          });
                      });
                  }}
                />
              );
            return (
              <React.Fragment key={e.path}>
                <div
                  role="treeitem"
                  aria-selected={on}
                  aria-expanded={e.dir ? open : undefined}
                  data-path={e.path}
                  data-drop={e.dir ? e.path : undefined}
                  tabIndex={0}
                  onPointerDown={(ev) => {
                    if (ev.button === 0)
                      startDrag(e.path, ev.clientX, ev.clientY);
                  }}
                  onClick={() => {
                    if (justDragged.current) return;
                    if (e.dir) s.toggleFolder(e.path);
                    else s.openNote(e.path);
                  }}
                  onDoubleClick={() => setRenaming(e.path)}
                  onKeyDown={(ev) => {
                    if (ev.key === "Enter") {
                      ev.preventDefault();
                      if (e.dir) s.toggleFolder(e.path);
                      else s.openNote(e.path);
                    }
                  }}
                  onContextMenu={(ev) => {
                    ev.preventDefault();
                    setMenu({
                      path: e.path,
                      dir: e.dir,
                      x: ev.clientX,
                      y: ev.clientY,
                    });
                  }}
                  className={`group flex items-center gap-1.5 h-7 pe-2 rounded-md text-[13px] cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary ${
                    dropping
                      ? "bg-logo-primary/15 outline outline-1 outline-logo-primary text-text"
                      : on
                        ? "bg-line text-text font-medium"
                        : "text-ink-2 hover:bg-wash hover:text-text"
                  } ${drag?.path === e.path ? "opacity-50" : ""}`}
                  style={{ paddingInlineStart: 8 + depth * 14 }}
                >
                  {e.dir ? (
                    <>
                      {open ? (
                        <ChevronDown
                          width={13}
                          height={13}
                          className="shrink-0 text-ink-3"
                        />
                      ) : (
                        <ChevronRight
                          width={13}
                          height={13}
                          className="shrink-0 text-ink-3"
                        />
                      )}
                      {open ? (
                        <FolderOpen
                          width={14}
                          height={14}
                          className="shrink-0"
                        />
                      ) : (
                        <Folder width={14} height={14} className="shrink-0" />
                      )}
                    </>
                  ) : (
                    <>
                      <span className="w-[13px] shrink-0" />
                      <File width={14} height={14} className="shrink-0" />
                    </>
                  )}
                  <span className="truncate">{nameOf(e.path)}</span>
                  {e.dir && !open && (counts.get(e.path) ?? 0) > 0 && (
                    <span className="ms-auto text-[11px] text-ink-3 tabular-nums">
                      {counts.get(e.path)}
                    </span>
                  )}
                </div>
                {creating === e.path && e.dir && (
                  <NameField
                    initial={t("notesSpace.newFolderName")}
                    depth={depth + 1}
                    onDone={(name) => {
                      setCreating(null);
                      if (name) void s.newFolder(e.path, name);
                    }}
                  />
                )}
              </React.Fragment>
            );
          })}
        </div>
        <button
          type="button"
          onClick={() => void chooseFolder()}
          title={s.root ?? ""}
          className="shrink-0 mx-2 mb-2 h-8 flex items-center gap-2 rounded-lg px-2 text-[12px] text-ink-3 hover:bg-wash hover:text-text cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
        >
          <Folder width={13} height={13} className="shrink-0" />
          <span className="truncate">{s.rootName}</span>
          <span className="ms-auto shrink-0">
            {t("notesSpace.chooseFolder")}
          </span>
        </button>
      </nav>

      {/* The note */}
      <main className="flex-1 min-w-0 flex flex-col h-full bg-background">
        <div className="h-[52px] shrink-0 flex items-center gap-1 px-4 text-[12.5px] text-ink-3">
          <div
            className="flex items-center gap-1 min-w-0"
            aria-label={t("notesSpace.path")}
          >
            {crumbs.map((c, i) => (
              <React.Fragment key={i}>
                {i > 0 && (
                  <ChevronRight width={11} height={11} className="shrink-0" />
                )}
                <span
                  className={`truncate ${i === crumbs.length - 1 ? "text-ink-2" : ""}`}
                >
                  {c}
                </span>
              </React.Fragment>
            ))}
          </div>
          <div className="flex-1" />
          <button
            type="button"
            onClick={() => s.setSwitcher(true)}
            aria-label={t("notesSpace.search")}
            className="h-7 inline-flex items-center gap-1.5 rounded-lg px-1.5 text-ink-3 hover:bg-wash hover:text-text cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
          >
            <Kbd>{mac ? "⌘K" : "Ctrl+K"}</Kbd>
          </button>
        </div>
        {s.error && (
          <p role="alert" className="px-8 py-4 text-[13px] text-error">
            {t("notesSpace.openFailed", { error: s.error })}
          </p>
        )}
        {s.current ? (
          <div className="flex-1 min-h-0 overflow-y-auto">
            <div className="mx-auto max-w-[680px] px-10 pt-6">
              <InlineTitle key={`title:${s.opened}`} path={s.current} />
              <MarkdownEditor
                key={`note:${s.opened}`}
                path={s.current}
                diskVersion={s.diskVersion}
                line={s.jumpLine}
                onLineTaken={() => useNotesSpace.setState({ jumpLine: null })}
                placeholderText={t("notesSpace.placeholder")}
                read={async (p) => {
                  const r = await commands.notesSpaceRead(p);
                  return r.status === "ok" ? r.data : null;
                }}
                write={async (p, text) => {
                  const r = await commands.notesSpaceWrite(p, text);
                  if (r.status !== "ok") console.error(r.error);
                  return r.status === "ok";
                }}
                onWikiLink={(target) => void onWikiLink(target)}
                onUrl={(url) => void openUrl(url)}
                onStats={(words, state) => setStats({ words, state })}
              />
            </div>
          </div>
        ) : (
          <div className="flex-1 flex flex-col items-center justify-center gap-3 text-[13px] text-ink-3">
            <p>{t("notesSpace.nothingOpen")}</p>
            <button
              type="button"
              onClick={() => void s.newNote(t("notesSpace.untitled"))}
              className="h-7 inline-flex items-center gap-2 rounded-[10px] px-3 text-[13px] font-medium bg-background-ui text-white hover:bg-background-ui-hover cursor-pointer focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
            >
              {t("notesSpace.newNote")}
              <Kbd onFill>{mac ? "⌘N" : "Ctrl+N"}</Kbd>
            </button>
          </div>
        )}
        {s.current && (
          <div
            className="h-8 shrink-0 flex items-center justify-end px-4 text-[11.5px] text-ink-3 tabular-nums"
            aria-live="polite"
          >
            {t("notesSpace.words", { count: stats.words })} ·{" "}
            {t(`notesSpace.save.${stats.state}`)}
          </div>
        )}
      </main>

      {menu && (
        <ContextMenu
          menu={menu}
          onClose={closeMenu}
          onRename={setRenaming}
          onNewFolder={(parent) => {
            if (parent) s.toggleFolder(parent, true);
            setCreating(parent);
          }}
        />
      )}
      {s.switcher && <QuickSwitcher />}
    </div>
  );
};

/** The note's name above its text, like Obsidian's inline title. Typing a
 * new one renames the file. A new note starts here, its name selected. */
const InlineTitle: React.FC<{ path: string }> = ({ path }) => {
  const { t } = useTranslation();
  const fresh = useNotesSpace((s) => s.fresh);
  const rename = useNotesSpace((s) => s.rename);
  const ref = useRef<HTMLInputElement>(null);
  // Renamed from the tree or outside: the title follows.
  useEffect(() => {
    const el = ref.current;
    if (el && document.activeElement !== el) el.value = nameOf(path);
  }, [path]);
  useEffect(() => {
    if (fresh === path && ref.current) {
      ref.current.focus();
      ref.current.select();
      useNotesSpace.setState({ fresh: null });
    }
  }, [fresh, path]);
  const commit = (v: string) => {
    const name = v.trim();
    if (!name || name === nameOf(path)) {
      if (ref.current) ref.current.value = nameOf(path);
      return;
    }
    void rename(path, name).then((err) => {
      if (err) {
        notify({ title: t("notesSpace.renameFailed"), detail: err });
        if (ref.current) ref.current.value = nameOf(path);
      }
    });
  };
  return (
    <input
      ref={ref}
      defaultValue={nameOf(path)}
      aria-label={t("notesSpace.title")}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          commit(e.currentTarget.value);
          // On to the text.
          document
            .querySelector<HTMLElement>(".notes-editor .cm-content")
            ?.focus();
        }
        if (e.key === "Escape") {
          e.currentTarget.value = nameOf(path);
          e.currentTarget.blur();
        }
      }}
      onBlur={(e) => commit(e.currentTarget.value)}
      className="w-full bg-transparent font-display text-[28px] font-[650] leading-tight text-text pb-3 focus:outline-none select-text"
    />
  );
};
