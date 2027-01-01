//! Runs the program that checks a folder.

use std::process::{Command, Output};

fn check(arguments: &[&str]) -> (Option<i32>, String, String) {
    let Output {
        status,
        stdout,
        stderr,
    } = Command::new(env!("CARGO_BIN_EXE_check-content"))
        .args(arguments)
        .output()
        .unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (status.code(), text(stdout), text(stderr))
}

#[test]
fn good_content_is_counted() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/example");
    let (code, out, err) = check(&[folder]);
    assert_eq!(
        (code, out.as_str(), err.as_str()),
        (
            Some(0),
            "The Tin Orchard: 7 skills, 2 backgrounds, 5 foci, 8 techniques, 2 armor, 6 weapons, 3 gear, 1 package\n",
            ""
        )
    );
}

#[test]
fn problems_make_it_fail() {
    let (code, out, err) = check(&["no such folder"]);
    assert_eq!((code, out.as_str()), (Some(1), ""));
    assert!(err.contains("about.toml: "), "{err}");
    assert!(err.ends_with("\n9 problems\n"), "{err}");
}

#[test]
fn a_folder_is_needed() {
    let (code, _, err) = check(&[]);
    assert_eq!(
        (code, err.as_str()),
        (Some(2), "Usage: check-content FOLDER\n")
    );
}
