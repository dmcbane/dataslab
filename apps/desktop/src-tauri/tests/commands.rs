//! The commands as the screens call them, as messages.

#[path = "../../../../crates/content/tests/made/mod.rs"]
mod made;
#[path = "../../../../crates/import/tests/made/mod.rs"]
mod sheets;

use std::path::Path;

use dataslab_core::creation::ClassChoice;
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{
    INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
};
use tauri::webview::InvokeRequest;
use tauri::{App, WebviewWindow, WebviewWindowBuilder};

/// Where Tauri serves the app's own pages. Only those may call its commands.
const PAGE: &str = if cfg!(windows) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

struct Desk {
    _app: App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
}

impl Desk {
    fn new() -> Self {
        let app = dataslab_desktop::configure(mock_builder())
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        Self { _app: app, window }
    }

    fn call(&self, command: &str, args: Value) -> Result<Value, Value> {
        let request = InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: PAGE.parse().unwrap(),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        };
        get_ipc_response(&self.window, request).map(|reply| reply.deserialize().unwrap())
    }

    #[track_caller]
    fn ok(&self, command: &str, args: Value) -> Value {
        self.call(command, args)
            .unwrap_or_else(|e| panic!("{command}: {e}"))
    }

    #[track_caller]
    fn fails(&self, command: &str, args: Value) -> String {
        let failure = self.call(command, args).expect_err(command);
        assert!(
            failure["message"]["english"]
                .as_str()
                .is_some_and(|m| !m.is_empty()),
            "{failure}"
        );
        failure["kind"].as_str().unwrap().to_owned()
    }
}

fn create(desk: &Desk, folder: &Path) -> Value {
    desk.ok(
        "create_campaign",
        json!({"path": folder.join("test.slab"), "name": "Test"}),
    )
}

#[test]
fn a_character_is_made_saved_and_reopened() {
    let folder = tempfile::tempdir().unwrap();
    let desk = Desk::new();
    assert_eq!(desk.ok("current_campaign", json!({})), Value::Null);
    let campaign = create(&desk, folder.path());
    assert_eq!(campaign["name"], "Test");
    assert_eq!(campaign["characters"], json!([]));

    let mut draft = desk.ok("add_character", json!({}));
    assert_eq!(draft["report"]["review"]["steps"][0]["status"], "to_do");
    draft["start"]["creation"]["name"] = "Vela".into();
    draft["start"]["creation"]["class"] = "warrior".into();
    let args = json!({"id": draft["id"], "revision": draft["revision"], "start": draft["start"]});
    let saved = desk.ok("save_character", args.clone());
    assert_ne!(saved["revision"], draft["revision"]);
    assert_eq!(saved["report"]["review"]["steps"][2]["status"], "done");
    // The old revision can't be saved again.
    assert_eq!(desk.fails("save_character", args), "changed_elsewhere");

    desk.ok("close_campaign", json!({}));
    assert_eq!(desk.fails("add_character", json!({})), "other");

    let desk = Desk::new();
    let path = folder.path().join("test.slab");
    let campaign = desk.ok("open_campaign", json!({"path": path}));
    assert_eq!(campaign, desk.ok("current_campaign", json!({})));
    let line = &campaign["characters"][0];
    assert_eq!(line["name"], "Vela");
    assert_eq!(line["class"], "warrior");
    assert_eq!(line["background"], Value::Null);
    assert_eq!(line["problem"], Value::Null);
    // Class is done, and so is the name.
    assert_eq!(line["open"], 6);
    let again = desk.ok("read_character", json!({"id": line["id"]}));
    assert_eq!(again["start"], draft["start"]);
    assert_eq!(again["report"]["review"], saved["report"]["review"]);

    let which = json!({"id": line["id"], "revision": line["revision"]});
    let campaign = desk.ok("delete_character", which.clone());
    assert_eq!(campaign["characters"], json!([]));
    assert_eq!(desk.fails("delete_character", which), "no_character");
}

#[test]
fn a_character_advances_and_goes_back() {
    let folder = tempfile::tempdir().unwrap();
    let desk = Desk::new();
    create(&desk, folder.path());
    let draft = desk.ok("add_character", json!({}));
    let id = &draft["id"];
    let level_up = json!({"level_up": {"dice": [6, 6], "accepted": {}, "gains": [
        {"what": {"focus": {"name": "Die Hard", "again": false}}, "picks": {}},
    ]}});
    let event =
        |revision: &Value, event: &Value| json!({"id": id, "revision": revision, "event": event});

    // Level 1 has to be finished first, whatever the screens say.
    let early = event(&draft["revision"], &level_up);
    assert_eq!(desk.fails("record_event", early), "other");

    let made = made::of_class(ClassChoice::Warrior);
    let args = json!({"id": id, "revision": draft["revision"], "start": {"creation": made}});
    let saved = desk.ok("save_character", args);
    assert_eq!(saved["career"]["level"], 1);
    assert_eq!(saved["career"]["sheet"], saved["report"]["review"]["sheet"]);

    let missing = json!({"level_up": {"dice": [6, null], "gains": [], "accepted": {}}});
    let shown = desk.ok("preview_event", json!({"id": id, "event": missing}));
    assert_eq!(shown["ready"], false);
    assert_eq!(shown["level"], 2);
    assert_eq!(
        desk.fails("record_event", event(&saved["revision"], &missing)),
        "other"
    );
    assert_eq!(
        desk.fails("record_event", event(&saved["revision"], &json!("undo"))),
        "other"
    );

    let shown = desk.ok("preview_event", json!({"id": id, "event": level_up}));
    assert_eq!(shown["ready"], true, "{shown}");
    let second = desk.ok("record_event", event(&saved["revision"], &level_up));
    assert_eq!(second["career"]["sheet"], shown["sheet"]);
    assert_eq!(second["career"]["locked"], true);
    let late = event(&saved["revision"], &level_up);
    assert_eq!(desk.fails("record_event", late), "changed_elsewhere");
    let line = desk.ok("current_campaign", json!({}))["characters"][0].clone();
    assert_eq!(line["level"], 2);
    assert_eq!(line["open"], 0);

    let back = desk.ok("record_event", event(&second["revision"], &json!("undo")));
    assert_eq!(back["career"]["sheet"], saved["career"]["sheet"]);
    assert_eq!(back["career"]["locked"], false);
    assert_eq!(back["career"]["history"][0]["undone"], true);
}

#[test]
fn a_character_plays() {
    let folder = tempfile::tempdir().unwrap();
    let desk = Desk::new();
    create(&desk, folder.path());
    let unfinished = desk.ok("add_character", json!({}));
    assert_eq!(unfinished["playing"], Value::Null);
    let id = unfinished["id"].clone();
    let hurt = json!({"hurt": {"points": 2, "lethal": true}});
    let play = |revision: &Value, action: &Value, reason: Option<&str>| json!({"id": id, "revision": revision, "action": action, "reason": reason});
    let early = play(&unfinished["revision"], &hurt, None);
    assert_eq!(desk.fails("play", early), "other");

    let start = json!({"creation": made::of_class(ClassChoice::Warrior)});
    let saved = desk.ok(
        "save_character",
        json!({"id": id, "revision": unfinished["revision"], "start": start}),
    );
    assert_eq!(saved["playing"]["hit_points"], 6);

    let now = desk.ok("play", play(&saved["revision"], &hurt, None))["done"].clone();
    assert_eq!(now["playing"]["hit_points"], 4);
    assert_ne!(now["revision"], saved["revision"]);
    let old = play(&saved["revision"], &hurt, None);
    assert_eq!(desk.fails("play", old), "changed_elsewhere");

    // A broken rule isn't recorded without a reason.
    let pay = json!({"credits": {"change": -101, "what": "A bribe"}});
    for reason in [None, Some("  ")] {
        let answer = desk.ok("play", play(&now["revision"], &pay, reason));
        let against = answer["against"].as_array().unwrap();
        assert!(
            against[0]["english"]
                .as_str()
                .unwrap()
                .contains("credit missing"),
            "{answer}"
        );
    }
    assert_eq!(desk.ok("read_character", json!({"id": id})), now);
    let owing = desk.ok("play", play(&now["revision"], &pay, Some(" A loan ")));
    let owing = &owing["done"];
    assert_eq!(owing["playing"]["credits"], -1);
    assert_eq!(owing["career"]["sheet"]["credits"], -1);
    assert_eq!(owing["playing"]["log"][1]["reason"], "A loan");

    let nonsense = json!({"release": {"at": 0}});
    assert_eq!(
        desk.fails("play", play(&owing["revision"], &nonsense, None)),
        "other"
    );

    let undo = |revision: &Value| json!({"id": id, "revision": revision});
    let mut before = desk.ok("undo_play", undo(&owing["revision"]));
    assert_eq!(before["playing"]["credits"], 100);
    before = desk.ok("undo_play", undo(&before["revision"]));
    assert_eq!(before["playing"]["hit_points"], 6);
    assert_eq!(desk.fails("undo_play", undo(&before["revision"])), "other");
}

#[test]
fn a_sheet_is_read_added_and_advanced() {
    let folder = tempfile::tempdir().unwrap();
    let desk = Desk::new();
    create(&desk, folder.path());
    let pdf = folder.path().join("spy.pdf");
    std::fs::write(&pdf, sheets::printed(&[sheets::PAGE])).unwrap();

    let import = desk.ok("read_sheet", json!({"path": pdf}));
    let mut start = import["start"].clone();
    assert_eq!(start["snapshot"]["name"], "Test Spy");
    assert_eq!(import["left_out"][0]["label"]["english"], "HP");
    let check = |start: &Value| {
        let args = json!({"start": start, "claims": import["claims"]});
        desk.ok("check_import", args)
    };
    let checked = check(&start);
    assert_eq!(checked["differences"][0]["what"]["english"], "Armor class");
    assert_eq!(checked["career"]["level"], 3);
    let areas = &checked["report"]["inspection"]["areas"];
    assert_eq!(areas[1]["step"], "attributes");
    assert_eq!(areas[1]["status"], "unfinished");
    // The same as the sheet says, so there's nothing to tell anymore.
    start["snapshot"]["items"] = json!([{"name": "Woven Body Armor", "called": null, "count": 1}]);
    start["snapshot"]["scores"][1] = 14.into();
    assert_eq!(
        check(&start)["differences"][0]["what"]["english"],
        "Dexterity modifier"
    );
    // Nothing is kept until it's wanted.
    let campaign = desk.ok("current_campaign", json!({}));
    assert_eq!(campaign["characters"], json!([]));

    let draft = desk.ok("add_character", json!({"start": import["start"]}));
    assert_eq!(draft["start"], import["start"]);
    let line = desk.ok("current_campaign", json!({}))["characters"][0].clone();
    assert_eq!(line["name"], "Test Spy");
    assert_eq!(line["class"], "psychic_warrior");
    assert_eq!(line["background"], "Criminal");
    assert_eq!(line["level"], 3);
    assert_eq!(line["open"], 2);

    let id = &draft["id"];
    let level_up = json!({"level_up": {"dice": [6, 6, 6, 6], "accepted": {}, "gains": []}});
    let early = json!({"id": id, "revision": draft["revision"], "event": level_up});
    assert_eq!(desk.fails("record_event", early), "other");
    let mut start = draft["start"].clone();
    start["snapshot"]["boosts"] = 0.into();
    start["snapshot"]["unspent"] = json!({});
    let args = json!({"id": id, "revision": draft["revision"], "start": start});
    let saved = desk.ok("save_character", args);
    let args = json!({"id": id, "revision": saved["revision"], "event": level_up});
    let after = desk.ok("record_event", args);
    assert_eq!(after["career"]["level"], 4);
    assert_eq!(after["career"]["locked"], true);
}

/// The screens ask which skill a focus is for, if there's more than one to choose from.
#[test]
fn skills_a_focus_could_be_for() {
    let start = json!({"snapshot": {"class": "psychic", "level": 2,
    "skills": {"Telepathy": 1, "Biopsionics": 0},
    "foci": [
        {"name": "Alert", "level": 1, "skill": null},
        {"name": "Psychic Training", "level": 1, "skill": null},
    ]}});
    let checked = Desk::new().ok("check_import", json!({"start": start, "claims": []}));
    assert_eq!(
        checked["report"]["inspection"]["choices"],
        json!([[], ["Biopsionics", "Telepathy"]])
    );
}

#[test]
fn a_link_is_read_and_added() {
    let folder = tempfile::tempdir().unwrap();
    let desk = Desk::new();
    create(&desk, folder.path());
    let link = "https://www.swncharactercreator.com/?name=Test&class=warrior&background=soldier";
    let import = desk.ok("read_link", json!({"link": link}));
    assert_eq!(import["start"]["creation"]["class"], "warrior");
    let args = json!({"start": import["start"], "claims": []});
    let checked = desk.ok("check_import", args);
    assert_eq!(checked["differences"], json!([]));
    assert_eq!(checked["report"]["review"]["steps"][2]["status"], "done");
    let draft = desk.ok("add_character", json!({"start": import["start"]}));
    assert_eq!(draft["start"], import["start"]);
}

#[test]
fn what_cannot_be_read_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let desk = Desk::new();
    let letter = folder.path().join("letter.pdf");
    std::fs::write(&letter, sheets::printed(&["A letter"])).unwrap();
    let blank = folder.path().join("blank.pdf");
    let fields = sheets::form(&[("Name", ""), ("Strength Score", "")]);
    std::fs::write(&blank, fields).unwrap();
    let huge = folder.path().join("huge.pdf");
    // Windows really sets this much aside.
    (std::fs::File::create(&huge).unwrap())
        .set_len(1 << 30)
        .unwrap();
    let gone = folder.path().join("gone.pdf");
    for path in [&letter, &blank, &huge, &gone, &folder.path().to_owned()] {
        assert_eq!(desk.fails("read_sheet", json!({"path": path})), "other");
    }
    let link = json!({"link": "https://example.com/"});
    assert_eq!(desk.fails("read_link", link), "other");
}

/// A dialog without a folder starts where the program runs, which can be anywhere on Linux.
#[test]
fn a_new_file_gets_a_folder_to_start_in() {
    let suggested = Desk::new().ok("suggested", json!({"name": "Long Haul.slab"}));
    let path = Path::new(suggested.as_str().unwrap());
    if cfg!(target_os = "linux") {
        assert!(path.is_absolute() && path.ends_with("Long Haul.slab"));
        assert!(path.parent().unwrap().is_dir());
        assert_ne!(path.parent(), std::env::current_dir().ok().as_deref());
    } else {
        // Those dialogs remember the last folder.
        assert_eq!(path, Path::new("Long Haul.slab"));
    }
}

#[test]
fn a_campaign_gets_another_name() {
    let folder = tempfile::tempdir().unwrap();
    let desk = Desk::new();
    assert_eq!(
        desk.fails("rename_campaign", json!({"name": "None"})),
        "other"
    );
    let before = create(&desk, folder.path());
    let after = desk.ok("rename_campaign", json!({"name": "  Long Haul "}));
    assert_eq!(after["name"], "Long Haul");
    assert_eq!(after["path"], before["path"]);
    assert_eq!(desk.fails("rename_campaign", json!({"name": " "})), "other");
    assert_eq!(desk.ok("current_campaign", json!({})), after);
}

#[test]
fn the_fonts_of_the_computer_are_listed_once() {
    let fonts = Desk::new().ok("fonts", json!({}));
    let names: Vec<&str> = (fonts.as_array().unwrap().iter())
        .map(|name| name.as_str().unwrap())
        .collect();
    assert!(!names.is_empty(), "this computer has no fonts");
    let lower: Vec<String> = names.iter().map(|name| name.to_lowercase()).collect();
    assert!(lower.is_sorted(), "{names:?}");
    let once: std::collections::BTreeSet<_> = names.iter().collect();
    assert_eq!(once.len(), names.len());
    // macOS hides those from people.
    assert!(
        names
            .iter()
            .all(|name| !name.is_empty() && !name.starts_with('.'))
    );
}

#[test]
fn files_get_their_extension() {
    for (given, made) in [
        ("plain", "plain.slab"),
        ("Dr. No", "Dr. No.slab"),
        ("Loud.SLAB", "Loud.SLAB"),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let args = json!({"path": folder.path().join(given), "name": "Test"});
        let campaign = Desk::new().ok("create_campaign", args);
        assert!(folder.path().join(made).exists(), "{made}");
        assert!(campaign["path"].as_str().unwrap().ends_with(made));
    }
}

#[test]
fn an_open_campaign_is_not_pushed_aside() {
    let folder = tempfile::tempdir().unwrap();
    let desk = Desk::new();
    create(&desk, folder.path());
    let other = folder.path().join("other.slab");
    let args = json!({"path": other, "name": "Other"});
    assert_eq!(desk.fails("create_campaign", args), "other");
    assert!(!other.exists());
    let same = json!({"path": folder.path().join("test.slab")});
    assert_eq!(desk.fails("open_campaign", same), "other");
}

/// A file can have the right tables and still be of no use.
#[test]
fn a_broken_campaign_does_not_stay_open() {
    let folder = tempfile::tempdir().unwrap();
    let desk = Desk::new();
    create(&desk, folder.path());
    desk.ok("close_campaign", json!({}));
    let good = folder.path().join("test.slab");
    let broken = folder.path().join("broken.slab");
    std::fs::copy(&good, &broken).unwrap();
    let file = rusqlite::Connection::open(&broken).unwrap();
    file.execute("DELETE FROM campaign", []).unwrap();
    file.close().unwrap();

    assert_eq!(
        desk.fails("open_campaign", json!({"path": broken})),
        "other"
    );
    assert_eq!(desk.ok("current_campaign", json!({})), Value::Null);
    desk.ok("open_campaign", json!({"path": good}));
}

#[test]
fn random_choices_differ() {
    let desk = Desk::new();
    let empty = json!({"creation": {}, "step": null});
    let first = desk.ok("random_choices", empty.clone());
    assert_ne!(first["name"], "");
    assert_ne!(first["class"], Value::Null);
    assert_ne!(first, desk.ok("random_choices", empty));

    let one = json!({"creation": {"name": "Vela"}, "step": "class"});
    let made = desk.ok("random_choices", one);
    assert_eq!(made["name"], "Vela");
    assert_ne!(made["class"], Value::Null);
    assert_eq!(made["background"], Value::Null);
}

#[test]
fn the_content_is_there() {
    let content = Desk::new().ok("content", json!({}));
    assert_eq!(content["backgrounds"].as_array().unwrap().len(), 20);
    assert!(
        content["notice"]
            .as_str()
            .unwrap()
            .contains("Kevin Crawford")
    );
}

fn notes_of(folder: &Path) -> String {
    std::fs::read_to_string(folder.join("Vela.md")).unwrap()
}

#[test]
fn a_sheet_is_kept_as_pdf_and_as_note() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    let desk = Desk::new();
    create(&desk, folder);
    let start = json!({"creation": made::of_class(ClassChoice::Psychic)});
    let id = desk.ok("add_character", json!({"start": start}))["id"].clone();
    let save = |name: &str, kind: Value, texts: bool| {
        let args = json!({"id": id, "path": folder.join(name), "kind": kind, "texts": texts, "language": "en"});
        desk.call("save_sheet", args)
    };

    // The ending is added if it's missing.
    let saved = save("Vela", json!({"pdf": "a4"}), true).unwrap();
    assert_eq!(saved["path"], json!(folder.join("Vela.pdf")));
    assert_eq!(saved["missing"], "");
    let pdf = std::fs::read(folder.join("Vela.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    // Nobody was asked about replacing that one.
    assert!(save("Vela", json!({"pdf": "letter"}), true).is_err());
    assert_eq!(std::fs::read(folder.join("Vela.pdf")).unwrap(), pdf);
    save("Vela.pdf", json!({"pdf": "letter"}), true).unwrap();
    assert_ne!(std::fs::read(folder.join("Vela.pdf")).unwrap(), pdf);

    save("Vela", json!("markdown"), false).unwrap();
    let first = notes_of(folder);
    assert!(first.contains("Telepathy"));
    std::fs::write(folder.join("Vela.md"), first.clone() + "Mine.\n").unwrap();
    save("Vela.md", json!("markdown"), true).unwrap();
    let second = notes_of(folder);
    assert!(second.ends_with("Mine.\n") && second.len() > first.len());

    // A note that isn't a sheet stays as it is, and so does one that isn't text.
    for other in [&b"My own"[..], b"\xff\xfe"] {
        std::fs::write(folder.join("Vela.md"), other).unwrap();
        assert!(save("Vela.md", json!("markdown"), true).is_err());
        assert_eq!(std::fs::read(folder.join("Vela.md")).unwrap(), other);
    }
    assert!(save("no/such/folder/Vela.md", json!("markdown"), true).is_err());
    let gone = json!({"id": 99, "path": folder.join("x.md"), "kind": "markdown", "texts": true, "language": "en"});
    assert_eq!(desk.fails("save_sheet", gone), "no_character");
    // Nothing else is left behind.
    let mut all: Vec<_> = (std::fs::read_dir(folder).unwrap())
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| !name.starts_with("test.slab"))
        .collect();
    all.sort();
    assert_eq!(all, ["Vela.md", "Vela.pdf"]);
}

/// A vault can have links to files that are elsewhere.
#[cfg(unix)]
#[test]
fn a_note_behind_a_link_is_changed_there() {
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    let desk = Desk::new();
    create(&desk, folder);
    let start = json!({"creation": made::scholar()});
    let id = desk.ok("add_character", json!({"start": start}))["id"].clone();
    let save = |name: &str| {
        let args = json!({"id": id, "path": folder.join(name), "kind": "markdown", "texts": false, "language": "en"});
        desk.ok("save_sheet", args)
    };
    save("real.md");
    std::os::unix::fs::symlink(folder.join("real.md"), folder.join("link.md")).unwrap();
    let old = std::fs::read_to_string(folder.join("real.md")).unwrap();
    std::fs::write(folder.join("real.md"), old + "Mine.\n").unwrap();
    save("link.md");
    assert!(folder.join("link.md").is_symlink());
    let now = std::fs::read_to_string(folder.join("real.md")).unwrap();
    assert!(now.ends_with("Mine.\n"));
}
