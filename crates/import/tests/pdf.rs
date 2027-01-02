//! Reads made-up sheets. Numbers that are compared are worked out by hand from the book.

mod made;

use std::sync::LazyLock;

use dataslab_content::built_in;
use dataslab_core::advance::{Points, Start};
use dataslab_core::content::Content;
use dataslab_core::creation::ClassChoice;
use dataslab_core::play::Place;
use dataslab_core::snapshot::Snapshot;
use dataslab_import::{Error, Import, compare, from_pdf};
use made::{PAGE, form, printed};

static CONTENT: LazyLock<Content> =
    LazyLock::new(|| built_in().unwrap_or_else(|problems| panic!("{problems}")));

#[track_caller]
fn read(pdf: &[u8]) -> (Import, Snapshot) {
    let import = from_pdf(pdf, &CONTENT).unwrap();
    match import.start.clone() {
        Start::Snapshot(snapshot) => (import, snapshot),
        Start::Creation(_) => panic!("a PDF has no history"),
    }
}

fn differences(import: &Import) -> Vec<String> {
    (compare(&import.start, &import.claims, &CONTENT).into_iter())
        .map(|d| format!("{}: {}, {:?} {}", d.what, d.sheet, d.here, d.why))
        .collect()
}

fn skills(snapshot: &Snapshot) -> Vec<String> {
    let skills = snapshot.skills.iter();
    skills
        .map(|(name, level)| format!("{name}-{level}"))
        .collect()
}

fn foci(snapshot: &Snapshot) -> Vec<String> {
    let of = |skill: &Option<String>| skill.as_ref().map_or(String::new(), |s| format!(" {s}"));
    (snapshot.foci.iter())
        .map(|focus| format!("{}-{}{}", focus.name, focus.level, of(&focus.skill)))
        .collect()
}

/// Such as "2 Small advanced weapon (Lucky knife)".
fn items(snapshot: &Snapshot) -> Vec<String> {
    (snapshot.items.iter())
        .map(|item| match &item.called {
            None => format!("{} {}", item.count, item.name),
            Some(called) => format!("{} {} ({called})", item.count, item.name),
        })
        .collect()
}

fn left_out(import: &Import) -> Vec<String> {
    let left_out = import.left_out.iter();
    left_out
        .map(|e| format!("{}: {}", e.label, e.text))
        .collect()
}

/// As swncharactercreator.com fills it in.
const SITE: &[(&str, &str)] = &[
    ("Name", "Test Courier"),
    ("Level", "1"),
    ("Class", "Adventurer"),
    ("Class Details", "Expert/Psychic"),
    ("Background", "Politician"),
    ("Species", "Human"),
    ("Homeworld", "Testworld"),
    ("Current Goals", "Deliver it"),
    ("Strength Score", "14"),
    ("Strength Mod", "+1"),
    ("Dexterity Score", "14"),
    ("Dexterity Modifier", "+1"),
    ("Constitution Score", "13"),
    ("Constitution Modifier", "+0"),
    ("Intelligence Score", "12"),
    ("Intelligence Modifier", "+0"),
    ("Wisdom Score", "7"),
    ("Wisdom Modifier", "\u{2212}1"),
    ("Charisma Score", "9"),
    ("Charisma Modifier", "+0"),
    ("Physical Save", "14"),
    ("Evasion Save", "13"),
    ("Mental Save", "15"),
    ("Base Attack Bonus", "+0"),
    ("Max Hit Points", "6"),
    ("Max Effort", "1"),
    ("Max System Strain", "13"),
    ("Connect Skill", "1"),
    ("Talk Skill", "0"),
    ("Telepathy Skill", "0"),
    (
        "Focus 1",
        "DIE HARD: Gain 2 extra hit points at each level.",
    ),
    ("Focus 1 Level", "1"),
    (
        "Focus 2",
        "CONNECTED: Connect +1. Much more about Die Hard friends.",
    ),
    ("Focus 2 Level", "1"),
    (
        "Technique 1",
        "TELEPATHY\nTelepathic Contact: Something about it. Transmit Thought: not this one.\nLevel-0: A basic contact.\n\n",
    ),
    ("AC 1", "14"),
    ("AC 2", "11"),
    ("Armor 1", "Armored vacc suit"),
    ("Armor 2", "Unarmored"),
    ("Weapon 1", "Laser rifle"),
    ("Weapon Bonus 1", "+0"),
    ("Weapon 2", "Knife"),
    ("Stowed Item 1", "Laser rifle"),
    ("Stowed Enc 1", "2"),
    ("Stowed Item 2", "Armored vacc suit"),
    ("Stowed Item 3", "Knife"),
    ("Stowed Item 4", "8 type A cells"),
    ("Stowed Item 5", "6 units of spare parts"),
    ("Stowed Item 6", "Backpack (TL0)"),
    ("Stowed Item 7", "Postech toolkit"),
    ("Free Equipment 1", "Compad"),
    ("Credits", "25 credits"),
    ("Noteworthy Achievements", ""),
];

#[test]
fn a_sheet_of_the_character_creator() {
    let (import, snapshot) = read(&form(SITE));
    assert_eq!(snapshot.name, "Test Courier");
    assert_eq!(snapshot.goal, "Deliver it");
    assert_eq!(snapshot.level, 1);
    assert_eq!(snapshot.class, Some(ClassChoice::ExpertPsychic));
    assert_eq!(snapshot.background.as_deref(), Some("Politician"));
    assert_eq!(snapshot.scores, [14, 14, 13, 12, 7, 9].map(Some));
    assert_eq!(snapshot.hit_points, Some(6));
    assert_eq!(snapshot.credits, Some(25));
    assert_eq!(skills(&snapshot), ["Connect-1", "Talk-0", "Telepathy-0"]);
    assert_eq!(foci(&snapshot), ["Die Hard-1", "Connected-1"]);
    assert_eq!(snapshot.techniques, ["Telepathic Contact"]);
    assert_eq!(
        items(&snapshot),
        [
            "1 Laser Rifle",
            "1 Armored Vacc Suit",
            "1 Small primitive weapon (Knife)",
            "8 Power cell, type A",
            "6 Spare parts",
            "1 Backpack (TL0)",
            "1 Toolkit/Postech (Postech toolkit)",
            "1 Compad",
        ]
    );
    assert_eq!(snapshot.notes, "Homeworld: Testworld\nSpecies: Human");
    assert_eq!(left_out(&import), ["Stowed Enc 1: 2", "Weapon Bonus 1: +0"]);
    // Everything else on the sheet is right.
    assert_eq!(
        differences(&import),
        ["Evasion save: 13, Some(14) 15 base - 1 Dexterity"]
    );
}

/// People type anything into the official form.
#[test]
fn a_form_filled_in_by_hand() {
    let (import, snapshot) = read(&form(&[
        ("Name", " Test Healer "),
        ("Level.", "2"),
        ("Class", "psychic"),
        ("Class Details", "Once an Expert gardener"),
        ("Background", "Lighthouse keeper"),
        ("Strength Score", "10"),
        ("Dexterity Score", "ten"),
        ("Constitution Score", "18"),
        ("Max System Strain", "2"),
        ("Base Attack Bonus", "0"),
        ("Biopsionics Skill", "1"),
        ("Telekinesis Skill", "0"),
        ("Shoot Skill", "1"),
        ("Fix Skill", "good"),
        ("Focus 1", "Psychic Training"),
        ("Focus 2", "Juggler"),
        (
            "Technique 1",
            "Biopsionics - Core Technique - Psychic Succor",
        ),
        ("Technique  9", "Biopsionics - Mastered Succor"),
        ("Technique 3", "Juggling"),
        ("Unspent Skill Points", "0"),
        ("Weapon 1", "Combat Rifle 1d12"),
        ("Stored Gear 1", "Lucky coin"),
        ("Credits", "1,100"),
        ("XP", "3"),
        ("Outer.Inner", "Something of their own"),
    ]));
    assert_eq!(snapshot.name, "Test Healer");
    assert_eq!(snapshot.level, 2);
    assert_eq!(snapshot.class, Some(ClassChoice::Psychic));
    assert_eq!(snapshot.background.as_deref(), Some("Lighthouse keeper"));
    assert_eq!(snapshot.scores[..3], [Some(10), None, Some(18)]);
    assert_eq!(snapshot.unspent, Some(Points::default()));
    assert_eq!(snapshot.boosts, None);
    assert_eq!(
        skills(&snapshot),
        ["Biopsionics-1", "Shoot-1", "Telekinesis-0"]
    );
    assert_eq!(foci(&snapshot), ["Psychic Training-1"]);
    assert_eq!(snapshot.techniques, ["Psychic Succor", "Mastered Succor"]);
    assert_eq!(items(&snapshot), ["1 Lucky coin", "1 Combat Rifle"]);
    assert_eq!(snapshot.credits, Some(1100));
    assert_eq!(
        snapshot.notes,
        "Class Details: Once an Expert gardener\nOuter.Inner: Something of their own\nXP: 3"
    );
    // What was expected to be something else isn't dropped in silence.
    assert_eq!(
        left_out(&import),
        [
            "Dexterity Score: ten",
            "Fix Skill: good",
            "Focus 2: Juggler",
            "Technique 3: Juggling",
        ]
    );
    assert_eq!(
        differences(&import),
        [
            "Attack bonus: 0, Some(1) 1 level",
            "System Strain: 2, Some(18) Constitution 18",
        ]
    );
}

/// Which kind they are isn't on the sheet, so it's asked for.
#[test]
fn saved_points_of_a_form() {
    let of = |class: &str| {
        let (import, snapshot) = read(&form(&[
            ("Name", "Test"),
            ("Strength Score", ""),
            ("Level", "3"),
            ("Class", class),
            ("Unspent Skill Points", "2"),
        ]));
        (snapshot.unspent.map(|p| p.general), left_out(&import))
    };
    assert_eq!(of("Warrior"), (Some(2), vec![]));
    let asked = vec!["Unspent Skill Points: 2".to_owned()];
    assert_eq!(of("Expert"), (None, asked));
}

/// Where a sheet says its things are.
fn places(snapshot: &Snapshot) -> Vec<Option<Place>> {
    snapshot.items.iter().map(|item| item.place).collect()
}

#[test]
fn a_form_says_where_things_are() {
    let (_, snapshot) = read(&form(&[
        ("Name", "Test"),
        ("Strength Score", "10"),
        ("Ready Item 1", "Compad"),
        ("Stowed Item 1", "Laser rifle"),
        ("Stowed Item 2", "Lift"),
        ("Stored Gear 1", "Metatool"),
        ("Free Equipment 1", "Lucky coin"),
        // Worn or wielded, whatever the other lists say.
        ("Weapon 1", "Laser rifle"),
        ("Armor 1", "Secure clothing"),
    ]));
    assert_eq!(
        places(&snapshot),
        [
            Some(Place::Readied),
            None,
            Some(Place::Stowed),
            Some(Place::Elsewhere),
            None,
            None,
        ]
    );
}

#[test]
fn a_sheet_of_freebooter() {
    let notes = "Skills\nNotice (Level 1): A description.\nNotes\nWorks for the\nother side.";
    let (import, snapshot) = read(&printed(&[PAGE, notes]));
    assert_eq!(snapshot.name, "Test Spy");
    assert_eq!(
        snapshot.goal,
        "- Find out whether STR is a word. - See the Skills: of others"
    );
    assert_eq!(snapshot.level, 3);
    assert_eq!(snapshot.class, Some(ClassChoice::PsychicWarrior));
    assert_eq!(snapshot.background.as_deref(), Some("Criminal"));
    assert_eq!(snapshot.scores, [10, 12, 14, 14, 14, 7].map(Some));
    assert_eq!(snapshot.hit_points, Some(24));
    assert_eq!(snapshot.credits, Some(40_075));
    assert_eq!(
        skills(&snapshot),
        ["Connect-0", "Heal-1", "Notice-1", "Punch-0", "Telepathy-1"]
    );
    assert_eq!(
        foci(&snapshot),
        ["Alert-1", "Psychic Training-1", "Unarmed Combatant-1"]
    );
    assert_eq!(snapshot.techniques, ["Telepathic Contact", "Facile Mind"]);
    assert_eq!(
        items(&snapshot),
        [
            "1 Backpack (TL4)",
            "2 Small advanced weapon (Thermal Knife)",
            "1 Woven Body Armor",
            "1 Rope, 20 meters (TL0)",
            "3 Lazarus patch",
            "1 Low-light goggles",
            "1 Lucky coin",
            "2 Odd Thing",
        ]
    );
    let (readied, stowed) = (Some(Place::Readied), Some(Place::Stowed));
    assert_eq!(
        places(&snapshot),
        [
            readied, readied, readied, readied, stowed, stowed, stowed, stowed
        ]
    );
    assert_eq!((snapshot.boosts, snapshot.unspent), (None, None));
    assert_eq!(
        snapshot.notes,
        "Origin: Human\nLanguages: Trade-talk, Test-speak\nPermanent System Strain: 1\n\
         Non-standard method: Attribute scores were assigned as desired.\nWorks for the other side."
    );
    assert_eq!(
        left_out(&import),
        [
            "HP: 13 rerolls",
            "AC vs TL3 weapons: 15",
            "Move: 10m (Unencumbered)",
            "Descriptions: weapons, foci, powers, equipment and skills, as they repeat the rules",
        ]
    );
    // The armor's 15, and Dexterity 12 adds nothing.
    assert_eq!(
        differences(&import),
        ["Armor class: 16, Some(15) 15 Woven Body Armor"]
    );
}

#[test]
fn a_freebooter_sheet_without_powers() {
    let page = PAGE
        .replace("Adventurer (Psychic/Warrior)", "Expert")
        .replace("Psychic Disciplines & Techniques: Telepathy-1 (Telepathic Contact-1, Facile Mind-1)\nEffort: 4\n", "")
        .replace("Psychic Training-1", "Specialist (Talk)-2");
    let (import, snapshot) = read(&printed(&[&page]));
    assert_eq!(snapshot.class, Some(ClassChoice::Expert));
    assert_eq!(foci(&snapshot)[1], "Specialist-2 Talk");
    assert_eq!(snapshot.techniques, [""; 0]);
    assert!(!differences(&import).iter().any(|d| d.contains("Effort")));
}

#[test]
fn what_is_no_sheet_is_refused() {
    let empty = form(&[("Name", ""), ("Strength Score", " "), ("Level", "")]);
    assert!(matches!(from_pdf(&empty, &CONTENT), Err(Error::Empty)));
    let broken = &form(SITE)[..300];
    for other in [
        printed(&["A letter", "about nothing"]),
        printed(&[""]),
        form(&[("Address", "Somewhere")]),
    ] {
        let error = from_pdf(&other, &CONTENT);
        assert!(matches!(error, Err(Error::NoSheet)), "{error:?}");
    }
    for other in [&b"Hello"[..], b"", b"%PDF-1.5", broken] {
        let error = from_pdf(other, &CONTENT);
        assert!(matches!(error, Err(Error::NoPdf(_))), "{error:?}");
    }
    let huge = vec![b' '; 20 << 20];
    assert!(matches!(from_pdf(&huge, &CONTENT), Err(Error::TooBig)));
}

/// A field can be its own kid in a file made to do harm.
#[test]
fn a_form_that_goes_in_circles_comes_to_an_end() {
    use lopdf::{Document, Object, dictionary};
    let mut document = Document::load_mem(&form(SITE)).unwrap();
    let id = document.new_object_id();
    let kids: Vec<Object> = vec![id.into(), id.into()];
    document.objects.insert(
        id,
        dictionary! { "T" => Object::string_literal("x"), "Kids" => kids }.into(),
    );
    let form = document.catalog().unwrap().get(b"AcroForm").unwrap();
    let form = form.as_reference().unwrap();
    let fields = document.get_object_mut(form).unwrap();
    let fields = fields.as_dict_mut().unwrap().get_mut(b"Fields").unwrap();
    fields.as_array_mut().unwrap().push(id.into());
    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    assert_eq!(read(&bytes).1.name, "Test Courier");
}

/// Adds `field` to the form.
fn with_field(field: impl FnOnce(&mut lopdf::Document) -> lopdf::Object) -> Vec<u8> {
    let mut document = lopdf::Document::load_mem(&form(SITE)).unwrap();
    let field = field(&mut document);
    let form = document.catalog().unwrap().get(b"AcroForm").unwrap();
    let form = form.as_reference().unwrap();
    let fields = document.get_object_mut(form).unwrap();
    let fields = fields.as_dict_mut().unwrap().get_mut(b"Fields").unwrap();
    fields.as_array_mut().unwrap().push(field);
    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    bytes
}

#[track_caller]
fn is_too_big(pdf: &[u8]) {
    let error = from_pdf(pdf, &CONTENT);
    assert!(matches!(error, Err(Error::TooBig)), "{error:?}");
}

/// Ten kids with the same ten kids each are more than anyone could count, in a file of a few lines.
#[test]
fn fields_that_multiply_are_refused() {
    use lopdf::{Object, dictionary};
    is_too_big(&with_field(|document| {
        let kids = document.new_object_id();
        let kid: Object = dictionary! { "Kids" => kids }.into();
        document
            .objects
            .insert(kids, Object::Array(vec![kid.clone(); 10]));
        kid
    }));
}

/// Each kid would have a copy of its field's value.
#[test]
fn values_that_multiply_are_refused() {
    use lopdf::{Object, dictionary, text_string};
    is_too_big(&with_field(|_| {
        let kid =
            |n: usize| -> Object { dictionary! { "T" => text_string(&n.to_string()) }.into() };
        let kids: Vec<Object> = (0..1000).map(kid).collect();
        let value = text_string(&"x".repeat(100_000));
        dictionary! { "T" => text_string("Big"), "V" => value, "Kids" => kids }.into()
    }));
}

/// The limit is for all pages together.
#[test]
fn a_book_is_refused() {
    let page = "word ".repeat(20_000);
    is_too_big(&printed(&[page.as_str(); 20]));
    is_too_big(&printed(&[PAGE; 60]));
}

/// Neither can be caught once it happens, so the library has to refuse them.
#[test]
fn deep_and_swollen_files_are_refused() {
    use lopdf::{Dictionary, Object, Stream, dictionary};
    let deep = [
        &b"%PDF-1.5\n1 0 obj\n"[..],
        &b"[".repeat(200_000),
        b"\nendobj\ntrailer<</Root 1 0 R>>\nstartxref\n9\n%%EOF",
    ]
    .concat();
    assert!(from_pdf(&deep, &CONTENT).is_err());
    let swollen = with_field(|document| {
        let mut stream = Stream::new(
            dictionary! { "Type" => "ObjStm", "N" => 1, "First" => 4 },
            vec![b' '; 50 << 20],
        );
        stream.compress().unwrap();
        document.add_object(stream);
        Object::Dictionary(Dictionary::new())
    });
    assert!(swollen.len() < 1 << 20);
    // It isn't needed for the fields, so they may be read without it.
    match from_pdf(&swollen, &CONTENT) {
        Ok(import) => assert_eq!(left_out(&import).len(), 2),
        Err(error) => assert!(matches!(error, Error::NoPdf(_)), "{error:?}"),
    }
}
