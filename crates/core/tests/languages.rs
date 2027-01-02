//! What the rules say, in English and in others.

use dataslab_core::language::Language;
use dataslab_core::said::{Joint, Said, book, list, word};
use dataslab_core::{Attribute, say, say_n};
use serde_json::{from_value, json, to_value};

fn german() -> Language {
    let words = json!({
        "Needs {what}": "Braucht {what}", " or ": " oder ", " and ": " und ", "Strength": "Stärke",
        "{n} point left | {n} points left": { "one": "Noch {n} Punkt", "other": "Noch {n} Punkte" },
    });
    Language::new("de", from_value(words).unwrap())
}

#[test]
fn a_sentence_is_its_english_text_and_keeps_its_parts() {
    let most = 4;
    let said = say!(
        "{skill} can't rise above {most}",
        skill = book("Baking"),
        most
    );
    assert_eq!(said, "Baking can't rise above 4");
    assert!(said.contains("above 4"));
    let sent = to_value(&said).unwrap();
    assert_eq!(
        sent,
        json!({
            "english": "Baking can't rise above 4",
            "template": "{skill} can't rise above {most}",
            "args": { "skill": { "name": "Baking" }, "most": 4 },
        })
    );
    let back: Said = from_value(sent).unwrap();
    assert_eq!(back.args(), said.args());
    assert_eq!(back.template(), said.template());
}

#[test]
fn what_was_stored_as_plain_english_is_still_read() {
    let old: Said = from_value(json!("Used up Lazarus patch")).unwrap();
    assert_eq!(old, "Used up Lazarus patch");
    assert_eq!(german().said(&old), "Used up Lazarus patch");
    assert!(from_value::<Said>(json!({ "template": "No English" })).is_err());
}

#[test]
fn parts_are_never_read_again() {
    let odd = "{most}";
    let inner = say!("a {odd} thing", odd);
    let all = list([word("Strength"), inner.into()], Joint::Or);
    assert_eq!(
        say!("Needs {all}: {rest}", all, rest = ""),
        "Needs Strength or a {most} thing: "
    );
}

#[test]
fn lists_have_their_own_word_before_the_last() {
    let of = |names: &[&str]| Said::of(list(names.iter().copied(), Joint::And));
    assert_eq!(of(&[]), "");
    assert_eq!(of(&["1"]), "1");
    assert_eq!(of(&["1", "2", "3"]), "1, 2 and 3");
    assert_eq!(german().said(&of(&["1", "2", "3"])), "1, 2 und 3");
    let sentences = Said::of(list(["One", "Two"], Joint::Sentences));
    assert_eq!(sentences, "One. Two");
}

#[test]
fn sentences_are_translated_with_their_parts() {
    let what = list([book("Baking"), word("Strength")], Joint::Or);
    let said = say!("Needs {what}", what);
    assert_eq!(german().said(&said), "Braucht Baking oder Stärke");
    assert_eq!(Language::default().said(&said), "Needs Baking or Strength");
    assert_eq!(german().said(&Said::of(Attribute::Strength)), "Stärke");
    // It hasn't got everything.
    assert_eq!(
        german().said(&say!("Not there: {n}", n = 2)),
        "Not there: 2"
    );
}

#[test]
fn one_and_many_have_their_own_sentence() {
    let left = |n: i32| say_n!(n, "{n} point left", "{n} points left");
    assert_eq!(
        [left(0), left(1), left(2)],
        ["0 points left", "1 point left", "2 points left"]
    );
    let german = german();
    assert_eq!(
        [1, 3].map(|n| german.said(&left(n))),
        ["Noch 1 Punkt", "Noch 3 Punkte"]
    );
    let words = json!({ "{n} point left | {n} points left": { "one": "{n} point", "other": "{n} points" } });
    let french = Language::new("fr", from_value(words).unwrap());
    assert_eq!(french.said(&left(0)), "0 point");
}

#[test]
fn the_marked_language_shows_what_can_be_translated() {
    let marked = Language::marked();
    assert_eq!(marked.t("Skill"), "⟦Skill⟧");
    assert_eq!(marked.t(""), "");
    assert_eq!(marked.said(&Said::untranslated("As it is")), "As it is");
    assert_eq!(
        marked.said(&say!("Needs {what}", what = word("Strength"))),
        "⟦Needs ⟦Strength⟧⟧"
    );
    assert_eq!(marked.said(&Said::of(book("Baking"))), "⟦Baking⟧");
    assert_eq!(marked.said(&Said::of("typed")), "typed");
}
