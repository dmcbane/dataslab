use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

/// The screens' files for each language as one list, for the sheets.
fn languages() {
    let folder = Path::new("../src/lang");
    println!("cargo:rerun-if-changed={}", folder.display());
    let entries = |folder: &Path| {
        (std::fs::read_dir(folder).expect("the folder of languages is there"))
            .map(|entry| entry.expect("its files can be listed"))
            .collect::<Vec<_>>()
    };
    let mut found = entries(folder);
    found.retain(|entry| entry.path().is_dir());
    found.sort_by_key(|entry| entry.file_name());
    let mut code = String::from("pub const WORDS: &[(&str, &str)] = &[\n");
    for language in found {
        let mut words = BTreeMap::new();
        for file in entries(&language.path()) {
            let path = file.path();
            println!("cargo:rerun-if-changed={}", path.display());
            let text = std::fs::read_to_string(&path).expect("a language's file can be read");
            let all: BTreeMap<String, serde_json::Value> =
                serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            words.extend(all);
        }
        let name = language.file_name().into_string().expect("codes are ASCII");
        let words = serde_json::to_string(&words).expect("it was JSON before");
        writeln!(code, "    ({name:?}, {words:?}),").expect("writing to a string can't fail");
    }
    code.push_str("];\n");
    let out = std::env::var_os("OUT_DIR").expect("Cargo sets it");
    std::fs::write(Path::new(&out).join("words.rs"), code).expect("the folder can be written to");
}

fn main() {
    languages();
    tauri_build::build();
}
