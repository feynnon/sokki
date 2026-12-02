//! "Dein Vokabular": how many words the person uses in meetings and which
//! ones are theirs, counted on the Mac without a language model
//! (docs/research/coach-2026-11.md, "Vocabulary" and "Built 2 Dec").
//!
//! Simpler than the research script, on purpose (no spaCy, no langid):
//!
//! - Words are lowercased word forms, not lemmas ("mache", "macht" are two
//!   types). Counts of types are therefore higher than the research's lemma
//!   counts; compare a person with the others in the same meetings, not with
//!   the research table.
//! - The language of a turn is the one whose function words it has more of.
//! - "Rare" is a content word whose form is not in the built-in list of
//!   common words (Zipf ≥ 3 in wordfreq 3.1.1, `data/README.md`). Names
//!   of the meeting's speakers are left out; other names and
//!   misrecognitions still count as rare.
//!
//! The numbers go to the language model as data; it lays them out.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::OnceLock;

/// The MTLD factor threshold (McCarthy & Jarvis 2010).
const MTLD_TTR: f64 = 0.72;
/// Below this many words a language's diversity numbers are left out.
pub const MIN_WORDS: usize = 200;
/// Signature words shown per side.
const SIGNATURES_ME: usize = 8;
const SIGNATURES_OTHERS: usize = 6;
/// A signature word is used at least this often by its side.
const SIGNATURE_MIN: u32 = 3;
/// …and its log-odds z-score is at least this (p < .05, two-sided).
const SIGNATURE_Z: f64 = 1.96;

pub const FILLERS: [&str; 14] = [
    "halt",
    "quasi",
    "sozusagen",
    "irgendwie",
    "eigentlich",
    "genau",
    "äh",
    "ähm",
    "like",
    "basically",
    "actually",
    "literally",
    "uh",
    "um",
];

const I_WORDS: [&str; 9] = [
    "ich", "mich", "mir", "mein", "meine", "i", "me", "my", "mine",
];

const STOP_DE: &str = "aber alle allem allen aller alles als also am an andere anderen auch auf aus bei beim bin bis bist da dabei damit dann das dass dem den denn der des dich die dies diese diesem diesen dieser dieses dir doch dort du durch ein eine einem einen einer eines er es etwas euch für gegen gibt habe haben hat hatte hätte hier hin ich ihm ihn ihnen ihr ihre im in ins ist ja jetzt kann kannst kein keine können könnte man mal mehr mein meine mich mir mit muss müssen nach nicht nichts noch nur ob oder ohne schon sehr sein seine sich sie sind so solche soll sollte sondern um und uns unser unter vom von vor war waren was weil wenn wer werden wie wieder will wir wird wo würde zu zum zur über okay ok ne nee jo ah oh hm mhm";
const STOP_EN: &str = "a about after all also am an and any are as at be because been but by can could did do does doing don't for from had has have having he her here him his how i if in into is it it's its just let's me more my no not now of on one or our out so some such than that that's the their them then there these they this those to too up us very was we were what when where which who why will with would yeah yes you your okay ok oh uh";

fn stop(lang: Lang) -> &'static HashSet<&'static str> {
    static DE: OnceLock<HashSet<&'static str>> = OnceLock::new();
    static EN: OnceLock<HashSet<&'static str>> = OnceLock::new();
    match lang {
        Lang::De => DE.get_or_init(|| STOP_DE.split_whitespace().collect()),
        Lang::En => EN.get_or_init(|| STOP_EN.split_whitespace().collect()),
    }
}

fn common(lang: Lang) -> &'static HashSet<String> {
    static DE: OnceLock<HashSet<String>> = OnceLock::new();
    static EN: OnceLock<HashSet<String>> = OnceLock::new();
    let (cell, bytes): (_, &[u8]) = match lang {
        Lang::De => (&DE, include_bytes!("../data/common-de.txt.gz")),
        Lang::En => (&EN, include_bytes!("../data/common-en.txt.gz")),
    };
    cell.get_or_init(|| {
        let mut text = String::new();
        let _ = flate2::read::GzDecoder::new(bytes).read_to_string(&mut text);
        text.lines().map(str::to_string).collect()
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    De,
    En,
}

/// Lowercased words: letters, with ' or - inside ("E-Mail", "don't").
pub fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = text.chars().collect();
    for (k, &c) in chars.iter().enumerate() {
        let inner = matches!(c, '\'' | '’' | '-')
            && !cur.is_empty()
            && chars.get(k + 1).is_some_and(|n| n.is_alphabetic());
        if c.is_alphabetic() || inner {
            cur.extend(c.to_lowercase());
            if c == '’' {
                cur.pop();
                cur.push('\'');
            }
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The language whose function words the turn has more of (German on a tie).
pub fn language(words: &[String]) -> Lang {
    let de = words
        .iter()
        .filter(|w| stop(Lang::De).contains(w.as_str()))
        .count();
    let en = words
        .iter()
        .filter(|w| stop(Lang::En).contains(w.as_str()))
        .count();
    if en > de {
        Lang::En
    } else {
        Lang::De
    }
}

/// MTLD, the mean of a forward and a backward pass. `None` below
/// [`MIN_WORDS`].
pub fn mtld(tokens: &[String]) -> Option<f64> {
    if tokens.len() < MIN_WORDS {
        return None;
    }
    fn pass<'a>(it: impl Iterator<Item = &'a String>, n: usize) -> f64 {
        let mut factors = 0.0;
        let mut types: HashSet<&str> = HashSet::new();
        let mut count = 0usize;
        let mut ttr = 1.0;
        for t in it {
            count += 1;
            types.insert(t.as_str());
            ttr = types.len() as f64 / count as f64;
            if ttr <= MTLD_TTR {
                factors += 1.0;
                types.clear();
                count = 0;
                ttr = 1.0;
            }
        }
        if count > 0 {
            factors += (1.0 - ttr) / (1.0 - MTLD_TTR);
        }
        if factors == 0.0 {
            n as f64
        } else {
            n as f64 / factors
        }
    }
    let f = pass(tokens.iter(), tokens.len());
    let b = pass(tokens.iter().rev(), tokens.len());
    Some((f + b) / 2.0)
}

/// Types seen plus Chao1's estimate of the unseen: f1² / (2·f2), or the
/// bias-corrected f1·(f1−1)/2 when no type was seen twice.
pub fn chao1(counts: &HashMap<String, u32>) -> f64 {
    let s = counts.len() as f64;
    let f1 = counts.values().filter(|&&c| c == 1).count() as f64;
    let f2 = counts.values().filter(|&&c| c == 2).count() as f64;
    if f2 > 0.0 {
        s + f1 * f1 / (2.0 * f2)
    } else {
        s + f1 * (f1 - 1.0).max(0.0) / 2.0
    }
}

/// One turn of a meeting: whose it is and what was said.
#[derive(Debug, Clone)]
pub struct Said<'a> {
    pub me: bool,
    pub text: &'a str,
}

/// One person (or everyone else) in one language.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct LangStats {
    pub lang: Option<Lang>,
    pub words: usize,
    /// Different word forms.
    pub types: usize,
    /// Types plus the estimated unseen (Chao1), a floor for this context.
    pub types_estimated: usize,
    /// MTLD, rounded to one decimal; null under [`MIN_WORDS`] words.
    pub mtld: Option<f64>,
    /// Share of content words not in the common-word list, in percent.
    pub rare_percent: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Side {
    pub words: usize,
    /// Per language with at least [`MIN_WORDS`] words, most words first.
    pub languages: Vec<LangStats>,
    /// "ich"/"I" and its forms per 1,000 words.
    pub i_per_1000: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Signature {
    pub word: String,
    pub count: u32,
    /// The weighted log-odds z-score (Monroe et al. 2008); positive: the
    /// person's, negative: the others'.
    pub z: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Filler {
    pub word: String,
    pub me_per_1000: f64,
    pub others_per_1000: f64,
}

/// What [`analyze`] counted.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Vocabulary {
    pub me: Side,
    /// Everyone else in the same meetings, pooled.
    pub others: Side,
    /// Words the person uses more than the others, strongest first.
    pub signature_me: Vec<Signature>,
    /// Words the others use more than the person.
    pub signature_others: Vec<Signature>,
    pub fillers: Vec<Filler>,
    /// How it was counted, for the reader (and the model).
    pub method: String,
}

const METHOD: &str = "Counted on the Mac without a language model: lowercased word forms (no lemmas), language per turn by function words, MTLD (McCarthy & Jarvis 2010), Chao1 for the unseen, rare = content word with Zipf < 3 in wordfreq, signature words by weighted log-odds with an informative Dirichlet prior (Monroe et al. 2008), the person vs everyone else in the same meetings. Speakers' names are left out.";

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

struct Pile {
    by_lang: HashMap<Lang, Vec<String>>,
    all: Vec<String>,
}

impl Pile {
    fn new() -> Self {
        Pile {
            by_lang: HashMap::new(),
            all: Vec::new(),
        }
    }
}

fn side(pile: &Pile) -> Side {
    let mut languages: Vec<LangStats> = pile
        .by_lang
        .iter()
        .filter(|(_, t)| t.len() >= MIN_WORDS)
        .map(|(&lang, tokens)| {
            let mut counts: HashMap<String, u32> = HashMap::new();
            for t in tokens {
                *counts.entry(t.clone()).or_default() += 1;
            }
            let content: Vec<&String> = tokens
                .iter()
                .filter(|t| !stop(lang).contains(t.as_str()) && !FILLERS.contains(&t.as_str()))
                .collect();
            let rare = content
                .iter()
                .filter(|t| !common(lang).contains(t.as_str()))
                .count();
            LangStats {
                lang: Some(lang),
                words: tokens.len(),
                types: counts.len(),
                types_estimated: chao1(&counts).round() as usize,
                mtld: mtld(tokens).map(round1),
                rare_percent: (!content.is_empty())
                    .then(|| round1(100.0 * rare as f64 / content.len() as f64)),
            }
        })
        .collect();
    languages.sort_by(|a, b| b.words.cmp(&a.words));
    let n = pile.all.len();
    let i = pile
        .all
        .iter()
        .filter(|w| I_WORDS.contains(&w.as_str()))
        .count();
    Side {
        words: n,
        languages,
        i_per_1000: if n == 0 {
            0.0
        } else {
            round1(1000.0 * i as f64 / n as f64)
        },
    }
}

/// Weighted log-odds with the pooled counts as an informative Dirichlet
/// prior; positive z: more the person's.
fn log_odds(me: &HashMap<String, u32>, others: &HashMap<String, u32>) -> Vec<Signature> {
    let n_me: f64 = me.values().map(|&v| v as f64).sum();
    let n_o: f64 = others.values().map(|&v| v as f64).sum();
    if n_me == 0.0 || n_o == 0.0 {
        return Vec::new();
    }
    let a0 = n_me + n_o;
    let words: HashSet<&String> = me.keys().chain(others.keys()).collect();
    let mut out = Vec::new();
    for w in words {
        let yi = *me.get(w).unwrap_or(&0) as f64;
        let yj = *others.get(w).unwrap_or(&0) as f64;
        let a = yi + yj;
        let d = ((yi + a) / (n_me + a0 - yi - a)).ln() - ((yj + a) / (n_o + a0 - yj - a)).ln();
        let var = 1.0 / (yi + a) + 1.0 / (yj + a);
        let z = d / var.sqrt();
        let count = if z > 0.0 { yi } else { yj } as u32;
        out.push(Signature {
            word: w.clone(),
            count,
            z: (z * 100.0).round() / 100.0,
        });
    }
    out.sort_by(|a, b| b.z.total_cmp(&a.z).then(a.word.cmp(&b.word)));
    out
}

/// Counts the person's words against everyone else's in the same
/// meetings. `names`: the speakers' names, left out of every count.
pub fn analyze(turns: &[Said], names: &[String]) -> Vocabulary {
    let skip: HashSet<String> = names.iter().flat_map(|n| words(n)).collect();
    let mut me = Pile::new();
    let mut others = Pile::new();
    for t in turns {
        let w: Vec<String> = words(t.text)
            .into_iter()
            .filter(|w| !skip.contains(w))
            .collect();
        if w.is_empty() {
            continue;
        }
        let lang = language(&w);
        let pile = if t.me { &mut me } else { &mut others };
        pile.by_lang
            .entry(lang)
            .or_default()
            .extend(w.iter().cloned());
        pile.all.extend(w);
    }
    let content = |p: &Pile| {
        let mut c: HashMap<String, u32> = HashMap::new();
        for (&lang, tokens) in &p.by_lang {
            for t in tokens {
                if !stop(lang).contains(t.as_str()) && t.chars().count() > 1 {
                    *c.entry(t.clone()).or_default() += 1;
                }
            }
        }
        c
    };
    let (cm, co) = (content(&me), content(&others));
    let odds = log_odds(&cm, &co);
    let signature_me = odds
        .iter()
        .filter(|s| s.z >= SIGNATURE_Z && s.count >= SIGNATURE_MIN)
        .take(SIGNATURES_ME)
        .cloned()
        .collect();
    let signature_others = odds
        .iter()
        .rev()
        .filter(|s| s.z <= -SIGNATURE_Z && s.count >= SIGNATURE_MIN)
        .take(SIGNATURES_OTHERS)
        .cloned()
        .collect();
    let rate = |p: &Pile, w: &str| {
        let n = p.all.len();
        if n == 0 {
            0.0
        } else {
            round1(1000.0 * p.all.iter().filter(|x| x.as_str() == w).count() as f64 / n as f64)
        }
    };
    let fillers = FILLERS
        .iter()
        .map(|w| Filler {
            word: w.to_string(),
            me_per_1000: rate(&me, w),
            others_per_1000: rate(&others, w),
        })
        .filter(|f| f.me_per_1000 > 0.0 || f.others_per_1000 > 0.0)
        .collect();
    Vocabulary {
        me: side(&me),
        others: side(&others),
        signature_me,
        signature_others,
        fillers,
        method: METHOD.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(s: &str) -> Vec<String> {
        words(s)
    }

    #[test]
    fn words_are_lowercased_forms() {
        assert_eq!(
            toks("Die E-Mail, don’t   ÄRGERN! 42 x-"),
            vec!["die", "e-mail", "don't", "ärgern", "x"]
        );
        assert_eq!(language(&toks("ich glaube das ist so")), Lang::De);
        assert_eq!(language(&toks("I think this is the one")), Lang::En);
    }

    #[test]
    fn mtld_of_a_repeated_word_and_of_all_new_words() {
        // One word repeated: TTR hits 0.5 at the second word, so each factor
        // is two words long (forward and backward alike).
        let same = vec!["ja".to_string(); 400];
        assert_eq!(mtld(&same), Some(2.0));
        // Every word new: no factor completes, MTLD is the length.
        let all: Vec<String> = (0..300).map(|k| format!("w{k}")).collect();
        assert_eq!(mtld(&all), Some(300.0));
        assert_eq!(mtld(&all[..199]), None);
        // A, B, A, B …: TTR is 0.667 (≤ 0.72) at word 3, so 133 factors
        // of three words and a last word with TTR 1.
        let ab: Vec<String> = (0..400)
            .map(|k| if k % 2 == 0 { "a" } else { "b" }.into())
            .collect();
        assert_eq!(mtld(&ab).map(|v| (v * 1000.0).round()), Some(3008.0));
    }

    #[test]
    fn chao1_estimates_the_unseen() {
        let c: HashMap<String, u32> = [
            ("a", 1),
            ("b", 1),
            ("c", 1),
            ("d", 1),
            ("e", 2),
            ("f", 2),
            ("g", 5),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        // 7 + 4² / (2·2) = 11
        assert_eq!(chao1(&c), 11.0);
        let none_twice: HashMap<String, u32> = [("a", 1), ("b", 1), ("c", 3)]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        // 3 + 2·1/2 = 4
        assert_eq!(chao1(&none_twice), 4.0);
    }

    #[test]
    fn the_common_word_lists_load() {
        assert!(common(Lang::De).contains("haus"));
        assert!(common(Lang::En).contains("house"));
        assert!(!common(Lang::De).contains("druckereiangebotsprüfung"));
        assert!(common(Lang::De).len() > 30_000 && common(Lang::En).len() > 20_000);
    }

    #[test]
    fn signature_words_fillers_and_rarity() {
        // Made-up meetings: "Mara" (me) says "quasi" and "bauteil" a lot,
        // the others "kunde" and "termin".
        let mine = "Das Bauteil ist quasi fertig, quasi wie das andere Bauteil, und die Fräskopfhalterung prüfe ich halt morgen.";
        let theirs =
            "Der Kunde braucht den Termin bis Freitag, der Kunde ruft morgen an wegen dem Termin.";
        let mut turns = Vec::new();
        for _ in 0..20 {
            turns.push(Said {
                me: true,
                text: mine,
            });
            turns.push(Said {
                me: false,
                text: theirs,
            });
        }
        turns.push(Said {
            me: false,
            text: "Danke Mara.",
        });
        let v = analyze(&turns, &["Mara Keller".into()]);
        let sig: Vec<&str> = v.signature_me.iter().map(|s| s.word.as_str()).collect();
        assert!(
            sig.contains(&"quasi") && sig.contains(&"bauteil"),
            "{sig:?}"
        );
        let theirs: Vec<&str> = v.signature_others.iter().map(|s| s.word.as_str()).collect();
        assert!(
            theirs.contains(&"kunde") && theirs.contains(&"termin"),
            "{theirs:?}"
        );
        assert!(!sig.contains(&"mara") && !theirs.contains(&"mara"));
        // 2 × "quasi" in 17 words, 20 times: 117.6 per 1,000.
        let quasi = v.fillers.iter().find(|f| f.word == "quasi").unwrap();
        assert_eq!((quasi.me_per_1000, quasi.others_per_1000), (117.6, 0.0));
        assert_eq!(v.me.words, 340);
        assert_eq!(v.me.i_per_1000, 58.8);
        let de = &v.me.languages[0];
        assert_eq!((de.lang, de.types), (Some(Lang::De), 14));
        assert!(de.mtld.is_some());
        // Of the 6 content words per turn (fillers and function words
        // aside), only "fräskopfhalterung" is not in the common list.
        assert_eq!(de.rare_percent, Some(16.7));
    }
}
