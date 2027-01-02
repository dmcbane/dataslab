//! An AppImage starts with its own libraries and settings first. WebKit needs them, but the computer's other
//! programs break with them, so they're started without.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, io, thread};

/// Set by the AppImage for itself, and without its folder in them.
const ITS_OWN: [&str; 6] = [
    "APPDIR",
    "APPIMAGE",
    "ARGV0",
    "GTK_THEME",
    "OWD",
    "PYTHONDONTWRITEBYTECODE",
];

/// What has to change for another program: `None` takes the variable away.
fn outside(
    variables: impl Iterator<Item = (OsString, OsString)>,
    folder: &Path,
) -> Vec<(OsString, Option<OsString>)> {
    variables
        .filter_map(|(name, value)| {
            if ITS_OWN.iter().any(|own| name == *own) {
                return Some((name, None));
            }
            let inside = |path: &PathBuf| path.starts_with(folder);
            if !env::split_paths(&value).any(|path| inside(&path)) {
                return None;
            }
            let others: Vec<_> = env::split_paths(&value)
                .filter(|path| !inside(path) && !path.as_os_str().is_empty())
                .collect();
            // They were split at each colon, so there's none left in them.
            let others = env::join_paths(others).expect("paths without colons");
            Some((name, (!others.is_empty()).then_some(others)))
        })
        .collect()
}

/// Opens a file in the computer's own program for it. Without an AppImage, that's all it does.
pub fn open(path: &OsStr) -> io::Result<()> {
    let Some(folder) = env::var_os("APPDIR").map(PathBuf::from) else {
        return open::that_detached(path);
    };
    let changes = outside(env::vars_os(), &folder);
    let mut trouble = io::Error::from(io::ErrorKind::NotFound);
    for mut command in open::commands(path) {
        for (name, value) in &changes {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
        match start(&mut command) {
            Ok(()) => return Ok(()),
            Err(e) => trouble = e,
        }
    }
    Err(trouble)
}

fn start(command: &mut Command) -> io::Result<()> {
    // Not in the AppImage's folder, which is gone once the app is closed.
    let mut child = command
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Somebody has to wait for it, or it stays in the list of programs when it's done.
    thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changes(variables: &[(&str, &str)]) -> Vec<(String, Option<String>)> {
        let text = |text: OsString| text.into_string().unwrap();
        let variables = variables.iter().map(|(k, v)| (k.into(), v.into()));
        outside(variables, Path::new("/tmp/.mount_X"))
            .into_iter()
            .map(|(name, value)| (text(name), value.map(text)))
            .collect()
    }

    #[test]
    fn other_programs_do_not_get_what_is_in_the_appimage() {
        let gone = |name: &str| (name.to_owned(), None);
        assert_eq!(
            changes(&[
                (
                    "LD_LIBRARY_PATH",
                    "/tmp/.mount_X/usr/lib/:/tmp/.mount_X/lib/:"
                ),
                ("GTK_PATH", "/tmp/.mount_X//usr/lib/gtk-3.0"),
                ("APPDIR", "/tmp/.mount_X"),
                ("GTK_THEME", "Adwaita:light"),
            ]),
            ["LD_LIBRARY_PATH", "GTK_PATH", "APPDIR", "GTK_THEME"].map(gone)
        );
    }

    #[test]
    fn what_the_computer_had_stays() {
        assert_eq!(
            changes(&[
                ("PATH", "/tmp/.mount_X/usr/bin/:/home/me/bin:/usr/bin"),
                ("XDG_DATA_DIRS", "/tmp/.mount_X/usr/share:/usr/share:"),
                ("LD_LIBRARY_PATH", "/opt/mine:"),
                ("LANG", "de_DE.UTF-8"),
                ("NEAR", "/tmp/.mount_XY/lib"),
            ]),
            [
                ("PATH".to_owned(), Some("/home/me/bin:/usr/bin".to_owned())),
                ("XDG_DATA_DIRS".to_owned(), Some("/usr/share".to_owned())),
            ]
        );
    }
}
