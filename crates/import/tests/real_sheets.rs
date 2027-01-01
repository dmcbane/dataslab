//! Reads real sheets. They belong to players, so they're only on the owner's computer: `make test-sheets`.
//!
//! Everything that differs, is left out or needs an answer is compared with `known_import.txt` beside them.
//! Anything new fails, and so does a line that's gone. To look at what's found: `make show-sheets`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use dataslab_content::built_in;
use dataslab_core::advance::{Character, Event, Start, career, preview};
use dataslab_core::creation::Status;
use dataslab_core::snapshot::inspect;
use dataslab_import::{Error, compare, from_pdf};

fn pdfs(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).unwrap_or_else(|e| panic!("{}: {e}", folder.display()));
    let mut found = Vec::new();
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(pdfs(&path));
        } else if path.extension().is_some_and(|extension| extension == "pdf") {
            found.push(path);
        }
    }
    found.sort();
    found
}

fn pdf_text(path: &Path) -> String {
    let output = std::process::Command::new("pdftotext")
        .args([path.as_os_str(), "-".as_ref()])
        .output()
        .expect("pdftotext");
    assert!(output.status.success(), "{}", path.display());
    String::from_utf8(output.stdout).unwrap()
}

#[test]
#[ignore = "needs the players' own sheets in vendor/characters/, see `make test-sheets`"]
fn real_sheets_are_read() {
    let content = built_in().unwrap();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/characters");
    let mut lines = Vec::new();
    let mut weighed = 0;
    for path in pdfs(&folder) {
        let file = path.file_name().unwrap().to_string_lossy();
        let mut line = |text: String| lines.push(format!("{file}: {text}"));
        let import = match from_pdf(&std::fs::read(&path).unwrap(), &content) {
            Ok(import) => import,
            Err(error @ (Error::NoSheet | Error::Empty)) => {
                line(format!("{error:?}"));
                continue;
            }
            Err(error) => panic!("{file}: {error}"),
        };
        let Start::Snapshot(mut snapshot) = import.start else {
            panic!("{file}: a PDF has no history");
        };
        if std::env::var_os("SHOW").is_some() {
            println!("{file}: {snapshot:#?}");
        }
        for difference in compare(&snapshot.clone().into(), &import.claims, &content) {
            line(format!("{difference:?}"));
        }
        for left in import.left_out {
            line(format!("left out: {}: {}", left.label, left.text));
        }
        for report in inspect(&snapshot, &content) {
            for note in report.notes {
                line(format!("{:?}: {}", report.step, note.text));
            }
        }

        // Freebooter prints what it counts as Readied and Stowed.
        let text = pdf_text(&path);
        let printed = |label: &str| -> Option<u32> {
            let after = text.split_once(label)?.1.trim_start();
            let end = after.find(|c: char| !c.is_ascii_digit())?;
            after[..end].parse().ok()
        };
        if let (Some(readied), Some(stowed)) = (printed("Readied Items:"), printed("Stowed Items:"))
        {
            let sheet = career(&Character::new(snapshot.clone()), &content).sheet;
            weighed += 1;
            let ours = sheet.carrying.unwrap().load;
            if (ours.readied, ours.stowed) != (readied, stowed) {
                line(format!("carries {readied} and {stowed}, here {ours:?}"));
            }
        }

        // With its questions answered, it can go on.
        snapshot.boosts.get_or_insert(0);
        snapshot.unspent.get_or_insert_default();
        for at in 0..snapshot.foci.len() {
            let first = snapshot
                .skills_of(&snapshot.foci[at], &content)
                .into_iter()
                .next();
            let skill = &mut snapshot.foci[at].skill;
            *skill = skill.take().or(first);
        }
        for report in inspect(&snapshot, &content) {
            let open = matches!(report.status, Status::ToDo | Status::Unfinished);
            assert!(!open, "{file}: {report:?}");
        }
        let level = snapshot.level;
        let character = Character::new(snapshot);
        let event = Event::LevelUp {
            dice: vec![Some(6); usize::from(level) + 1],
            gains: vec![],
            accepted: BTreeMap::new(),
        };
        let hit_points = |sheet: dataslab_core::creation::Sheet| sheet.hit_points.unwrap().value();
        let now = hit_points(career(&character, &content).sheet);
        let next = preview(&character, &event, &content);
        assert_eq!(next.level, level + 1);
        assert!(hit_points(next.sheet) > now, "{file}");
    }
    assert!(weighed > 0, "no sheet says what's carried");
    println!("{weighed} sheets compared by encumbrance");
    let found = lines.join("\n") + "\n";
    println!("{found}");
    let known = folder.join("known_import.txt");
    let known =
        std::fs::read_to_string(&known).unwrap_or_else(|e| panic!("{}: {e}", known.display()));
    assert_eq!(found, known, "left: found now, right: known");
}
