# Speaker names by voice: a stranger named after a known person (Dec 2026)

Numbers only; the recordings, names and voices are private and stay out of the repo.

## 1. The case (16 Dec 2026)

**Task given:** an agent reading Sokki's MCP found that in a 1:1 Google Meet call (41 min, the user and one external guest) the guest's words carried the name of a known person, with `name_confirmed: true`. The guest was someone Sokki had never heard. Find why the voice match accepted a stranger, and make `name_confirmed` mean "the user confirmed it".

**What the meeting folder and the log show:**

| | Value |
|---|---|
| Calendar guest list | the user and one external guest (by address); the known person it matched was **not** invited and has no address on the guest list |
| Guest's voice (call track, 1,443 s of speech) to the closest known person | **0.604** (that person's profile: 9 samples, best one counts) |
| … to the next closest known person | 0.447 |
| Voice-profile threshold (`VoiceProfiles::DEFAULT_THRESHOLD`) | 0.6 |
| A second, short call-track speaker (9 s) | named after the one invitee left over ("the last unnamed speaker is the last invitee"), at most 0.37 to any known voice |
| Call app names (Meet captions) | 0 spans |

So the match cleared the threshold by 0.004, to someone the calendar said wasn't there, while the one invited guest was still unaccounted for; the guest's name then went to a 9-second fragment. Processing logged no similarity at all, only the naming.

**Why `name_confirmed` was true:** `sokki-index` set it to "the name is not a placeholder" (`sync.rs`), so every name Sokki gave itself (by voice, from the call app, from the guest list) counted as confirmed.

## 2. How voice matches score on the user's meetings

**Data:** `speakers.json` of all 105 processed meetings on the user's Mac (270 speakers: 89 the user, 39 unnamed, 142 other names; 43 meetings with a guest list) and `voice-profiles.json` (19 people, 15 with a voice). Cosine similarity, best over a profile's samples, as `VoiceProfiles::scores`. Leave-one-out: a profile sample identical to the speaker (cosine ≥ 0.999, i.e. learned from that very speaker) is left out.

**Ground truth:** only names the user taught: a speaker whose voice sample is in the named person's profile (Sokki adds a sample only when the user names a voice with consent). 22 such speakers besides the user.

| User-taught speakers (n = 24, user included) | Cosine |
|---|---|
| to their own person, other samples (n = 14) | 0.81, 0.81, 0.81, 0.81, 0.86, 0.89, 0.91, 0.91, 0.91, 0.93 ×4 (one outlier 0.05: a profile whose other sample is a different recording condition) |
| to the closest other person (all 24) | max 0.66; 0.62, 0.61, 0.60 ×3, then ≤ 0.59 |

Different people reach 0.60–0.66 on these voices, and today's case 0.604: at the 0.6 threshold a stranger can be named after a known person. The user-taught voices themselves score ≥ 0.81.

**All named speakers** (the names in `speakers.json` as they are, including Sokki's own guesses, so "right" below is an upper bound): what each rule would do with the closest profile, 182 speakers that aren't the user.

| Rule | Same name as now | Another name | Left unnamed though the profile has other samples |
|---|---|---|---|
| 0.60 (until now) | 126 | 0 | 2 |
| 0.65 for everyone | 116 | 0 | 12 |
| 0.70 for everyone | 110 | 0 | 18 |
| **0.70 only for someone the guest list doesn't have** | **124** | 0 | 4 |

With a guest list (90 of those speakers), the closest person was not on it and scored ≥ 0.6 in 13 cases: 11 at ≥ 0.70 (kept), 2 at 0.60–0.70. One of the 2 is the 16 Dec case.

## 3. What changed (branch `claude-r/voice-match-confirmed`)

- `speakers.json` keeps who gave each name, `named_by`: `user` (named or accepted by the user, in the app or with `sokki`), `me` (the user), `voice`, `call_app`, `guest_list`. Renaming a person everywhere keeps each speaker's reason.
- The index (schema 6) sets `name_confirmed` only for `user` and `me`, and keeps `named_by` in `source_people` / `meeting_people`; the MCP returns `named_by` and tells agents that an unconfirmed name is a guess. Meetings from before have no `named_by`: there a name is confirmed only when it is the user or its voice is the very sample in that person's profile. On the user's Mac that leaves 22 old names confirmed and 120 unconfirmed.
- A known voice the meeting's guest list doesn't have names a speaker only at **0.70** (`voices::NOT_INVITED`); without a guest list, or for someone invited, 0.6 as before. The same rule names older meetings' speakers. Every match logs "closest known voice 0.604, next 0.447, guest list: not invited, needed 0.70: left unnamed" (no names).

## 4. Open

- The app shows a guessed name like a confirmed one (KNOWN_ISSUES P26): a mark on the chip needs four designs first.
- Two people invited and both known: a close voice can still be given to the wrong invitee at 0.6–0.7. No real case yet.
- The 0.70 value rests on 24 user-taught speakers; re-measure when more names are taught.

## Sources

- Meeting folder of the 16 Dec 2026 call (`speakers.json`, `event.json`, `invitees.json`, `segments.jsonl`), `sokki.log` 16 Dec 2026 15:40 UTC, `voice-profiles.json`, read only.
- `crates/diarize/src/profiles.rs` (`scores`, `identify`, `DEFAULT_THRESHOLD`), `crates/sokki-engine/src/voices.rs` (`match_voice`, `NOT_INVITED`), `crates/sokki-index/src/sync.rs` (`named_by`).
- `docs/research/speaker-merge-profile-2026-11.md` (different people at most 0.59 on 38 meetings in Nov), `docs/research/speaker-count-2026-11.md`.
