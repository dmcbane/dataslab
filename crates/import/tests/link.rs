//! Reads share links of swncharactercreator.com with made-up characters. They replay the steps of the book.

use std::sync::LazyLock;

use dataslab_content::built_in;
use dataslab_core::advance::Start;
use dataslab_core::content::Content;
use dataslab_core::creation::{
    AttributeChoice, Creation, Equipment, Status, Step, Table, Training, review,
};
use dataslab_import::{Error, Import, from_link};

static CONTENT: LazyLock<Content> =
    LazyLock::new(|| built_in().unwrap_or_else(|problems| panic!("{problems}")));

const SITE: &str = "https://www.swncharactercreator.com/?";
const SCORES: &str =
    "strength=10&dexterity=13&constitution=15&intelligence=8&wisdom=11&charisma=12";

#[track_caller]
fn read(parameters: &str) -> (Import, Creation) {
    let import = from_link(&format!("{SITE}{parameters}"), &CONTENT).unwrap();
    assert_eq!(import.claims, []);
    match import.start.clone() {
        Start::Creation(creation) => (import, creation),
        Start::Snapshot(_) => panic!("a link says how the character was made"),
    }
}

fn skills(creation: &Creation) -> Vec<String> {
    let skills = review(creation, &CONTENT).sheet.skills.into_iter();
    skills.map(|s| format!("{}-{}", s.name, s.level)).collect()
}

/// What isn't complete, or against the rules.
fn open(creation: &Creation) -> Vec<(Step, Vec<String>)> {
    (review(creation, &CONTENT).steps.into_iter())
        .filter(|step| !matches!(step.status, Status::Done | Status::Optional))
        .map(|step| {
            (
                step.step,
                step.notes.into_iter().map(|n| n.text.to_string()).collect(),
            )
        })
        .collect()
}

fn left_out(import: &Import) -> Vec<String> {
    let left_out = import.left_out.iter();
    left_out
        .map(|e| format!("{}: {}", e.label, e.text))
        .collect()
}

#[test]
fn a_character_with_picked_skills() {
    let (import, creation) = read(
        "name=Test%20H%C3%A9ir&background=dilettante&class=expert&strength=9&dexterity=14&constitution=7\
         &intelligence=12&wisdom=10&charisma=11&hp=5&equipment=civilian&homeworld=Test%20World&species=Human\
         &learning=trade&learning=talk&picked=notice&focus1=connected&focus3=authority",
    );
    assert_eq!(creation.name, "Test Héir");
    assert_eq!(creation.hit_die, Some(5));
    assert_eq!(
        creation.attributes,
        Some(AttributeChoice::Array {
            scores: [9, 14, 7, 12, 10, 11].map(Some)
        })
    );
    // The seventh and eighth on the Learning table.
    assert_eq!(
        creation.training,
        Some(Training::Pick {
            learning: [Some(8), Some(7)]
        })
    );
    assert_eq!(
        creation.equipment,
        Some(Equipment::Package {
            name: "Civilian".into()
        })
    );
    assert_eq!(
        skills(&creation),
        ["Connect-1", "Lead-0", "Notice-0", "Talk-0", "Trade-0"]
    );
    assert_eq!(open(&creation), []);
    assert_eq!(
        left_out(&import),
        ["homeworld: Test World", "species: Human"]
    );
}

#[test]
fn a_character_with_rolled_skills() {
    let (import, creation) = read(&format!(
        "name=Test&background=soldier&class=war_exp&{SCORES}&hp=3&equipment=soldier\
         &growth=strength%20+1%20dexterity%20+1%20&growth=any%20skill&learning=any%20combat\
         &picked=heal&picked=stab&picked=shoot&picked=pilot&focus1=shocking_assault_pu&focus2=die_hard&focus3=tinker"
    ));
    let Some(Training::Roll { rolls }) = &creation.training else {
        panic!("{:?}", creation.training);
    };
    let rolls: Vec<_> = rolls.iter().map(|roll| (roll.table, roll.result)).collect();
    // The link has no numbers, so they're the first that fit.
    assert_eq!(
        rolls,
        [(Table::Growth, 2), (Table::Growth, 6), (Table::Learning, 2)]
    );
    let scores = review(&creation, &CONTENT).sheet.attributes;
    let scores: Vec<_> = (scores.iter())
        .map(|line| line.score.as_ref().unwrap().value())
        .collect();
    assert_eq!(scores, [11, 14, 15, 8, 11, 12]);
    assert_eq!(
        skills(&creation),
        ["Fix-0", "Heal-0", "Pilot-0", "Punch-0", "Shoot-0", "Stab-0"]
    );
    assert_eq!(open(&creation), []);
    assert_eq!(left_out(&import), [""; 0]);
}

#[test]
fn psychics() {
    let (import, creation) = read(&format!(
        "name=Test&background=scholar&class=psychic&{SCORES}&hp=3&equipment=medic\
         &picked=telepathy&picked=precognition&picked=telepathy&picked=talk&focus1=psychic_training\
         &technique=Transmit%20Thought"
    ));
    assert_eq!(creation.training, Some(Training::Quick));
    assert_eq!(
        skills(&creation),
        [
            "Administer-0",
            "Connect-0",
            "Know-0",
            "Talk-0",
            "Precognition-0",
            "Telepathy-1"
        ]
    );
    let sheet = review(&creation, &CONTENT).sheet;
    assert!(sheet.techniques.contains(&"Transmit Thought".to_owned()));
    assert_eq!(open(&creation), []);
    assert_eq!(left_out(&import), [""; 0]);

    // The training of a partial psychic can only be in their one discipline, so there's nothing to choose.
    let (import, creation) = read(&format!(
        "name=Test&background=scholar&class=exp_psy&{SCORES}&hp=3&equipment=medic\
         &picked=telepathy&picked=telepathy&picked=talk&focus1=psychic_training&focus3=specialist&picked=trade\
         &technique=Facile%20Mind"
    ));
    assert_eq!(
        skills(&creation),
        [
            "Administer-0",
            "Connect-0",
            "Know-0",
            "Talk-0",
            "Trade-0",
            "Telepathy-1"
        ]
    );
    assert_eq!(open(&creation), []);
    assert_eq!(left_out(&import), [""; 0]);
}

/// What the site puts in while something isn't chosen yet.
#[test]
fn open_choices_stay_open() {
    let (import, creation) = read(&format!(
        "name=Test&background=thug&class=psychic&{SCORES}&hp=3&equipment=medic&learning=stab%20or%20shoot\
         &learning=shoot&learning=talk&picked=telepathy&picked=telepathy&focus1=shocking_assault_&technique=null"
    ));
    let Some(Training::Roll { rolls }) = &creation.training else {
        panic!("{:?}", creation.training);
    };
    let results: Vec<u8> = rolls.iter().map(|roll| roll.result).collect();
    assert_eq!(results, [6, 6, 8]);
    assert_eq!(left_out(&import), [""; 0]);
    let open: Vec<Step> = open(&creation).into_iter().map(|(step, _)| step).collect();
    assert_eq!(
        open,
        [Step::Background, Step::Foci, Step::Powers, Step::FreeSkill]
    );
}

/// The same focus twice is its second level there as well.
#[test]
fn a_focus_taken_twice() {
    let (_, creation) = read("class=expert&focus1=tinker&focus3=tinker");
    let foci = review(&creation, &CONTENT).sheet.foci;
    assert_eq!((foci[0].name.as_str(), foci[0].level), ("Tinker", 2));
}

#[test]
fn an_unfinished_character_goes_on_in_the_editor() {
    let (import, creation) = read("name=Half&class=warrior&strength=12");
    assert_eq!(creation.name, "Half");
    assert_eq!(creation.background, None);
    assert_eq!(creation.training, None);
    assert_eq!(
        creation.attributes,
        Some(AttributeChoice::Rolled {
            scores: [Some(12), None, None, None, None, None],
            raised: None
        })
    );
    assert!(!open(&creation).is_empty());
    assert_eq!(left_out(&import), [""; 0]);
}

#[test]
fn what_is_not_understood_is_listed() {
    let (import, creation) = read(
        "name=Tom%20&%20Co&background=smuggler&class=wizard&strength=lots&hp=9x&equipment=custom&growth=exert\
         &learning=juggling&picked=juggling&picked=stab&picked=shoot&focus1=juggler&technique=Juggling&colour=blue&species=",
    );
    assert_eq!(creation.name, "Tom");
    assert_eq!(
        left_out(&import),
        [
            "part of the link: Co",
            "background: smuggler",
            "class: wizard",
            "strength: lots",
            "hp: 9x",
            "equipment: custom",
            "picked: juggling",
            "focus1: juggler",
            "technique: Juggling",
            "colour: blue",
            "growth: exert",
            "learning: juggling",
            // The first one is the free skill.
            "picked: Shoot",
        ]
    );
}

#[test]
fn where_links_are_from() {
    for link in [
        "  https://www.swncharactercreator.com/?name=A \n",
        "http://swncharactercreator.com?name=A",
        "www.swncharactercreator.com/index.html?name=A",
        "HTTPS://WWW.SWNCharacterCreator.com/?name=A",
    ] {
        let Ok(import) = from_link(link, &CONTENT) else {
            panic!("{link}");
        };
        let Start::Creation(creation) = import.start else {
            panic!("{link}");
        };
        assert_eq!(creation.name, "A", "{link}");
    }
    let long = format!("{SITE}name={}", "a".repeat(100_000));
    for link in [
        "",
        "Hello",
        "https://www.swncharactercreator.com/",
        "https://www.swncharactercreator.com/?",
        "https://www.swncharactercreator.com/?colour=blue",
        "https://example.com/?name=A",
        "https://example.com/swncharactercreator.com/?name=A",
        "https://swncharactercreator.com.example.com/?name=A",
        &long,
    ] {
        let error = from_link(link, &CONTENT);
        assert!(matches!(error, Err(Error::NoLink)), "{link}: {error:?}");
    }
}
