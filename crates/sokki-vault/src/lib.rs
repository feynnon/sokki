//! Sokki's notes space: a normal folder of Markdown files, read and written
//! in place ("file over app", `docs/research/replace-obsidian-2026-12.md`).
//!
//! - The folder is the only truth. Every note stays a plain `.md` file in a
//!   normal folder, so Obsidian, an editor, Git or an agent can work on the
//!   same folder at the same time.
//! - [`Index`] is derived from the files and kept in memory; building it
//!   again gives the same result.
//! - [`Watcher`] polls the folder and reports what changed outside Sokki.
//!
//! Paths in this crate's API are relative to the folder's root, with `/`
//! between parts (`Projekte/Gartenhaus/Planung.md`). Hidden entries (a name
//! starting with `.`, like `.obsidian`, `.git`, `.trash`) are never listed.

mod files;
mod index;
mod links;
mod watch;

pub use files::{
    create_folder, create_note, delete, list, move_entry, read, rename, resolve, write, Entry,
    TRASH_DIR,
};
pub use index::{Hit, HitKind, Index};
pub use links::{link_targets, resolve_link, LinkTarget};
pub use watch::{scan, Changes, Snapshot, Watcher};

/// The file extension of a note.
pub const NOTE_EXT: &str = "md";
