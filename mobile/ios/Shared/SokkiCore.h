// The Rust functions Swift calls, and the ones it hands to Rust.
// App: mobile/src-tauri/src/{ios,speech}.rs. Keyboard: mobile/ios/keyboard-core.
#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef void (*SokkiProgress)(void *context, uint64_t done, uint64_t total);

/// `Engine` in speech.rs. Returned strings are made with strdup.
typedef struct {
  char *(*load)(const char *folder);
  char *(*run)(const float *samples, size_t count);
  char *(*download)(const char *folder, SokkiProgress progress, void *context);
  void (*log)(const char *message);
} SokkiEngine;

#ifdef SOKKI_KEYBOARD
void sokki_free(char *string);
void sokki_keyboard_register(SokkiEngine engine);
void sokki_voice_warm_up(const char *model);
void sokki_voice_link_up(const char *model);
void sokki_voice_start(const char *model);
void sokki_voice_push(const int16_t *pcm, size_t count);
void sokki_voice_stop(void);
char *sokki_voice_poll(void);
bool sokki_typing_load(const char *folder, const char *rows);
char *sokki_typing_fix(const char *before, const char *run, const char *kept);
// `<typed>\1<word>\1<word>…`: words to offer for the one being typed.
char *_Nullable sokki_typing_suggest(const char *before, const char *run, const char *kept);
#else
typedef char *(*SokkiCall)(const char *name, const char *args);

void sokki_ios_register(const char *data_dir, SokkiEngine engine, SokkiCall call);
void sokki_ios_emit(const char *json);
void sokki_ios_dictation_push(const int16_t *pcm, size_t count);
char *sokki_ios_note_status(const char *ids);
/// Tauri's entry point; returns only when the app ends.
void start_app(void);
#endif
