//! The commands as the screens call them, as messages.

#[path = "../../../../crates/content/tests/made/mod.rs"]
mod made;

use std::path::Path;

use dataslab_core::creation::ClassChoice;
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{
    INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
};
use tauri::webview::InvokeRequest;
use tauri::{App, WebviewWindow, WebviewWindowBuilder};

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
            url: "tauri://localhost".parse().unwrap(),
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
            failure["message"].as_str().is_some_and(|m| !m.is_empty()),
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
    assert_eq!(draft["review"]["steps"][0]["status"], "to_do");
    draft["creation"]["name"] = "Vela".into();
    draft["creation"]["class"] = "warrior".into();
    let args =
        json!({"id": draft["id"], "revision": draft["revision"], "creation": draft["creation"]});
    let saved = desk.ok("save_character", args.clone());
    assert_ne!(saved["revision"], draft["revision"]);
    assert_eq!(saved["review"]["steps"][2]["status"], "done");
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
    assert_eq!(again["creation"], draft["creation"]);
    assert_eq!(again["review"], saved["review"]);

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
    let args = json!({"id": id, "revision": draft["revision"], "creation": made});
    let saved = desk.ok("save_character", args);
    assert_eq!(saved["career"]["level"], 1);
    assert_eq!(saved["career"]["sheet"], saved["review"]["sheet"]);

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
