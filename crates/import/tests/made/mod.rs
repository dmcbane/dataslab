//! Writes small PDFs the way the two sites do, with made-up characters.

use lopdf::content::{Content, Operation};
use lopdf::{Document, Object, Stream, dictionary, text_string};

/// As SWN Freebooter prints it.
pub const PAGE: &str = "\
Test Spy
Class: Adventurer (Psychic/Warrior) Level: 3
Origin: Human Background: Criminal
Homeworld: - Languages: Trade-talk, Test-speak
Goal: - Find out whether STR is a word. - See the
Skills: of others
STR 10 +0
DEX 12 +0
CON 14 +1
INT 14 +1
WIS 14 +1
CHA 7 -1
HP 24 (13 rerolls)
AC 15 vs TL3 weapons
AC 16 vs TL4+ melee weapons & firearms
Move 10m (Unencumbered)
Base Attack +2
System Strain max 14, permanent 1
Saving Throws:
Physical 12
Evasion 12
Mental 12
Non-standard method: Attribute scores were assigned as desired.
Class Abilities: Restricted Psychic disciplines and techniques, plus possess an Effort score.
Skills: Connect-0, Heal-1, Notice-1, Punch-0
Foci: Alert-1, Psychic Training-1, Unarmed Combatant-1
Psychic Disciplines & Techniques: Telepathy-1 (Telepathic Contact-1, Facile Mind-1)
Effort: 4
Equipment
Readied: Backpack (TL 4), 2 x Thermal Knife, Woven Body Armor, Rope, 20 meters (TL 0)
Stowed: 3 x Lazarus Patch, Low-light Goggles, Lucky coin, 2 x Odd Thing
Cached: -
Credits: $40,075
Readied Items: 4 (Unencumbered: up to 5, Light Enc: up to 7, Heavy Enc.: up to 9)
Stowed Items: 7 (Unencumbered: up to 10, Light Enc: up to 14, Heavy Enc.: up to 18)
Armor
AC 15 vs low-tech (TL3 or lower) weapons: Readied Woven Body Armor gives base AC 15
Foci
Alert: A description, with Credits: $1 and Goal: none in it.";

fn bytes(mut document: Document) -> Vec<u8> {
    let mut all = Vec::new();
    document.save_to(&mut all).unwrap();
    all
}

/// A PDF with one page for each of `pages`, and no fields.
fn document(pages: Vec<Content<Vec<Operation>>>) -> Document {
    let mut document = Document::with_version("1.5");
    let parent = document.new_object_id();
    let font = document.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let kids: Vec<Object> = (pages.into_iter())
        .map(|content| {
            let content = Stream::new(dictionary! {}, content.encode().unwrap());
            let content = document.add_object(content);
            let page = document.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => parent,
                "Contents" => content,
                "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
                "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
            });
            page.into()
        })
        .collect();
    let count = kids.len() as i64;
    let tree = dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count };
    document.objects.insert(parent, tree.into());
    let catalog = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => parent });
    document.trailer.set("Root", catalog);
    document
}

/// Where a line may break: after spaces and slashes, and after hyphens between letters.
fn words(line: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let all: Vec<char> = line.chars().collect();
    for (at, c) in all.iter().enumerate() {
        words.last_mut().unwrap().push(*c);
        let letter = |at: usize| all.get(at).is_some_and(|c| c.is_alphabetic());
        if matches!(c, ' ' | '/') || (*c == '-' && at > 0 && letter(at - 1) && letter(at + 1)) {
            words.push(String::new());
        }
    }
    words
}

/// Each word is written by itself, with a space if the line goes on.
pub fn printed(pages: &[&str]) -> Vec<u8> {
    let page = |text: &&str| {
        let mut operations = Vec::new();
        for (row, line) in text.lines().enumerate() {
            for word in words(line) {
                operations.extend([
                    Operation::new("BT", vec![]),
                    Operation::new("Tf", vec!["F1".into(), 10.into()]),
                    Operation::new("Td", vec![50.into(), (800 - 12 * row as i64).into()]),
                    Operation::new("Tj", vec![Object::string_literal(word.as_str())]),
                    Operation::new("ET", vec![]),
                ]);
            }
        }
        Content { operations }
    };
    bytes(document(pages.iter().map(page).collect()))
}

/// A form with these fields. Those whose name has a dot are inside another field.
pub fn form(fields: &[(&str, &str)]) -> Vec<u8> {
    let mut document = document(vec![Content { operations: vec![] }]);
    let all: Vec<Object> = (fields.iter())
        .map(|(name, value)| {
            let value = text_string(value);
            let field = match name.split_once('.') {
                None => dictionary! {
                    "FT" => "Tx", "T" => text_string(name), "V" => value,
                },
                // The value of a field counts for its kids, and those without a name are only places on the page.
                Some((outer, "")) => {
                    let place = document.add_object(dictionary! { "Subtype" => "Widget" });
                    dictionary! {
                        "FT" => "Tx", "T" => text_string(outer), "V" => value, "Kids" => vec![place.into()],
                    }
                }
                Some((outer, inner)) => {
                    let inner = document.add_object(dictionary! {
                        "FT" => "Tx", "T" => text_string(inner), "V" => value,
                    });
                    dictionary! { "T" => text_string(outer), "Kids" => vec![inner.into()] }
                }
            };
            document.add_object(field).into()
        })
        .collect();
    let form = document.add_object(dictionary! { "Fields" => all });
    document.catalog_mut().unwrap().set("AcroForm", form);
    bytes(document)
}
