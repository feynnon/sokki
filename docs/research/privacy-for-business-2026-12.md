# Privacy switches for business users (GDPR), 10 Dec 2026

## Task

A user who records client meetings asked for two settings before they can
name Sokki in their data-protection agreement: keep no sound clips from
meetings, and remember no voice but their own. Robin forwarded it on
10.12.2026 and added: delete the meeting's sound right after the
transcript, show plainly that notes go out by mail, and write everything for
business users (`docs/design/audiences.md`).

## What Sokki kept before this change

| Data | Where | How long | Used for |
| --- | --- | --- | --- |
| Meeting sound (`mic.flac`, `system.flac`) | meeting folder | `keep_audio_days` (default 0 = right after the note; the dropdown offered only 3 d / 2 w / 3 m / forever, so a user who picked one couldn't get back to 0) | listening to a passage, re-processing |
| The user's own lines from meetings as WAV clips + text | `<app data>/voice-data/clips`, `manifest.jsonl` | until "Delete all" | the hours on "Deine Daten", the daily usage count, "Share my texts" (text only) and the retired "Share all my recordings". **Nothing recognises a voice from them**; auto start uses the voice profile, not the clips. |
| A voiceprint (speaker embedding) per speaker, other people included | every meeting's `speakers.json` | forever, also after the sound is deleted | "voices across meetings" on the Sprecher page (`sokki_engine::voices::group`), name proposals "this voice is called X elsewhere", learning a voice later when someone ticks consent |
| Remembered voices | `voice-profiles.json` | only after the consent tick; deleted after a year unheard | recognising people in new meetings |
| Copies of the call's sound in a screen video folder | `~/Movies/Sokki/<date>/mic.flac`, `system.flac` | as long as the video (`keep_video_days`, 90) | only the render of the `.mp4`; nothing after it |
| The `.mp4` of a "Meeting with screen", with the whole call's sound | same folder | `keep_video_days` | watching the meeting |

## Law (sources read 10.12.2026)

- GDPR Art. 4(14): biometric data are personal data "resulting from
  specific technical processing relating to the physical, physiological or
  behavioural characteristics of a natural person, which allow or confirm
  the unique identification of that natural person".
  https://eur-lex.europa.eu/eli/reg/2016/679/oj
- GDPR Art. 9(1): biometric data "for the purpose of uniquely identifying a
  natural person" is a special category; processing is prohibited unless
  an Art. 9(2) exception applies. Recital 51: a photo is biometric only when
  processed "through a specific technical means allowing the unique
  identification". https://gdpr-info.eu/art-9-gdpr/ ,
  https://gdpr-info.eu/recitals/no-51/
- EDPB Guidelines 02/2021 on virtual voice assistants (v2.0, 7 July 2021):
  using a voice model ("voiceprint") to identify who speaks is biometric
  processing under Art. 9; only explicit consent (Art. 9(2)(a)) fits, with
  a non-biometric alternative.
  https://www.edpb.europa.eu/system/files/2021-07/edpb_guidelines_202102_on_vva_v2.0_adopted_en.pdf
- ICO, biometric data guidance: what makes data biometric is the technical
  processing for recognition, not the raw recording.
  https://ico.org.uk/for-organisations/uk-gdpr-guidance-and-resources/lawful-basis/biometric-data-guidance-biometric-recognition/key-data-protection-concepts/
- GDPR Art. 5(1)(c) and (e) (data minimisation, storage limitation) and
  Art. 25 (data protection by default): keep only what the purpose needs,
  no longer.

Reading for Sokki: a meeting's sound is personal data, but not biometric
by itself. The speaker embeddings in `speakers.json` are kept *to recognise
the voice in other meetings*, which is exactly Art. 9's purpose test. Inside
one meeting, separating speakers without matching them to anyone (diarizing)
is the weaker case; keeping the embedding afterwards and comparing it across
meetings is not. The consent tick already covered `voice-profiles.json`;
`speakers.json` was the gap.

## What was built

- `meetings.meeting_clips` = `keep` · `days30` (default since Robin's
  answer, below) · `none`. `none` keeps nothing of a meeting in "Deine Daten" and deletes the
  meeting clips already there; `days30` deletes them 30 days after they were
  kept. Dictations untouched. Applied after each meeting, at launch and when
  the setting changes (`voice_data::apply_meeting_clips`). Side effect,
  intended: with `none`, "Share my texts" sends only dictations.
- `meetings.only_my_voice`. When on: after Sokki has named a meeting's
  speakers (call app, guest list), every voiceprint but the user's leaves its
  `speakers.json`; turning it on removes them from every meeting and from
  every remembered person (`VoiceProfiles::forget_voices_except`; names,
  addresses, tags stay); nobody else's voice can be remembered (backend
  guard in `name_voice`, `learn_voice_sample`, `rename_meeting_speaker`;
  the consent box and the "keep these voices?" card don't show).
  - Still works: naming a speaker by hand, names from the invitation and from
    the call app, mails, the user's own voice (auto start, "Ich").
  - Gone by design: grouping unnamed voices across meetings, "this voice is
    called X elsewhere" proposals, recognising other people in new meetings.
- "Direkt nach der Notiz" in "Aufnahmen behalten" and in the new group
  (`keep_audio_days` 0). `process::apply_retention` with 0 now also deletes
  the sound of older finished meetings; before, 0 returned early and left
  them.
- Screen videos: the loose copies of the sound next to the `.mp4` are
  deleted once it is rendered (and at launch for videos rendered before).
  The `.mp4` keeps its picture for `keep_video_days`; its sound follows the
  meeting's sound (Robin, 10.12.: "(b) Der Ton im Video folgt der
  Ton-Einstellung" – "japp!"). When the meeting's audio is deleted (after
  the note or by `keep_audio_days`), `video::mute_for_meeting` writes the
  `.mp4` again without its audio track (video copied, not encoded;
  `VideoMeta::muted`). A video still rendering is muted when its render
  ends; at launch, videos whose meeting has no audio left are muted
  (covers videos made before). Option (a), keeping the sound and saying so,
  was dropped: a client call's sound would outlive the "right after the
  note" choice by 90 days.
- Settings › Daten & Teilen › **Datenschutz** (design
  `Datenschutz-1-Eine-Gruppe`, pending Robin's pick): sound, own clips,
  only my voice, videos, and a plain line saying who gets the notes mail
  ("auch Kunden … das ganze Transkript").

### Robin's defaults (10.12., after the first round)

"default ist, dass man sich die Stimme eines speakers noch 48h Stunden
anhören kann, ein Sample, und, dass man seine eigenen snippets 30 Tage
behält, falls man damit iwas machen will."

- `meetings.speaker_sample_hours` = 48: when the sound is deleted after the
  note, each speaker's longest line (at most 8 s) stays in the meeting's
  `samples/` folder, noted per speaker in `speakers.json` (`sample`), and
  the speaker card's play button plays it (`voices::clip` falls back to it).
  `MeetingRecord::samples_until`; deleted hourly once due
  (`process::delete_old_samples`). "Direkt nach der Notiz, ohne Hörprobe"
  sets 0 for no sound at all. A sample is sound, not a voiceprint; it isn't
  compared with anything.
- `meetings.meeting_clips` defaults to `days30`. Consequence for existing
  installs: at the first launch of the release, clips from meetings older
  than 30 days are deleted (they had no setting, so they get the default).

## Design options shown (10.12.)

1. One group "Datenschutz" with five rows (recommended: one place to read
   for a data-protection agreement, each choice plain, nothing hidden).
   **Picked by Robin, 10.12.** Dropped 2–4: a master switch hides what it
   changes; a table repeats the controls; scattered switches can't be read
   in one place for a contract.
2. One master switch "Strenger Datenschutz für Kundengespräche" with the
   rows folded below.
3. A table "Was Sokki behält · wie lange · wer es bekommt".
4. Each switch where it acts (Sprecher page, Allgemein, Deine Daten,
   Workflows), no new group.

## Open

- None. Texts OK'd by Robin 10.12. ("passt!"); the 24 other app languages
  were translated from them.

## Tests

- `voice_data::tests::meeting_clips_go_by_the_setting_and_dictations_stay`
- `speakers::tests::drop_voices_keeps_only_the_users_voice` (sokki-engine)
- `profiles::tests::forget_voices_except_keeps_names_and_the_users_voice`
  (diarize)
- `settings::tests::keep_video_days_defaults_to_90_and_loads_from_older_stores`
  (new fields load from older stores)
- `tests/privacy.spec.ts` (fake app): each control saves only its setting;
  the general dropdown offers "right after the note" and leaves dictations.
