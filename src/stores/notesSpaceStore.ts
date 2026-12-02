/** The notes space ("Notizen ⇧⌘N", design Notizraum A, Robin 2026-12-02):
 * a folder of Markdown files in the same window. The files are the truth
 * (`notes_space.rs`); this holds what the window shows: whether the space
 * is open, the tree, which folders are open and which note. */
import { create } from "zustand";
import { listen } from "@tauri-apps/api/event";
import { commands, type Changes, type Entry } from "@/bindings";

const CURRENT_KEY = "sokki.notesSpace.current";
const EXPANDED_KEY = "sokki.notesSpace.expanded";

const remember = (key: string, value: unknown) => {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Not remembered; the space opens at the top next time.
  }
};
const recall = <T>(key: string, fallback: T): T => {
  try {
    const v = localStorage.getItem(key);
    return v ? (JSON.parse(v) as T) : fallback;
  } catch {
    return fallback;
  }
};

/** The folder a path sits in (`""`: the top). */
export const parentOf = (path: string) =>
  path.includes("/") ? path.slice(0, path.lastIndexOf("/")) : "";
/** A note's name without `.md`, a folder's name. */
export const nameOf = (path: string) =>
  path.slice(path.lastIndexOf("/") + 1).replace(/\.md$/i, "");

/** `path` after its folder or itself moved from `from` to `to`. */
const moved = (path: string, from: string, to: string) =>
  path === from
    ? to
    : path.startsWith(`${from}/`)
      ? to + path.slice(from.length)
      : path;

interface NotesSpaceState {
  /** The space shows instead of Sokki's sidebar, list and bar. */
  open: boolean;
  setOpen: (open: boolean) => void;
  toggle: () => void;
  /** The folder's name and path, once loaded. */
  root: string | null;
  rootName: string;
  error: string | null;
  loaded: boolean;
  entries: Entry[];
  expanded: string[];
  current: string | null;
  /** The quick switcher (⌘K inside the space). */
  switcher: boolean;
  setSwitcher: (on: boolean) => void;
  /** Bumped when the open note changed on disk outside Sokki. */
  diskVersion: number;
  /** A note just made: its title is selected for typing a name. */
  fresh: string | null;

  load: () => Promise<void>;
  refresh: () => Promise<void>;
  setRoot: (path: string) => Promise<void>;
  /** Opens a note; `line` (1-based): where the cursor goes, from ⌘K. */
  openNote: (path: string, line?: number) => void;
  /** The line a ⌘K text hit asked for, until the editor took it. */
  jumpLine: number | null;
  /** Counts notes opened: the editor stays the same across a rename or
   * move of its note and starts fresh only for another note. */
  opened: number;
  toggleFolder: (path: string, open?: boolean) => void;
  /** A new note named `name` (the next free variant) in `folder`, else
   * in the open note's folder. */
  newNote: (name: string, folder?: string) => Promise<string | null>;
  newFolder: (parent: string, name: string) => Promise<string | null>;
  rename: (path: string, name: string) => Promise<string | null>;
  move: (path: string, folder: string) => Promise<string | null>;
  remove: (path: string) => Promise<string | null>;
  onChanged: (c: Changes) => void;
  /** Saves what the editor holds now; set by the open editor. Renames,
   * moves and deletes wait for it, so no typing lands on an old path. */
  flush: (() => Promise<void>) | null;
  /** Paths that follow a rename or move: the open note, the open folders. */
  onMoved: (from: string, to: string) => void;
}

export const useNotesSpace = create<NotesSpaceState>()((set, get) => ({
  open: false,
  setOpen: (open) => {
    set({ open });
    if (open && !get().loaded) void get().load();
  },
  toggle: () => get().setOpen(!get().open),
  root: null,
  rootName: "",
  error: null,
  loaded: false,
  entries: [],
  expanded: recall<string[]>(EXPANDED_KEY, []),
  current: recall<string | null>(CURRENT_KEY, null),
  switcher: false,
  setSwitcher: (switcher) => set({ switcher }),
  diskVersion: 0,
  fresh: null,

  load: async () => {
    const r = await commands.notesSpaceOpen();
    if (r.status !== "ok") {
      set({ error: r.error, loaded: true });
      return;
    }
    const { root, name, entries } = r.data;
    const current = get().current;
    set({
      root,
      rootName: name,
      entries,
      error: null,
      loaded: true,
      current:
        current && entries.some((e) => e.path === current) ? current : null,
    });
  },

  refresh: async () => {
    const r = await commands.notesSpaceList();
    if (r.status === "ok") set({ entries: r.data });
  },

  setRoot: async (path) => {
    const r = await commands.notesSpaceSetRoot(path);
    if (r.status !== "ok") {
      set({ error: r.error });
      return;
    }
    remember(CURRENT_KEY, null);
    remember(EXPANDED_KEY, []);
    set({
      root: r.data.root,
      rootName: r.data.name,
      entries: r.data.entries,
      current: null,
      expanded: [],
      error: null,
    });
  },

  jumpLine: null,
  opened: 0,
  openNote: (path, line) => {
    // Its folders open, so the tree shows where it is.
    const parts = path.split("/").slice(0, -1);
    const need = parts.map((_, i) => parts.slice(0, i + 1).join("/"));
    const expanded = [...new Set([...get().expanded, ...need])];
    remember(CURRENT_KEY, path);
    remember(EXPANDED_KEY, expanded);
    set({
      current: path,
      expanded,
      switcher: false,
      jumpLine: line ?? null,
      opened: path === get().current ? get().opened : get().opened + 1,
    });
  },

  toggleFolder: (path, open) => {
    const was = get().expanded.includes(path);
    const want = open ?? !was;
    const expanded = want
      ? [...new Set([...get().expanded, path])]
      : get().expanded.filter((p) => p !== path);
    remember(EXPANDED_KEY, expanded);
    set({ expanded });
  },

  newNote: async (name, folder) => {
    const where = folder ?? parentOf(get().current ?? "");
    const r = await commands.notesSpaceCreateNote(where, name);
    if (r.status !== "ok") return null;
    await get().refresh();
    get().openNote(r.data);
    set({ fresh: r.data });
    return r.data;
  },

  newFolder: async (parent, name) => {
    const r = await commands.notesSpaceCreateFolder(parent, name);
    if (r.status !== "ok") return null;
    if (parent) get().toggleFolder(parent, true);
    await get().refresh();
    return r.data;
  },

  flush: null,

  rename: async (path, name) => {
    await get().flush?.();
    const r = await commands.notesSpaceRename(path, name);
    if (r.status !== "ok") return r.error;
    get().onMoved(path, r.data);
    await get().refresh();
    return null;
  },

  move: async (path, folder) => {
    await get().flush?.();
    const r = await commands.notesSpaceMove(path, folder);
    if (r.status !== "ok") return r.error;
    get().onMoved(path, r.data);
    if (folder) get().toggleFolder(folder, true);
    await get().refresh();
    return null;
  },

  remove: async (path) => {
    await get().flush?.();
    const r = await commands.notesSpaceDelete(path);
    if (r.status !== "ok") return r.error;
    const cur = get().current;
    if (cur && (cur === path || cur.startsWith(`${path}/`))) {
      remember(CURRENT_KEY, null);
      set({ current: null });
    }
    await get().refresh();
    return null;
  },

  onChanged: (c) => {
    void get().refresh();
    const cur = get().current;
    if (!cur) return;
    if (c.removed.includes(cur) && !c.added.includes(cur)) {
      // Renamed outside Sokki: the note with the same text is gone from
      // here; the tree shows where it went.
      set({ current: null });
      return;
    }
    if (c.changed.includes(cur) || c.added.includes(cur))
      set({ diskVersion: get().diskVersion + 1 });
  },

  onMoved: (from, to) => {
    const expanded = get().expanded.map((p) => moved(p, from, to));
    const cur = get().current;
    const current = cur ? moved(cur, from, to) : null;
    remember(EXPANDED_KEY, expanded);
    remember(CURRENT_KEY, current);
    set({ expanded, current });
  },
}));

/** Edits made outside Sokki (Obsidian, an editor, Git) show at once. */
export const watchNotesSpace = () => {
  const off = listen<Changes>("notes-space-changed", (e) =>
    useNotesSpace.getState().onChanged(e.payload),
  );
  return () => {
    void off.then((f) => f());
  };
};
