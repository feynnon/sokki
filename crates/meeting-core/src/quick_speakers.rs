//! Speaker labels within seconds during a call.
//!
//! The speaker windows ([`crate::stitch`]) are right but slow: a stretch of
//! speech gets its speaker only once a window covering it has run (every
//! 2 minutes provisionally, every 5 minutes for good). [`QuickLabeler`]
//! labels the audio after the last window right away: every couple of
//! seconds of speech get a voice embedding, which is compared with the
//! speakers the windows found so far (each one's mean over the same kind
//! of short embeddings inside its turns), the way online diarization keeps
//! speakers apart (diart: incremental clustering against speaker
//! centroids). A voice close to none of them is a new speaker until a
//! window says who it is. Whatever a window covers, the window decides:
//! the quick labels are only the guess for the newest minutes.
//!
//! Pure logic: the caller computes the embeddings (`diarize`'s embedder).

use std::collections::HashMap;

use crate::SpeakerTurn;

/// Computes a voice embedding of a stretch of 16 kHz mono audio (the
/// host's speaker-embedding model).
pub trait VoiceEmbedder: Send {
    fn embed(&self, samples: &[f32]) -> anyhow::Result<Vec<f32>>;
}

/// How the quick labels are made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuickConfig {
    /// Seconds of audio per embedding, one after the other.
    pub hop_s: f64,
    /// A hop at least this close (cosine) to a speaker is that speaker.
    pub same_voice: f32,
    /// Hops quieter than this (RMS) are no speech and get no label.
    pub min_rms: f32,
}

impl Default for QuickConfig {
    /// Measured on real calls, docs/research/live-speakers-2026-12.md.
    fn default() -> Self {
        Self {
            hop_s: 2.0,
            same_voice: 0.5,
            min_rms: 0.003,
        }
    }
}

/// One embedded stretch of audio.
#[derive(Debug, Clone)]
pub struct Hop {
    pub start_s: f64,
    pub end_s: f64,
    /// L2-normalised voice embedding.
    pub embedding: Vec<f32>,
}

/// Where a label comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sure {
    /// A speaker window covers it (it may still change when the next
    /// window joins differently, rarely).
    Window,
    /// The quick voice match: a guess until the next window.
    Quick,
}

/// A label for a stretch of a track.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    /// The stitcher's speaker id ("S1"). A voice no window has heard yet
    /// gets the id the stitcher would give it next ("S3" after S1 and S2),
    /// so its label usually stays when the window comes.
    pub speaker: String,
    pub sure: Sure,
}

/// A voice the windows haven't seen yet.
#[derive(Debug, Clone)]
struct New {
    id: String,
    sum: Vec<f32>,
}

/// Labels one track: the windows' speakers where they reach, quick voice
/// matches after that.
#[derive(Debug, Clone, Default)]
pub struct QuickLabeler {
    cfg: QuickConfig,
    hops: Vec<Hop>,
    /// The windows' turns (provisional view) and how far they reach.
    view: Vec<SpeakerTurn>,
    view_until: f64,
    /// The longest window turn: turns may overlap (two people at once).
    view_longest: f64,
    /// Per window speaker: the mean of the hops inside its turns.
    centroids: Vec<(String, Vec<f32>)>,
    news: Vec<New>,
    news_made: usize,
    /// Per hop after `view_until`: (hop index, speaker).
    quick: Vec<(usize, String)>,
}

impl QuickLabeler {
    pub fn new(cfg: QuickConfig) -> Self {
        Self {
            cfg,
            ..Default::default()
        }
    }

    pub fn config(&self) -> &QuickConfig {
        &self.cfg
    }

    /// How far the windows reach.
    pub fn view_until(&self) -> f64 {
        self.view_until
    }

    /// Adds the embedding of the next stretch of speech and labels it.
    /// Returns its speaker (`None` when the windows already cover it).
    pub fn add_hop(&mut self, hop: Hop) -> Option<String> {
        self.hops.push(hop);
        let i = self.hops.len() - 1;
        if self.hops[i].end_s <= self.view_until {
            return None;
        }
        let id = self.assign(i);
        self.quick.push((i, id.clone()));
        Some(id)
    }

    /// The windows' speakers changed (a window or a provisional window ran):
    /// `turns` up to `until` are theirs. The speakers' voices are learned
    /// from the hops inside their turns, and everything after `until` is
    /// labelled again against them.
    pub fn set_view(&mut self, mut turns: Vec<SpeakerTurn>, until: f64) {
        turns.sort_by(|a, b| a.start_s.total_cmp(&b.start_s));
        self.view_longest = longest(&turns);
        self.view = turns;
        self.view_until = until;
        self.centroids = self.learn_centroids();
        self.news.clear();
        self.news_made = 0;
        self.quick.clear();
        for i in 0..self.hops.len() {
            if self.hops[i].end_s > self.view_until {
                let id = self.assign(i);
                self.quick.push((i, id));
            }
        }
    }

    /// The speaker of `a..b` (seconds): the one that speaks most of it,
    /// from the windows where they reach, else from the quick labels.
    pub fn label_at(&self, a: f64, b: f64) -> Option<Label> {
        let mut by: HashMap<&str, f64> = HashMap::new();
        for t in near(&self.view, self.view_longest, a, b) {
            let x = (t.end_s.min(b) - t.start_s.max(a)).max(0.0);
            if x > 0.0 {
                *by.entry(t.speaker.as_str()).or_default() += x;
            }
        }
        if let Some((s, _)) = by
            .iter()
            .max_by(|x, y| x.1.total_cmp(y.1).then_with(|| y.0.cmp(x.0)))
        {
            if a < self.view_until {
                return Some(Label {
                    speaker: s.to_string(),
                    sure: Sure::Window,
                });
            }
        }
        let mut by: HashMap<&str, f64> = HashMap::new();
        let hops = &self.hops;
        for (i, id) in overlapping(&self.quick, a, b, |(i, _)| {
            (hops[*i].start_s, hops[*i].end_s)
        }) {
            let h = &self.hops[*i];
            let x = (h.end_s.min(b) - h.start_s.max(a)).max(0.0);
            if x > 0.0 {
                *by.entry(id.as_str()).or_default() += x;
            }
        }
        by.into_iter()
            .max_by(|x, y| x.1.total_cmp(&y.1).then_with(|| y.0.cmp(x.0)))
            .map(|(s, _)| Label {
                speaker: s.to_string(),
                sure: Sure::Quick,
            })
    }

    /// The highest speaker number the windows have given.
    fn last_number(&self) -> usize {
        self.view
            .iter()
            .filter_map(|t| t.speaker.strip_prefix('S')?.parse::<usize>().ok())
            .max()
            .unwrap_or(0)
    }

    fn learn_centroids(&self) -> Vec<(String, Vec<f32>)> {
        let mut sums: Vec<(String, Vec<f32>)> = Vec::new();
        for h in &self.hops {
            if h.end_s > self.view_until {
                continue;
            }
            // The hop's speaker: one that speaks at least 80 % of it.
            let len = h.end_s - h.start_s;
            let mut by: HashMap<&str, f64> = HashMap::new();
            for t in near(&self.view, self.view_longest, h.start_s, h.end_s) {
                let x = (t.end_s.min(h.end_s) - t.start_s.max(h.start_s)).max(0.0);
                if x > 0.0 {
                    *by.entry(t.speaker.as_str()).or_default() += x;
                }
            }
            let Some((s, x)) = by.into_iter().max_by(|x, y| x.1.total_cmp(&y.1)) else {
                continue;
            };
            if x < 0.8 * len {
                continue;
            }
            match sums.iter_mut().find(|(id, _)| id == s) {
                Some((_, sum)) => add(sum, &h.embedding),
                None => sums.push((s.to_string(), h.embedding.clone())),
            }
        }
        sums.into_iter()
            .map(|(id, s)| (id, normalized(&s)))
            .collect()
    }

    /// The closest known speaker or new voice, else a new voice.
    fn assign(&mut self, i: usize) -> String {
        let e = &self.hops[i].embedding;
        let mut best: Option<(f32, String, Option<usize>)> = None;
        for (id, c) in &self.centroids {
            let s = cosine(e, c);
            if best.as_ref().is_none_or(|b| s > b.0) {
                best = Some((s, id.clone(), None));
            }
        }
        for (k, n) in self.news.iter().enumerate() {
            let s = cosine(e, &normalized(&n.sum));
            if best.as_ref().is_none_or(|b| s > b.0) {
                best = Some((s, n.id.clone(), Some(k)));
            }
        }
        match best {
            Some((s, id, k)) if s >= self.cfg.same_voice => {
                if let Some(k) = k {
                    let e = e.clone();
                    add(&mut self.news[k].sum, &e);
                }
                id
            }
            _ => {
                self.news_made += 1;
                let id = format!("S{}", self.last_number() + self.news_made);
                self.news.push(New {
                    id: id.clone(),
                    sum: e.clone(),
                });
                id
            }
        }
    }
}

/// Sortformer's own streaming mode, fed as the call goes on (the host runs
/// it in a worker process). One stream per track.
pub trait SpeakerStream: Send {
    /// Feeds track `track`'s next audio (16 kHz mono). Returns the newest
    /// output of every track that has changed since the last call.
    fn feed(&mut self, track: usize, samples: &[f32]) -> anyhow::Result<Vec<StreamUpdate>>;

    /// Ends the stream at once, from another thread (the stop): its work
    /// is not wanted any more, even while a feed is under way.
    fn stopper(&self) -> Box<dyn Fn() + Send + Sync> {
        Box::new(|| {})
    }
}

/// A stream's whole output so far.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StreamUpdate {
    pub track: usize,
    /// Its speakers ("T0", "T1" … in the order the stream heard them).
    pub turns: Vec<SpeakerTurn>,
    /// Seconds of the track the stream has decided.
    pub until_s: f64,
}

/// Labels one track from Sortformer's own stream: the windows' speakers
/// where they reach, after that the stream's speakers, each called after
/// the window speaker it shares most speech with (several stream speakers
/// may take one window speaker: the stream sometimes splits a voice), so a
/// line's name usually stays when the window comes. A stream speaker no
/// window has heard yet gets the id the stitcher would give it next.
#[derive(Debug, Clone, Default)]
pub struct StreamLabeler {
    view: Vec<SpeakerTurn>,
    view_until: f64,
    /// The longest window turn: turns may overlap (two people at once).
    view_longest: f64,
    /// The stream's final output so far (any order of speakers, sorted by
    /// start here) and how far it reaches.
    stream: Vec<SpeakerTurn>,
    longest: f64,
    /// Stream speaker → window speaker id.
    names: HashMap<String, String>,
    /// Each window speaker takes at most one stream speaker.
    one_to_one: bool,
}

impl StreamLabeler {
    /// `one_to_one`: each window speaker takes at most one stream speaker.
    pub fn new(one_to_one: bool) -> Self {
        Self {
            one_to_one,
            ..Default::default()
        }
    }

    /// How far the windows reach.
    pub fn view_until(&self) -> f64 {
        self.view_until
    }

    /// The windows' speakers changed: `turns` up to `until` are theirs.
    pub fn set_view(&mut self, mut turns: Vec<SpeakerTurn>, until: f64) {
        turns.sort_by(|a, b| a.start_s.total_cmp(&b.start_s));
        self.view_longest = longest(&turns);
        self.view = turns;
        self.view_until = until;
        self.rename();
    }

    /// Whether the stream has said anything yet.
    pub fn has_stream(&self) -> bool {
        !self.stream.is_empty()
    }

    /// The stream's final output so far.
    pub fn set_stream(&mut self, mut turns: Vec<SpeakerTurn>, _until: f64) {
        turns.sort_by(|a, b| a.start_s.total_cmp(&b.start_s));
        self.longest = longest(&turns);
        self.stream = turns;
        self.rename();
    }

    fn rename(&mut self) {
        // Shared speech per (stream speaker, window speaker).
        let mut shared: HashMap<(&str, &str), f64> = HashMap::new();
        for t in &self.stream {
            for v in near(&self.view, self.view_longest, t.start_s, t.end_s) {
                let x = (t.end_s.min(v.end_s) - t.start_s.max(v.start_s)).max(0.0);
                if x > 0.0 {
                    *shared
                        .entry((t.speaker.as_str(), v.speaker.as_str()))
                        .or_default() += x;
                }
            }
        }
        let mut pairs: Vec<((&str, &str), f64)> = shared.into_iter().collect();
        pairs.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let mut names: HashMap<String, String> = HashMap::new();
        let mut used: Vec<&str> = Vec::new();
        for ((st, w), _) in pairs {
            if names.contains_key(st) || (self.one_to_one && used.contains(&w)) {
                continue;
            }
            used.push(w);
            names.insert(st.to_string(), w.to_string());
        }
        // The rest in the order they first speak.
        let mut next = self
            .view
            .iter()
            .filter_map(|t| t.speaker.strip_prefix('S')?.parse::<usize>().ok())
            .max()
            .unwrap_or(0);
        for t in &self.stream {
            if !names.contains_key(&t.speaker) {
                next += 1;
                names.insert(t.speaker.clone(), format!("S{next}"));
            }
        }
        self.names = names;
    }

    /// The speaker of `a..b` (seconds): the windows' where they reach,
    /// else the stream's.
    pub fn label_at(&self, a: f64, b: f64) -> Option<Label> {
        if a < self.view_until {
            // The windows decide here, also where they heard nobody.
            return most(near(&self.view, self.view_longest, a, b), a, b).map(|s| Label {
                speaker: s,
                sure: Sure::Window,
            });
        }
        let s = most(near(&self.stream, self.longest, a, b), a, b)?;
        Some(Label {
            speaker: self.names.get(&s).cloned().unwrap_or(s),
            sure: Sure::Quick,
        })
    }
}

/// The speaker with the most time in `a..b`.
fn most<'a>(turns: impl Iterator<Item = &'a SpeakerTurn>, a: f64, b: f64) -> Option<String> {
    let mut by: HashMap<&str, f64> = HashMap::new();
    for t in turns {
        let x = (t.end_s.min(b) - t.start_s.max(a)).max(0.0);
        if x > 0.0 {
            *by.entry(t.speaker.as_str()).or_default() += x;
        }
    }
    by.into_iter()
        .max_by(|x, y| x.1.total_cmp(&y.1).then_with(|| y.0.cmp(x.0)))
        .map(|(s, _)| s.to_string())
}

/// The longest of `turns`.
fn longest(turns: &[SpeakerTurn]) -> f64 {
    turns
        .iter()
        .map(|t| t.end_s - t.start_s)
        .fold(0.0, f64::max)
}

/// The turns of `v` (sorted by start, may overlap each other; none longer
/// than `longest`) that overlap `a..b`.
fn near(v: &[SpeakerTurn], longest: f64, a: f64, b: f64) -> impl Iterator<Item = &SpeakerTurn> {
    let from = v.partition_point(|t| t.start_s < a - longest);
    v[from..]
        .iter()
        .take_while(move |t| t.start_s < b)
        .filter(move |t| t.end_s > a)
}

/// The items of `v` (in time order, not overlapping) that overlap `a..b`.
fn overlapping<T>(
    v: &[T],
    a: f64,
    b: f64,
    span: impl Fn(&T) -> (f64, f64),
) -> impl Iterator<Item = &T> {
    let from = v.partition_point(|x| span(x).1 <= a);
    v[from..].iter().take_while(move |x| span(x).0 < b)
}

/// RMS of a stretch of audio, to tell speech from silence.
pub fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|x| x * x).sum::<f32>() / samples.len() as f32).sqrt()
}

fn add(sum: &mut [f32], e: &[f32]) {
    if sum.len() == e.len() {
        for (s, x) in sum.iter_mut().zip(e) {
            *s += *x;
        }
    }
}

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return 0.0;
    }
    let (mut d, mut na, mut nb) = (0.0f32, 0.0f32, 0.0f32);
    for (x, y) in a.iter().zip(b) {
        d += x * y;
        na += x * x;
        nb += y * y;
    }
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        d / (na.sqrt() * nb.sqrt())
    }
}

fn normalized(v: &[f32]) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n == 0.0 {
        v.to_vec()
    } else {
        v.iter().map(|x| x / n).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up voice: a unit vector along its own axis, plus a little of
    /// another (so hops of one voice are close, not identical).
    fn voice(axis: usize, wobble: f32) -> Vec<f32> {
        let mut v = vec![0.0; 8];
        v[axis] = 1.0;
        v[(axis + 1) % 8] = wobble;
        normalized(&v)
    }

    fn hop(a: f64, axis: usize, wobble: f32) -> Hop {
        Hop {
            start_s: a,
            end_s: a + 2.0,
            embedding: voice(axis, wobble),
        }
    }

    fn turn(a: f64, b: f64, s: &str) -> SpeakerTurn {
        SpeakerTurn {
            start_s: a,
            end_s: b,
            speaker: s.into(),
            embedding: None,
        }
    }

    #[test]
    fn new_speech_takes_the_speaker_the_windows_found() {
        let mut q = QuickLabeler::new(QuickConfig::default());
        // 0-20 s: two voices, the window says S1 then S2.
        for k in 0..5 {
            q.add_hop(hop(k as f64 * 2.0, 0, 0.1));
        }
        for k in 5..10 {
            q.add_hop(hop(k as f64 * 2.0, 3, 0.1));
        }
        q.set_view(vec![turn(0.0, 10.0, "S1"), turn(10.0, 20.0, "S2")], 20.0);
        // After the window: voice 0 again, then voice 3.
        assert_eq!(q.add_hop(hop(20.0, 0, 0.2)).as_deref(), Some("S1"));
        assert_eq!(q.add_hop(hop(22.0, 3, 0.2)).as_deref(), Some("S2"));
        let l = q.label_at(20.0, 22.0).unwrap();
        assert_eq!(l.speaker, "S1");
        assert_eq!(l.sure, Sure::Quick);
        // Inside the window, the window decides.
        let l = q.label_at(2.0, 6.0).unwrap();
        assert_eq!((l.speaker.as_str(), l.sure), ("S1", Sure::Window));
    }

    #[test]
    fn a_voice_no_window_has_heard_is_new_and_stays_one_speaker() {
        let mut q = QuickLabeler::new(QuickConfig::default());
        for k in 0..5 {
            q.add_hop(hop(k as f64 * 2.0, 0, 0.1));
        }
        q.set_view(vec![turn(0.0, 10.0, "S1")], 10.0);
        assert_eq!(q.add_hop(hop(10.0, 5, 0.1)).as_deref(), Some("S2"));
        assert_eq!(q.add_hop(hop(12.0, 5, 0.3)).as_deref(), Some("S2"));
        assert_eq!(q.add_hop(hop(14.0, 0, 0.1)).as_deref(), Some("S1"));
    }

    #[test]
    fn before_any_window_voices_are_told_apart() {
        let mut q = QuickLabeler::new(QuickConfig::default());
        assert_eq!(q.add_hop(hop(0.0, 0, 0.1)).as_deref(), Some("S1"));
        assert_eq!(q.add_hop(hop(2.0, 4, 0.1)).as_deref(), Some("S2"));
        assert_eq!(q.add_hop(hop(4.0, 0, 0.2)).as_deref(), Some("S1"));
    }

    #[test]
    fn a_window_replaces_the_quick_guess() {
        let mut q = QuickLabeler::new(QuickConfig::default());
        for k in 0..5 {
            q.add_hop(hop(k as f64 * 2.0, 0, 0.1));
        }
        assert_eq!(q.label_at(0.0, 2.0).unwrap().sure, Sure::Quick);
        q.set_view(vec![turn(0.0, 10.0, "S1")], 10.0);
        let l = q.label_at(0.0, 2.0).unwrap();
        assert_eq!((l.speaker.as_str(), l.sure), ("S1", Sure::Window));
    }

    #[test]
    fn hops_across_a_change_of_speaker_teach_no_voice() {
        let mut q = QuickLabeler::new(QuickConfig::default());
        q.add_hop(hop(0.0, 0, 0.1));
        q.add_hop(hop(2.0, 6, 0.1)); // half S1, half S2 by the window
        q.add_hop(hop(4.0, 3, 0.1));
        q.set_view(vec![turn(0.0, 3.0, "S1"), turn(3.0, 6.0, "S2")], 6.0);
        // Voice 6 was never learned as anyone's: it is new.
        assert_eq!(q.add_hop(hop(6.0, 6, 0.1)).as_deref(), Some("S3"));
    }

    #[test]
    fn silence_has_no_label() {
        let q = QuickLabeler::new(QuickConfig::default());
        assert!(q.label_at(0.0, 5.0).is_none());
        assert_eq!(rms(&[0.0; 100]), 0.0);
    }

    #[test]
    fn the_stream_takes_the_window_speakers_names() {
        let mut l = StreamLabeler::new(false);
        // The windows: S1 then S2, up to 20 s.
        l.set_view(vec![turn(0.0, 10.0, "S1"), turn(10.0, 20.0, "S2")], 20.0);
        // The stream calls them the other way round, and goes on to 30 s.
        l.set_stream(
            vec![
                turn(0.0, 10.0, "T1"),
                turn(10.0, 20.0, "T0"),
                turn(20.0, 25.0, "T1"),
                turn(25.0, 30.0, "T0"),
            ],
            30.0,
        );
        let at = |a, b| l.label_at(a, b).unwrap();
        assert_eq!(at(2.0, 4.0).speaker, "S1");
        assert_eq!(at(2.0, 4.0).sure, Sure::Window);
        assert_eq!(at(21.0, 24.0).speaker, "S1");
        assert_eq!(at(21.0, 24.0).sure, Sure::Quick);
        assert_eq!(at(26.0, 29.0).speaker, "S2");
        // Past the stream: nobody knows yet.
        assert!(l.label_at(31.0, 33.0).is_none());
    }

    #[test]
    fn a_voice_the_windows_have_not_heard_gets_the_next_id() {
        let mut l = StreamLabeler::new(false);
        l.set_view(vec![turn(0.0, 10.0, "S1"), turn(10.0, 20.0, "S2")], 20.0);
        l.set_stream(
            vec![
                turn(0.0, 10.0, "T0"),
                turn(10.0, 20.0, "T1"),
                turn(20.0, 30.0, "T2"),
            ],
            30.0,
        );
        assert_eq!(l.label_at(22.0, 28.0).unwrap().speaker, "S3");
        // The window comes and calls it S3 too: the name stays, now sure.
        l.set_view(
            vec![
                turn(0.0, 10.0, "S1"),
                turn(10.0, 20.0, "S2"),
                turn(20.0, 30.0, "S3"),
            ],
            30.0,
        );
        let x = l.label_at(22.0, 28.0).unwrap();
        assert_eq!((x.speaker.as_str(), x.sure), ("S3", Sure::Window));
    }

    #[test]
    fn overlapping_window_turns_are_all_seen() {
        let mut l = StreamLabeler::new(false);
        // S1 talks 0-30 s; S2 says something at 5-6 s on top.
        l.set_view(vec![turn(0.0, 30.0, "S1"), turn(5.0, 6.0, "S2")], 40.0);
        assert_eq!(l.label_at(20.0, 22.0).unwrap().speaker, "S1");
    }

    #[test]
    fn the_voice_match_sees_overlapping_window_turns_too() {
        let mut l = QuickLabeler::new(QuickConfig::default());
        l.set_view(vec![turn(0.0, 30.0, "S1"), turn(5.0, 6.0, "S2")], 40.0);
        assert_eq!(l.label_at(20.0, 22.0).unwrap().speaker, "S1");
    }

    #[test]
    fn where_the_windows_reach_they_decide_also_a_gap() {
        let mut l = StreamLabeler::new(false);
        l.set_view(vec![turn(0.0, 10.0, "S1"), turn(12.0, 20.0, "S2")], 20.0);
        l.set_stream(vec![turn(0.0, 20.0, "T0")], 20.0);
        // 10-12 s: the windows heard nobody; no guess from the stream.
        assert!(l.label_at(10.2, 11.8).is_none());
    }

    #[test]
    fn a_voice_the_stream_splits_keeps_one_name() {
        // Many to one: the stream heard S1 as two voices.
        let mut l = StreamLabeler::new(false);
        l.set_view(vec![turn(0.0, 10.0, "S1"), turn(10.0, 20.0, "S2")], 20.0);
        l.set_stream(
            vec![
                turn(0.0, 6.0, "T0"),
                turn(6.0, 10.0, "T2"),
                turn(10.0, 20.0, "T1"),
                turn(20.0, 24.0, "T2"),
            ],
            24.0,
        );
        assert_eq!(l.label_at(21.0, 23.0).unwrap().speaker, "S1");
        // One to one: the second part is a new speaker.
        let mut o = StreamLabeler::new(true);
        o.set_view(vec![turn(0.0, 10.0, "S1"), turn(10.0, 20.0, "S2")], 20.0);
        o.set_stream(
            vec![
                turn(0.0, 6.0, "T0"),
                turn(6.0, 10.0, "T2"),
                turn(10.0, 20.0, "T1"),
                turn(20.0, 24.0, "T2"),
            ],
            24.0,
        );
        assert_eq!(o.label_at(21.0, 23.0).unwrap().speaker, "S3");
    }

    #[test]
    fn before_any_window_the_stream_names_speakers_in_order() {
        let mut l = StreamLabeler::new(false);
        assert!(!l.has_stream());
        l.set_stream(vec![turn(0.0, 5.0, "T0"), turn(5.0, 9.0, "T1")], 9.0);
        assert!(l.has_stream());
        assert_eq!(l.label_at(1.0, 4.0).unwrap().speaker, "S1");
        assert_eq!(l.label_at(6.0, 8.0).unwrap().speaker, "S2");
    }
}
