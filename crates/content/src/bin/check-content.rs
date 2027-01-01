//! Checks a folder of content files: `check-content FOLDER`.

use std::path::Path;
use std::process::ExitCode;

use dataslab_content::load_folder;

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let [folder] = arguments.as_slice() else {
        eprintln!("Usage: check-content FOLDER");
        return ExitCode::from(2);
    };
    match load_folder(Path::new(folder)) {
        Ok(content) => {
            let counts = [
                count(content.skills.len(), "skill", "skills"),
                count(content.backgrounds.len(), "background", "backgrounds"),
                count(content.foci.len(), "focus", "foci"),
                count(content.techniques.len(), "technique", "techniques"),
                count(content.armor.len(), "armor", "armor"),
                count(content.weapons.len(), "weapon", "weapons"),
                count(content.gear.len(), "gear", "gear"),
                count(content.packages.len(), "package", "packages"),
            ];
            println!("{}: {}", content.title, counts.join(", "));
            ExitCode::SUCCESS
        }
        Err(problems) => {
            let number = count(problems.iter().len(), "problem", "problems");
            eprintln!("{problems}\n{number}");
            ExitCode::FAILURE
        }
    }
}

fn count(number: usize, one: &str, many: &str) -> String {
    format!("{number} {}", if number == 1 { one } else { many })
}
