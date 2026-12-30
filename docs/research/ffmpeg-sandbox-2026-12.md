# ffmpeg for `sokki transcribe`: file protocol only, sandboxed (28 Dec 2026)

**Task:** `sokki transcribe FILE` hands any file to the system's ffmpeg,
which guesses the format from the content, may open any protocol and runs
with all of the user's rights. Limit what ffmpeg can do with a file from
anywhere, on macOS, Linux and Windows, without breaking everyday audio and
video files. No known flaw in ffmpeg 9.0.2 prompted this; it limits the
damage if one turns up.

**Code:** `crates/sokki/src/ffmpeg.rs` (used by `mac.rs` and `local.rs`).

## What ffmpeg does with an unguarded file (ffmpeg 9.0.2, macOS 26.7)

| Input                                                                           | Plain `ffmpeg -i`                  | Result                              |
| ------------------------------------------------------------------------------- | ---------------------------------- | ----------------------------------- |
| A concat list (`ffconcat version 1.0` + `file 'other.wav'`) named `message.m4a` | detected by content, not extension | **reads the file next to it**, rc 0 |
| The same list with an absolute path or a URL                                    | `safe` mode                        | refused ("Unsafe file name")        |
| HLS playlist (`.m3u8`) pointing at `http://`                                    | hls only allows `file,crypto,data` | refused                             |
| HLS playlist named `.mp3`                                                       | "non standard extension"           | refused                             |

So `-protocol_whitelist file,pipe` alone does **not** stop the first case:
the list reads a sibling through the file protocol. That needs the format
allowlist or the sandbox.

## What Sokki does now

1. **Every platform:** `-protocol_whitelist file -format_whitelist <FORMATS>
   -i file:<abs path>`. `FORMATS`: mov, mp3, ogg, wav, matroska, flac, aac,
   aiff, caf, amr, w64, asf, avi, mpegts, mpeg, flv, dv, mxf, rm, wv, ape,
   mpc, mpc8, au, ac3, eac3, dts, truehd, tta, dsf, xwma, qcp, loas, nut.
   Left out: formats that open other files or URLs (concat, hls, dash,
   image2, …) and non-files (lavfi, devices). A refused format ("Format not
   on whitelist") gets a message naming the accepted ones; a refused
   protocol one saying the file points at other files or addresses.
   - Reviews of 29 Dec added mpegts, mpeg, flv, wv, ape, au, ac3, eac3, dts,
     tta, dsf, then dv, mxf, rm, mpc, truehd, xwma, qcp, loas, nut: camera
     `.mts`, OBS `.flv`, `.mpg` and old phone memos worked with 0.2.177, and
     none of these demuxers opens another file. `pipe` dropped (the input is
     always `file:`).
2. **macOS:** ffmpeg runs under `/usr/bin/sandbox-exec -p <profile> -D …`
   (Seatbelt). `deny default` + `system.sb`; reads ffmpeg (the path found on
   PATH and the file it leads to), `/opt/homebrew`, `/usr/local`,
   `/opt/local`, `/nix/store`, `/usr/lib`, `/System`, `/Library/Apple`, the
   dyld cache and the input; reads/writes only its temporary output folder
   (emptied first, `-y`); `deny network*`; exec only of ffmpeg, run by the
   path it was found at (argv[0] stays). Paths go in as `-D` parameters,
   never into the profile text.
   - Library prefixes: `lib`, `lib64`, `libexec`, `Frameworks` and
     `share/ffmpeg` beside the `bin` folder of both ffmpeg paths, unless the
     prefix is `/`, the home folder or a folder right inside it (`~/.local`,
     `~/bin`'s `~`, `~/miniconda3`): those hold the person's own data
     (`~/.local/share` has keyrings and Sokki's own data).
   - Overhead: a `-version` run in the sandbox first, ~35 ms (0.03–0.04 s,
     three runs), then the conversion (~25 ms sandbox cost).
   - `sandbox-exec` is still in macOS 26.7.3 (`/usr/bin/sandbox-exec`, dated
     Nov 2026) though its man page calls it deprecated since 10.x. Others
     relying on it the same way: OpenAI's Codex CLI runs commands under
     `/usr/bin/sandbox-exec -p <generated profile>` ([inside the Codex
     sandbox](https://openai.com/index/inside-the-codex-sandbox/),
     [Codex sandboxing](https://www.mintlify.com/openai/codex/architecture/sandboxing));
     Trail of Bits publishes a Seatbelt sandboxer
     ([seatbelt-sandboxer](https://trailofbits.com/skills/seatbelt-sandboxer/)).
     If it ever goes, the next step would be calling
     `sandbox_init_with_parameters` (libsystem_sandbox, what Chromium uses)
     in a small helper.
3. **Linux:** Landlock through its three syscalls (`libc`, already a
   dependency; no `bwrap`, which isn't installed everywhere). The ruleset is
   built before the fork; the child adds its own `/proc/self` (opened in
   the parent it would name the parent), sets `no_new_privs` and calls
   `landlock_restrict_self`. Read and execute `/usr`, `/lib*`, `/bin`,
   `/etc`, `/opt`, `/nix/store`, `/gnu/store`, ffmpeg itself and the same
   prefix folders as on macOS; read the input, `/proc/self`,
   `/sys/devices/system`, `/dev/urandom`; read/write `/dev/null`; no other
   file writes (output goes to stdout); TCP bind/connect denied from ABI 4
   (kernel 6.7); signals and abstract sockets outside scoped from ABI 6.
   Not covered: UDP, named Unix sockets (KNOWN_ISSUES IX31).
   ([Landlock docs](https://docs.kernel.org/userspace-api/landlock.html),
   [landlock crate's sandboxer example](https://docs.rs/crate/landlock/latest/source/examples/sandboxer.rs))
4. **No sandbox, allowlists only, one warning on stderr** where it can't
   work: no `sandbox-exec`, no Landlock in the kernel (silent there), an
   ffmpeg that isn't a Mach-O/ELF program (a script, a version manager's
   shim), or one that fails `-version` in the sandbox (snap under
   `no_new_privs`, libraries in the home folder). KNOWN_ISSUES IX29.
   PATH lookup skips entries that aren't executable, as execvp does.
5. **Windows:** allowlists only (KNOWN_ISSUES IX30; AppContainer would be
   the candidate).

## Tests (28 Dec 2026)

- `cargo test --bin sokki ffmpeg` (macOS): 4/4. With the old invocation
  (no allowlists, no sandbox) `a_list_cannot_read_another_file` and
  `the_sandbox_reads_only_the_input` fail; the playlist test passes before
  too (ffmpeg's own hls rule), kept as a guard.
- The same module in an Alpine container on Linux 6.8 (ffmpeg from apk):
  4/4; the sandbox test shows Landlock blocking the sibling read and the
  write ("Permission denied").
- End to end, debug `sokki transcribe` against the installed app: a
  `say`-made sentence as m4a, mp3, ogg, opus, wav, flac, mp4, webm, aiff all
  transcribe word for word; the concat list named `voice.m4a` is refused
  (the installed 0.2.177 transcribes the sibling file instead).
- After the review (29 Dec): `SOKKI_REQUIRE_FFMPEG=1 cargo test` 39/39 on
  macOS, the module 7/7 in a throwaway colima VM (Linux 6.8, Alpine
  ffmpeg). End to end: m4a, opus, mts, flv, mpg transcribe; the list
  gets "not in an audio or video format sokki transcribe reads (…)", a
  text file "could not read audio", a shell-script ffmpeg "does not start
  in sokki's sandbox", a non-executable `ffmpeg` first on PATH is skipped.
  Without ffmpeg and with `SOKKI_REQUIRE_FFMPEG=1` the tests fail.
- Round 2 (29 Dec): `SOKKI_REQUIRE_FFMPEG=1 cargo test` 42/42 on macOS
  (new: home prefixes open nothing, a shell-script launcher decodes with the
  allowlists and still refuses the list, the installed ffmpeg runs
  sandboxed). The release Linux binary built in the Arch Linux ARM build
  box (`packaging/docker/Dockerfile`, the Omarchy base) in a throwaway
  colima VM (Linux 6.8): the ffmpeg tests 10/10 there with Arch's ffmpeg
  n9.1 (glibc) under Landlock; end to end with the downloaded Parakeet v3,
  m4a and opus transcribe word for word with no sandbox warning, the list
  gets the format message, a text file "could not read audio".
- Not run: the Omarchy VM itself (its disk is no longer on this Mac;
  rebuilding it needs the Try Omarchy app's download in a window); Windows
  only type-checked (`cargo clippy --target x86_64-pc-windows-msvc` of the
  module; the whole crate needs a Windows C toolchain for ring/sqlite).
- colima keeps a deleted profile's data disk unless `colima delete --data`;
  three runs filled it ("no space left on device").

## The app itself

The desktop app never hands an outside file to ffmpeg: imports and
drag-and-drop (`managers/transcription_jobs.rs::transcribe_file`) decode
in-process with Symphonia (Rust) plus libopus, under `catch_unwind`. Not
sandboxed; libopus is C. A next step, if wanted: decode imports in a child
process under the same sandbox.
