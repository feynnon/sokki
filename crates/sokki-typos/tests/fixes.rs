//! Made-up sentences, the phone's tables and the Mac word lists.
use std::path::Path;

fn typos() -> sokki_typos::Typos {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    sokki_typos::Typos::load(
        &root.join("../../mobile/keyboard/src/main/assets/sokki"),
        &root.join("data"),
    )
    .unwrap()
}

fn fixed(t: &sokki_typos::Typos, text: &str) -> Vec<(String, String)> {
    t.fixes(text)
        .into_iter()
        .map(|f| (f.typed, f.fix))
        .collect()
}

#[test]
fn fixes_swapped_letters_in_both_languages() {
    let t = typos();
    let got = fixed(
        &t,
        "Ich habe das nihct gesehen. I think the plan wroks. Ich hbae keine Zeit.",
    );
    assert!(got.contains(&("nihct".into(), "nicht".into())), "{got:?}");
    assert!(got.contains(&("wroks".into(), "works".into())), "{got:?}");
    assert!(got.contains(&("hbae".into(), "habe".into())), "{got:?}");
}

#[test]
fn leaves_real_words_names_and_mixed_language_alone() {
    let t = typos();
    for text in [
        "Das Meeting ist morgen um zehn.",
        "Kannst du das Deployment heute machen?",
        "Qwen and Ollama run locally.",
        "Das ist echt geil.",
    ] {
        assert!(fixed(&t, text).is_empty(), "{text}: {:?}", fixed(&t, text));
    }
}

#[test]
fn keeps_offsets_in_chars() {
    let t = typos();
    let text = "Grüße, wir müssen nihct warten.";
    let f = t.fixes(text);
    let start = f.iter().find(|x| x.typed == "nihct").unwrap().start;
    assert_eq!(
        text.chars().skip(start).take(5).collect::<String>(),
        "nihct"
    );
}

#[test]
fn english_nouns_keep_lower_case_after_an() {
    // Robin, 26.11.2026: "option" became "Option" in an English sentence
    let t = typos();
    for s in [
        "pick an option and go",
        "there is an option here",
        "you have an option",
        "an apple a day",
    ] {
        assert_eq!(fixed(&t, s), vec![], "{s}");
    }
    assert_eq!(
        fixed(&t, "Die option ist gut"),
        vec![("option".into(), "Option".into())]
    );
}

#[test]
fn english_after_in_stays_english() {
    // Robin, 26.11.2026: "in these cases" became "in These cases", and "Justt" was left
    let t = typos();
    assert_eq!(
        fixed(&t, "I guess leaving as typed is ok in these cases"),
        vec![]
    );
    assert_eq!(
        fixed(&t, "Justt now in typing"),
        vec![("Justt".into(), "Just".into())]
    );
    assert_eq!(
        fixed(&t, "Das steht in der these"),
        vec![("these".into(), "These".into())]
    );
}

#[test]
fn correct_long_compounds_stay_as_typed() {
    // 26.11.2026, edited German text: compound repair took a Bloom filter's false "common word"
    let t = typos();
    for s in [
        "Die Schiffe haben Gasturbinenantriebe.",
        "Der Medienentwicklungsplan kommt.",
    ] {
        assert_eq!(fixed(&t, s), vec![], "{s}");
    }
}

#[test]
fn neighbours_follow_the_keyboard_in_use() {
    // QWERTY has y next to t and u; the phone's QWERTZ has it next to x
    let mut t = typos();
    let text = "She is expected to plau tonight. That was a loy of work.";
    assert!(fixed(&t, text).is_empty(), "{:?}", fixed(&t, text));
    t.set_keyboard(&["qwertyuiop", "asdfghjkl", "zxcvbnm"]);
    let got = fixed(&t, text);
    assert!(got.contains(&("plau".into(), "play".into())), "{got:?}");
    assert!(got.contains(&("loy".into(), "lot".into())), "{got:?}");
}

#[test]
fn british_spellings_are_words() {
    // with QWERTY keys s and z are neighbours: optimised read as a typo of optimized
    let mut t = typos();
    t.set_keyboard(&["qwertyuiop", "asdfghjkl", "zxcvbnm"]);
    let text = "We optimised the page, organised the files and analysed it.";
    assert!(fixed(&t, text).is_empty(), "{:?}", fixed(&t, text));
}

#[test]
fn a_word_two_slips_from_a_common_one_is_fixed() {
    let t = typos();
    let got = fixed(&t, "Das hat gestern gut fuktionirt.");
    assert_eq!(got, vec![("fuktionirt".into(), "funktioniert".into())]);
}

#[test]
fn a_typo_of_the_users_own_word_becomes_that_word() {
    // a made-up company name from the user's Vocabulary, one swap away
    let mut t = typos();
    t.set_keyboard(&["qwertyuiop", "asdfghjkl", "zxcvbnm"]);
    let text = "Morgen rufe ich bei Zenrtix an.";
    assert!(fixed(&t, text).is_empty(), "{:?}", fixed(&t, text));
    t.lexicon.set_personal(["Zentrix".to_string()]);
    t.lexicon.set_targets(["Zentrix".to_string()]);
    assert_eq!(fixed(&t, text), vec![("Zenrtix".into(), "Zentrix".into())]);
    assert!(fixed(&t, "Morgen rufe ich bei Zentrix an.").is_empty());
}

#[test]
fn a_typo_of_a_hand_added_german_word_becomes_that_word() {
    // extra-de.txt: the frequency table lacks Transkripten
    let mut t = typos();
    t.set_keyboard(&["qwertyuiop", "asdfghjkl", "zxcvbnm"]);
    let got = fixed(&t, "Ich arbeite mit den Transkripetn von gestern.");
    assert_eq!(got, vec![("Transkripetn".into(), "Transkripten".into())]);
}

#[test]
fn a_common_web_typo_no_dictionary_has_is_fixed() {
    // The frequency table comes from web text, where "nciht" and "teh" are common enough
    // (zipf 3.25) to pass as words. Neither dictionary has them. 30 Nov 2026.
    let mut t = typos();
    t.set_keyboard(&["qwertyuiop", "asdfghjkl", "zxcvbnm"]);
    for (text, typed, fix) in [
        ("Das geht nciht so.", "nciht", "nicht"),
        ("Nciht heute.", "Nciht", "Nicht"),
        ("Ich bin nciht sicher.", "nciht", "nicht"),
        ("I think teh plan works.", "teh", "the"),
    ] {
        assert_eq!(fixed(&t, text), vec![(typed.into(), fix.into())], "{text}");
    }
    // a word the table knows and no dictionary has, without a much more common twin, stays
    for text in ["Das ist öffentlich.", "Er kauft Bitcoin."] {
        assert!(fixed(&t, text).is_empty(), "{text}: {:?}", fixed(&t, text));
    }
}

#[test]
fn shift_held_one_letter_too_long_is_fixed() {
    let t = typos();
    let got = fixed(
        &t,
        "Die UNterlagen kommen morgen. Ich habe die mInuten gezählt.",
    );
    assert!(
        got.contains(&("UNterlagen".into(), "Unterlagen".into())),
        "{got:?}"
    );
    assert!(
        got.contains(&("mInuten".into(), "Minuten".into())),
        "{got:?}"
    );
    // abbreviations in the plural and brands spelled that way stay
    for text in [
        "Wir reden mit drei VCs.",
        "Die IDs fehlen.",
        "Mein iPhone ist leer.",
    ] {
        assert!(fixed(&t, text).is_empty(), "{text}: {:?}", fixed(&t, text));
    }
    let mut off = typos();
    off.rules.shift_slip = false;
    assert!(fixed(&off, "Die UNterlagen kommen morgen.").is_empty());
}

#[test]
fn english_verbs_in_german_form_are_words() {
    let t = typos();
    for w in [
        "shippen",
        "mergen",
        "gemerged",
        "leveragen",
        "revoken",
        "tagge",
        "droppt",
    ] {
        assert!(t.english_word(w), "{w}");
        assert!(t.is_word(w), "{w}");
    }
    // a tripled letter is a typo, not bit-t-te; German words and typos aren't English
    for w in ["bittte", "morgen", "Nachrichten", "erwratet"] {
        assert!(!t.english_word(w), "{w}");
    }
    let got = fixed(&t, "Kannst du das heute mergen und shippen?");
    assert!(got.is_empty(), "{got:?}");
}

#[test]
fn a_built_typo_of_a_much_more_common_word_is_fixed() {
    let t = typos();
    let got = fixed(&t, "Das habe ich nicht erwratet.");
    assert!(
        got.contains(&("erwratet".into(), "erwartet".into())),
        "{got:?}"
    );
    let mut off = typos();
    off.rules.near_common = false;
    assert!(fixed(&off, "Das habe ich nicht erwratet.").is_empty());
}

#[test]
fn a_letter_slipped_across_a_space_goes_back() {
    let t = typos();
    let got = fixed(&t, "Ich glaube wi rhaben das. Look at th emac now.");
    assert!(
        got.contains(&("wi rhaben".into(), "wir haben".into())),
        "{got:?}"
    );
    assert!(
        got.contains(&("th emac".into(), "the mac".into())),
        "{got:?}"
    );
    // a typo of the second word alone stays that ("an dne" is "an den")
    assert_eq!(t.boundary_slip("an", "dne", Some("den")), None);
    assert_eq!(t.boundary_slip("an", "den", None), None);
}

#[test]
fn irgend_short_forms_are_words() {
    let t = typos();
    for text in [
        "Kannst du iwas machen?",
        "Das ist iwie komisch.",
        "Iwo liegt das.",
    ] {
        assert!(fixed(&t, text).is_empty(), "{text}: {:?}", fixed(&t, text));
    }
}

#[test]
fn own_words_are_not_habitual_typos() {
    let t = typos();
    assert!(t.own_word("zorbix"));
    assert!(!t.own_word("cih") && !t.own_word("nicht") && !t.own_word("tracken"));
}

#[test]
fn the_typed_word_itself_is_no_fix() {
    let t = typos();
    let got = fixed(&t, "Ich weiß, was das heißt.");
    assert!(got.iter().all(|(a, b)| a != b), "{got:?}");
}

#[test]
fn a_word_cut_off_after_its_umlaut_is_finished() {
    let mut t = typos();
    let got = fixed(&t, "Das ist fü dich.");
    assert!(got.contains(&("fü".into(), "für".into())), "{got:?}");
    // a word stays a word, and so do the user's own
    assert_eq!(t.last_letter("Das"), None);
    assert_eq!(t.last_letter("Menü"), None);
    // nor a name in mid-sentence
    assert!(fixed(&t, "Ich treffe Frau Fü morgen.").is_empty());
    // short forms and names without an umlaut at the end stay
    for w in ["nich", "seh", "kla", "Muc", "pleas"] {
        assert_eq!(t.last_letter(w), None, "{w}");
    }
    // the user's own word stays, also with a capital where a sentence starts
    t.lexicon.set_personal(["fü".to_string()]);
    assert!(fixed(&t, "Das ist fü dich.").is_empty());
    assert!(fixed(&t, "Fü dich ist das.").is_empty());
    t.lexicon.set_personal([]);
    t.rules.last_letter = false;
    assert!(fixed(&t, "Das ist fü dich.").is_empty());
}

#[test]
fn a_letter_leaves_only_a_word_that_isnt_one() {
    let mut t = typos();
    t.rules.boundary_giver = true;
    // "the" is a word: "abou the" is about the, not "about he"
    assert_eq!(t.boundary_slip("abou", "the", None), None);
    assert_eq!(
        t.boundary_slip("wi", "rhaben", None),
        Some(("wir".into(), "haben".into()))
    );
    t.rules.boundary_giver = false;
    assert_eq!(
        t.boundary_slip("abou", "the", None),
        Some(("about".into(), "he".into()))
    );
}

/// Robin, 10.12.2026: "chacne" in an English sentence must become "chance", not the German
/// "Chance"; English also lists names (More), so a word typed in lower case stays lower case.
#[test]
fn a_fix_takes_the_spelling_of_the_sentence_language() {
    let mut t = typos();
    let en = fixed(
        &t,
        "there is a good chacne that it works. I want one omore try.",
    );
    assert!(en.contains(&("chacne".into(), "chance".into())), "{en:?}");
    assert!(en.contains(&("omore".into(), "more".into())), "{en:?}");
    let de = fixed(&t, "Das ist eine gute chacne für uns.");
    assert!(de.contains(&("chacne".into(), "Chance".into())), "{de:?}");
    t.rules.sentence_spelling = false;
    let before = fixed(&t, "there is a good chacne that it works.");
    assert!(
        before.contains(&("chacne".into(), "Chance".into())),
        "{before:?}"
    );
}

/// A form the web never writes, one slip from a common word, is fixed with a smaller share
/// (`Rules::bold_nonword`); real words and names stay.
#[test]
fn a_non_word_the_web_never_writes_is_fixed_more_boldly() {
    let mut t = typos();
    let text = "The proceses are slow. Please adust the volume.";
    let got = fixed(&t, text);
    assert!(
        got.contains(&("proceses".into(), "processes".into())),
        "{got:?}"
    );
    assert!(got.contains(&("adust".into(), "adjust".into())), "{got:?}");
    assert!(fixed(&t, "Qwen and Ollama run locally.").is_empty());
    t.rules.bold_nonword = false;
    t.rules.double_letter = false; // it fixes "proceses" too
    let before = fixed(&t, text);
    assert!(!before.iter().any(|f| f.0 == "proceses"), "{before:?}");
}

/// One letter of a double left out (`Rules::double_letter`), also where the web or an ending makes
/// the form look like a word; stretched words, short words and real words stay.
#[test]
fn a_letter_missing_from_a_double_comes_back() {
    let mut t = typos();
    let text = "Das solte ein bischen helfen. Du kanst gehen.";
    let want = [
        ("solte", "sollte"),
        ("bischen", "bisschen"),
        ("kanst", "kannst"),
    ];
    let got = fixed(&t, text);
    for (a, b) in want {
        assert!(got.contains(&(a.into(), b.into())), "{a}: {got:?}");
    }
    for text in [
        "Das ist seeehr gut.",
        "Wir wollen den Plan mergen und shippen.",
        "Das ist küs und fertig.",
        "Ich habe Frau Kanst gestern gesehen.", // a name, not "Kannst"
        "Ich treffe Frau Hamer morgen.",
        "Der Hase und die Rose waren im Hof.",
    ] {
        assert!(fixed(&t, text).is_empty(), "{text}: {:?}", fixed(&t, text));
    }
    // the user's own word stays, in any case
    t.lexicon.set_personal(["Kanst".to_string()]);
    assert!(fixed(&t, "Du kanst gehen.").is_empty());
    t.lexicon.set_personal([]);
    // the last letter counts too
    let end = fixed(&t, "Das wird irgendwan fertig.");
    assert!(
        end.contains(&("irgendwan".into(), "irgendwann".into())),
        "{end:?}"
    );
    t.rules.double_letter = false;
    let before = fixed(&t, text);
    for (a, _) in want {
        assert!(!before.iter().any(|f| f.0 == a), "{a}: {before:?}");
    }
}

/// A form that passes for a word (the web or a German ending makes it look like one) is only ever
/// replaced by the word with its letter doubled, never by another word one slip away.
#[test]
fn a_known_form_only_gets_its_letter_doubled() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let on = typos();
    let mut off = typos();
    off.rules.double_letter = false;
    let mut tried = 0;
    for list in ["data/lexicon-de.txt", "data/lexicon-en.txt"] {
        for word in std::fs::read_to_string(root.join(list)).unwrap().lines() {
            let c: Vec<char> = sokki_typos::fold(word).chars().collect();
            if on.zipf(word) < 4.5 {
                continue;
            }
            for i in (1..c.len()).filter(|&i| c[i] == c[i - 1]) {
                let form: String = [&c[..i], &c[i + 1..]].concat().iter().collect();
                if !on.is_word(&form) {
                    continue;
                }
                tried += 1;
                // after "eine", "groses" is likelier "grosse" than "grosses": it stays
                let (a, b) = (
                    on.correction(&form, &["eine"], None),
                    off.correction(&form, &["eine"], None),
                );
                if a == b {
                    continue;
                }
                let got = sokki_typos::fold(a.as_deref().unwrap_or(&form));
                let undoubled = (1..got.chars().count()).any(|j| {
                    let g: Vec<char> = got.chars().collect();
                    g[j] == g[j - 1]
                        && [&g[..j], &g[j + 1..]].concat().iter().collect::<String>() == form
                });
                assert!(undoubled, "{form}: {a:?}, without the rule {b:?}");
            }
        }
    }
    assert!(tried > 100, "{tried}");
}
