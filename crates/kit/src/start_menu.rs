//! Windows: an app that came as a plain file is nowhere to be found once its window is closed. The start page offers one press that
//! puts it in the Start menu, where typing its name finds it. An installer does the same with the same name, so there is
//! never a second entry. Nothing is written before the person presses. The entry holds the whole path of the program, so after
//! an update into another folder it still opens the old one. The start page says so, and one press points it to this one.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use gpui::{AnyElement, App, div, prelude::*, px};
use quarter_shell::theme::Theme;

use crate::{Kind, button, c};

static APP: OnceLock<String> = OnceLock::new();

/// How the entry stands: looked up once and after a press, not at every picture. And what the last press came to.
static KNOWN: Mutex<(Option<Entry>, Option<String>)> = Mutex::new((None, None));

/// The entry in the Start menu, for the program that runs.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Entry {
    Missing,
    /// It opens the program at this other place.
    Elsewhere(PathBuf),
    /// It leads to this place, and no program is there.
    Gone(PathBuf),
    /// It opens this program, or it is not known where it leads: an installer or an older version made it.
    Fine,
}

/// `kept` is the program that the entry was made for, and whether it is still there.
fn state_of(there: bool, kept: Option<(&Path, bool)>, me: &Path) -> Entry {
    // Windows does not tell capitals apart in a path.
    let same = |a: &Path| a.to_string_lossy().eq_ignore_ascii_case(&me.to_string_lossy());
    match kept {
        _ if !there => Entry::Missing,
        Some((old, true)) if !same(old) => Entry::Elsewhere(old.into()),
        Some((old, false)) if !same(old) => Entry::Gone(old.into()),
        _ => Entry::Fine,
    }
}

/// What the start page says of it. None when there is nothing to say.
fn words(app: &str, entry: &Entry) -> Option<String> {
    match entry {
        Entry::Missing => Some(format!("{app} is not in your Start menu yet.")),
        Entry::Elsewhere(old) => Some(format!("The Start menu opens another copy of {app}: {}.", old.display())),
        Entry::Gone(old) => Some(format!("The Start menu opens a copy of {app} that is not there any more: {}.", old.display())),
        Entry::Fine => None,
    }
}

/// The word on the button beside it.
fn press(entry: &Entry) -> Option<&'static str> {
    match entry {
        Entry::Missing => Some("Add it"),
        Entry::Elsewhere(_) | Entry::Gone(_) => Some("Point it here"),
        Entry::Fine => None,
    }
}

/// Where the program is kept that the entry was made for, beside the settings of the app. Wave's folder has its old name.
fn note(quarter: &Path, app: &str) -> PathBuf {
    quarter.join(if app == "Wave" { "Wavefront" } else { app }).join("start-menu.txt")
}

/// The program that the entry was made for. None when the entry was written after that was kept: an installer made it anew.
fn kept(entry: &Path, note: &Path) -> Option<PathBuf> {
    let when = |f: &Path| std::fs::metadata(f).and_then(|m| m.modified()).ok();
    if when(entry)? > when(note)? {
        return None;
    }
    let text = std::fs::read_to_string(note).ok()?;
    Some(text.trim()).filter(|t| !t.is_empty()).map(PathBuf::from)
}

/// The name of the app, from [`crate::settings::init`].
pub fn set_app(name: &str) {
    let _ = APP.set(name.to_string());
}

/// Where the entry of an app is: the same place and name as tools/release/app.nsi writes.
fn entry(appdata: &Path, app: &str) -> PathBuf {
    let label = if app == "Hub" { "Quarter Hub" } else { app };
    appdata.join("Microsoft/Windows/Start Menu/Programs").join(format!("{label}.lnk"))
}

/// Why an entry for the program at this place would not last.
fn refused(exe: &Path, temp: &Path) -> Option<&'static str> {
    exe.starts_with(temp).then_some("This copy is in a folder that Windows empties. Unpack the zip into a folder of your own and start it from there.")
}

fn place() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let appdata = std::env::var_os("APPDATA").filter(|v| !v.is_empty())?;
    Some(entry(Path::new(&appdata), APP.get()?))
}

/// Puts the program that runs into the Start menu, or points the entry that is there to it.
fn add() -> Result<(), String> {
    let at = place().ok_or("Windows did not say where the Start menu is.")?;
    let there = at.is_file();
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if let Some(why) = refused(&exe, &std::env::temp_dir()) {
        return Err(why.into());
    }
    if let Some(d) = at.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    // The paths go by the environment and are never part of the command, so no name can be read as code.
    let mut c = std::process::Command::new("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-Command", MAKE]).env("QUARTER_ENTRY", &at).env("QUARTER_EXE", &exe).env("QUARTER_DIR", exe.parent().unwrap_or(&exe));
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    let out = c.output().map_err(|e| format!("PowerShell did not start: {e}"))?;
    // One that was there before is there also when it could not be changed.
    if at.is_file() && (!there || out.status.success()) {
        if let Some(note) = crate::settings::quarter_dir().zip(APP.get()).map(|(d, app)| note(&d, app)) {
            // Without it the start page only cannot tell later where the entry leads.
            let _ = note.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(&note, exe.to_string_lossy().as_bytes());
        }
        return Ok(());
    }
    let said = String::from_utf8_lossy(&out.stderr);
    Err(said.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("Windows made no entry and gave no reason.").to_string())
}

const MAKE: &str = "$s = (New-Object -ComObject WScript.Shell).CreateShortcut($env:QUARTER_ENTRY); $s.TargetPath = $env:QUARTER_EXE; $s.WorkingDirectory = $env:QUARTER_DIR; $s.Save()";

/// How the entry stands now.
fn look(place: &Path, app: &str) -> Entry {
    let kept = crate::settings::quarter_dir().and_then(|d| kept(place, &note(&d, app)));
    match std::env::current_exe() {
        Ok(me) => state_of(place.is_file(), kept.as_deref().map(|old| (old, old.is_file())), &me),
        Err(_) => state_of(place.is_file(), None, Path::new("")),
    }
}

/// The line under the buttons of the start page. None where there is no Start menu, and once the entry in it opens this app.
pub fn line(t: &Theme) -> Option<AnyElement> {
    let place = place()?;
    let app = APP.get()?;
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let entry = known.0.get_or_insert_with(|| look(&place, app)).clone();
    let said = known.1.clone();
    drop(known);
    let words = said.or_else(|| words(app, &entry))?;
    Some(
        div().pt(px(14.)).flex().items_center().gap(px(10.)).text_size(px(crate::scale::LABEL)).text_color(c(t.ink_2))
            .child(div().min_w_0().child(words))
            .children(press(&entry).map(|label| button(t, "start-menu", label, Some(if entry == Entry::Missing { "plus" } else { "refresh-cw" }), Kind::Quiet, move |_, _, cx: &mut App| {
                let before = entry.clone();
                cx.spawn(async move |cx| {
                    let out = cx.background_executor().spawn(async { add() }).await;
                    *KNOWN.lock().unwrap_or_else(PoisonError::into_inner) = match out {
                        Ok(()) => (Some(Entry::Fine), Some("Done. Press the Windows key and type its name.".into())),
                        Err(e) => (Some(before), Some(e)),
                    };
                    cx.update(|cx| cx.refresh_windows());
                })
                .detach();
            })))
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;



    #[test]
    fn an_entry_that_opens_another_copy_is_named() {
        let (old, new) = (Path::new("C:/Q/old/Voltage/Voltage.exe"), Path::new("C:/Q/new/Voltage/Voltage.exe"));
        assert_eq!(state_of(false, None, new), Entry::Missing);
        assert_eq!(state_of(false, Some((old, true)), new), Entry::Missing);
        let (elsewhere, gone) = (state_of(true, Some((old, true)), new), state_of(true, Some((old, false)), new));
        assert_eq!((&elsewhere, &gone), (&Entry::Elsewhere(old.into()), &Entry::Gone(old.into())));
        assert_eq!(state_of(true, Some((Path::new("c:/q/NEW/Voltage/voltage.exe"), true)), new), Entry::Fine, "one path in other capitals");
        assert_eq!(state_of(true, None, new), Entry::Fine, "an installer made it");
        assert_eq!((words("Voltage", &Entry::Fine), press(&Entry::Fine)), (None, None));
        assert!(words("Voltage", &elsewhere).is_some_and(|w| w.starts_with("The Start menu opens another copy of Voltage: ") && w.contains("old")));
        assert!(words("Voltage", &gone).is_some_and(|w| w.contains("not there any more") && w.contains("old")));
        assert_eq!((press(&elsewhere), press(&gone)), (Some("Point it here"), Some("Point it here")));
        assert_eq!(press(&Entry::Missing), Some("Add it"));
    }

    /// An installer writes the entry again, and does not know what is kept of an older press.
    #[test]
    fn what_is_kept_counts_only_for_the_entry_that_it_was_kept_for() {
        let d = std::env::temp_dir().join(format!("quarter-start-menu-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (entry, note) = (d.join("Voltage.lnk"), note(&d, "Voltage"));
        assert!(note.ends_with("Voltage/start-menu.txt") && super::note(&d, "Wave").ends_with("Wavefront/start-menu.txt"));
        std::fs::create_dir_all(note.parent().unwrap()).unwrap();
        std::fs::write(&entry, "x").unwrap();
        assert_eq!(kept(&entry, &note), None, "nothing was kept");
        std::fs::write(&note, "C:/Q/old/Voltage.exe\n").unwrap();
        let at = |f: &Path, seconds: u64| std::fs::File::options().write(true).open(f).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds)).unwrap();
        at(&entry, 1_000);
        at(&note, 1_001);
        assert_eq!(kept(&entry, &note), Some("C:/Q/old/Voltage.exe".into()));
        at(&entry, 2_000);
        assert_eq!(kept(&entry, &note), None);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_program_inside_an_opened_zip_is_not_entered() {
        assert!(refused(Path::new("/tmp/Temp1_Kernel.zip/Kernel.exe"), Path::new("/tmp")).is_some());
        assert!(refused(Path::new("/work/Kernel.exe"), Path::new("/tmp")).is_none());
        // No path is part of the command.
        assert_eq!(MAKE.matches("$env:QUARTER_").count(), 3);
    }
}
