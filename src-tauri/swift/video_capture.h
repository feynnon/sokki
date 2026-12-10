// C ABI for "Meeting with screen": recording the screen, and one video of it
// with the meeting's sound. Implemented in video_capture.swift. Rust side:
// src/video/bridge.rs. Every string in and out is UTF-8 JSON; strings
// returned here are malloc'd and freed with sokki_video_free.

#ifndef SOKKI_VIDEO_CAPTURE_H
#define SOKKI_VIDEO_CAPTURE_H

#include <stdbool.h>

// Whether the screen may be recorded, and the displays, without asking:
// {"screen":"allowed|not_allowed","displays":[{"id","width","height","main"}]}
char *sokki_video_sources(void);

// Shows macOS's Screen Recording prompt (or opens System Settings when it was
// declined before). Returns true when access is already allowed.
bool sokki_video_request_screen(void);

// Whether macOS's picker (SCContentSharingPicker, macOS 14+) is there.
bool sokki_video_picker_available(void);

// Starts recording. config: {"screen":{"display":<id>|null,"path":"…"}}, or
// with "pick":true (and "pick_timeout_s") macOS's picker first: blocks until
// the person chooses a window, an app or a display. Returns a handle, or NULL
// with *out_error set (free with sokki_video_free); "cancelled" when the
// person closed the picker.
void *sokki_video_start(const char *config, char **out_error);

// What the person chose in the picker: {"kind":"window|application|display",
// "name":"<app>"} ("name" only on macOS 15.2+), or {}.
char *sokki_video_picked(void *handle);

// Stops, finishes the file and frees the handle. Blocks until it is written.
// Returns {"screen":{"path","first_us","frames"}|null,"errors":[…]}; first_us
// is wall-clock microseconds of the first frame, the same clock as the
// meeting's audio tracks. The writer also keeps it in "<path>.first_us".
char *sokki_video_stop(void *handle);

// Renders the screen video with the sound into one .mp4. config:
// {"screen":{"path","first_us"},"audio":[{"path","first_us"}],"out":"…"}.
// Blocks. False with *out_error set on failure.
bool sokki_video_render(const char *config, char **out_error);

void sokki_video_free(char *s);

#endif
