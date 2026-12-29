//! How Quarter apps find each other, with nothing running between them.
//!
//! Each app, when it starts, writes one small file that says where it is. Any other app can read those files, see
//! who is here, and start one with a file to open. No server, no account, and Quarter Hub is not needed.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use quarter_shell::theme::AppId;
use serde::{Deserialize, Serialize};

pub mod handover;
mod kinds;
pub mod told;
pub use kinds::{Kind, kind_of};
pub use quarter_versions::{whole, whole_over};

/// One Quarter app on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub app: AppId,
    pub version: String,
    pub program: PathBuf,
    /// What its program answers without opening a window, such as "explain". An older app answers nothing: it is
    /// never started to ask, since it would open its window and wait.
    pub answers: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct Card {
    version: String,
    program: PathBuf,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    answers: Vec<String>,
}

/// The word an app goes by in file names and links.
pub fn word(app: AppId) -> &'static str {
    match app {
        AppId::Voltage => "voltage",
        AppId::Pilot => "pilot",
        AppId::Statics => "statics",
        AppId::Kernel => "kernel",
        AppId::Entropy => "entropy",
        AppId::Control => "control",
        AppId::Wave => "wave",
        AppId::Hub => "hub",
    }
}

/// Where the apps leave their cards: `Quarter/apps` in the person's own settings folder.
pub fn cards_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA")?)
    } else {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        if cfg!(target_os = "macos") {
            home.join("Library/Application Support")
        } else {
            std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".config"))
        }
    };
    Some(base.join("Quarter").join("apps"))
}

/// Says "I am here". An app calls it when it starts. Nothing is written when the card is already right.
pub fn announce(dir: &Path, app: AppId, version: &str, program: &Path) -> std::io::Result<()> {
    announce_answering(dir, app, version, program, &[])
}

/// As [`announce`], and says what its program answers without a window: `--explain`, `--params`.
pub fn announce_answering(dir: &Path, app: AppId, version: &str, program: &Path, answers: &[&str]) -> std::io::Result<()> {
    let file = dir.join(format!("{}.json", word(app)));
    let text = serde_json::to_string_pretty(&Card { version: version.into(), program: program.into(), answers: answers.iter().map(|a| a.to_string()).collect() })?;
    if std::fs::read_to_string(&file).is_ok_and(|old| old == text) {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    // A reader sees the old card or the new one, never half of one.
    let half = dir.join(format!("{}.{}.tmp", word(app), std::process::id()));
    std::fs::write(&half, text)?;
    std::fs::rename(&half, &file)
}

/// What a look for one app found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    Here(Installed),
    /// It was here, and its program is no longer where its card says.
    Gone(PathBuf),
    /// Its card cannot be read. The app writes it again when it starts.
    Damaged(PathBuf),
    /// It never said that it is here.
    Never,
}

/// Looks for one app by its card.
pub fn look(dir: &Path, app: AppId) -> Found {
    let file = dir.join(format!("{}.json", word(app)));
    let text = match std::fs::read(&file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Found::Never,
        Err(_) => return Found::Damaged(file),
    };
    match serde_json::from_slice::<Card>(&text) {
        Ok(c) if !c.program.is_absolute() => Found::Damaged(file),
        Ok(c) if c.program.is_file() => Found::Here(Installed { app, version: c.version, program: c.program, answers: c.answers }),
        Ok(c) => Found::Gone(c.program),
        Err(_) => Found::Damaged(file),
    }
}

/// An app of the set that the Hub sits in: `SET/Kernel/Kernel.exe` beside `SET/Hub/Hub.exe`. None when the Hub is not in a
/// set (no other app stands beside it), and then the cards say what is here. In a set, what is not in it is not here, however
/// many older ones left a card.
pub fn look_set(hub_exe: &Path, app: AppId) -> Option<Found> {
    let dir = hub_exe.parent()?;
    // On a Mac the apps are bundles: `SET/Kernel.app/Contents/MacOS/Kernel` beside `SET/Hub.app/Contents/MacOS/Hub`.
    let bundle = dir.parent().and_then(Path::parent).filter(|b| dir.ends_with("Contents/MacOS") && b.extension().is_some_and(|e| e == "app"));
    let set = bundle.unwrap_or(dir).parent()?;
    let ext = if cfg!(windows) { ".exe" } else { "" };
    let program = |a: AppId| match bundle {
        Some(_) => set.join(format!("{}.app/Contents/MacOS/{}", a.name(), a.name())),
        None => set.join(a.name()).join(format!("{}{ext}", a.name())),
    };
    // A set is a folder with at least one app beside the Hub.
    if !AppId::ALL.into_iter().filter(|a| *a != AppId::Hub).any(|a| program(a).is_file()) {
        return None;
    }
    let program = program(app);
    if !program.is_file() {
        return Some(Found::Never);
    }
    // What it says about itself: the version file that its installer wrote, else only when the program was made. The
    // number of the Hub is not the number of another app.
    let told = if bundle.is_some() { set.join(format!("{}.app/Contents/Resources/version.txt", app.name())) } else { program.with_file_name("version.txt") };
    let version = std::fs::read_to_string(told).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| {
        let made = std::fs::metadata(&program).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        format!("built {}", day_and_time(made))
    });
    Some(Found::Here(Installed { app, version, program, answers: vec![] }))
}

/// "16 Dec 17:28" in UTC, from seconds since 1970.
fn day_and_time(secs: u64) -> String {
    let (days, rest) = ((secs / 86_400) as i64, secs % 86_400);
    // Civil date from a day count (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    let _ = y;
    let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(m - 1) as usize];
    format!("{d} {month} {:02}:{:02}", rest / 3_600, rest % 3_600 / 60)
}

/// The apps whose program is still where its card says.
pub fn installed(dir: &Path) -> Vec<Installed> {
    AppId::ALL.into_iter().filter_map(|app| if let Found::Here(i) = look(dir, app) { Some(i) } else { None }).collect()
}

/// Starts an app and stays with it for a moment, so one that stops at once is told and not just gone. What it says
/// goes into `log`. It waits for up to `stay`, so call it away from the window.
pub fn start(to: &Installed, path: Option<&Path>, log: &Path, stay: Duration) -> Result<(), String> {
    let name = to.app.name();
    let mut cmd = Command::new(&to.program);
    if let Some(p) = path {
        let full = std::path::absolute(p).map_err(|e| e.to_string())?;
        if !full.exists() {
            return Err(format!("{} is not there any more.", full.display()));
        }
        cmd.arg(full);
    }
    let said = log.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::File::create(log));
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(said.map_or_else(|_| Stdio::null(), Stdio::from));
    let mut child = cmd.spawn().map_err(|e| format!("{name} did not start: {e}."))?;
    let until = Instant::now() + stay;
    loop {
        match child.try_wait() {
            // One that is open already may take the file and end well at once.
            Ok(Some(s)) if s.success() => return Ok(()),
            Ok(Some(s)) => {
                let last = last_words(&std::fs::read(log).unwrap_or_default());
                return Err(format!("{name} stopped right after it started ({s}).{}", last.map_or(String::new(), |l| format!(" It said: {l}"))));
            }
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(50)),
            _ => break,
        }
    }
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// The last line of what a program said that tells something.
fn last_words(said: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(&said[said.len().saturating_sub(8192)..]).into_owned();
    let line = text.lines().map(str::trim).rfind(|l| !l.is_empty() && !l.starts_with("note:"))?;
    Some(if line.chars().count() > 160 { line.chars().take(160).collect::<String>() + "…" } else { line.to_string() })
}

/// Starts an app with a file or folder to open, and leaves it running by itself. `line` counts from 1.
pub fn open(to: &Installed, path: &Path, line: Option<usize>) -> Result<(), String> {
    let full = std::path::absolute(path).map_err(|e| e.to_string())?;
    if !full.exists() {
        return Err(format!("{} is not there any more.", full.display()));
    }
    let mut cmd = Command::new(&to.program);
    cmd.arg(full).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(n) = line {
        cmd.args(["--line".to_string(), n.to_string()]);
    }
    let mut child = cmd.spawn().map_err(|e| format!("{} did not start: {e}", to.app.name()))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("quarter-link-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn set_with(names: &[&str], tag: &str) -> PathBuf {
        let d = folder(tag);
        for n in names {
            let ext = if cfg!(windows) { ".exe" } else { "" };
            std::fs::create_dir_all(d.join(n)).unwrap();
            std::fs::write(d.join(n).join(format!("{n}{ext}")), b"x").unwrap();
        }
        d
    }

    #[test]
    fn a_day_is_written_plainly() {
        assert_eq!(day_and_time(1_797_442_080), "16 Dec 17:28");
    }

    #[test]
    fn the_hub_opens_the_app_of_its_own_set_and_says_when_one_is_not_there() {
        let set = set_with(&["Hub", "Kernel", "Control"], "set");
        let hub = set.join("Hub").join(if cfg!(windows) { "Hub.exe" } else { "Hub" });
        let Some(Found::Here(k)) = look_set(&hub, AppId::Kernel) else { panic!("Kernel is in the set") };
        assert_eq!(k.program.parent().unwrap(), set.join("Kernel"));
        assert!(k.version.contains("built"), "{}", k.version);
        assert_eq!(look_set(&hub, AppId::Voltage), Some(Found::Never), "not in the set is not here");
        // A version file written at build time is what it says.
        std::fs::write(set.join("Control").join("version.txt"), "0.0.5 (abc1234)\n").unwrap();
        let Some(Found::Here(c)) = look_set(&hub, AppId::Control) else { panic!() };
        assert_eq!(c.version, "0.0.5 (abc1234)");
        // Alone in a folder, the Hub is not in a set.
        let alone = set_with(&["Hub"], "alone");
        assert_eq!(look_set(&alone.join("Hub").join(if cfg!(windows) { "Hub.exe" } else { "Hub" }), AppId::Kernel), None);
    }

    #[test]
    fn the_hub_finds_the_bundles_beside_its_own_bundle() {
        let set = folder("bundles");
        for n in ["Hub", "Kernel"] {
            std::fs::create_dir_all(set.join(format!("{n}.app/Contents/MacOS"))).unwrap();
            std::fs::create_dir_all(set.join(format!("{n}.app/Contents/Resources"))).unwrap();
            std::fs::write(set.join(format!("{n}.app/Contents/MacOS/{n}")), b"x").unwrap();
        }
        std::fs::write(set.join("Kernel.app/Contents/Resources/version.txt"), "0.0.5\n").unwrap();
        let hub = set.join("Hub.app/Contents/MacOS/Hub");
        let Some(Found::Here(k)) = look_set(&hub, AppId::Kernel) else { panic!("Kernel is in the set") };
        assert_eq!((k.program, k.version.as_str()), (set.join("Kernel.app/Contents/MacOS/Kernel"), "0.0.5"));
        assert_eq!(look_set(&hub, AppId::Pilot), Some(Found::Never), "not beside it is not here");
        std::fs::remove_dir_all(set).unwrap();
    }

    #[test]
    fn an_app_that_says_it_is_here_is_found_until_its_program_goes() {
        let d = folder("here");
        let program = d.join("voltage-program");
        assert_eq!(installed(&d), vec![], "no folder yet is no apps, not an error");
        announce(&d, AppId::Voltage, "0.1.0", &program).unwrap();
        assert_eq!(installed(&d), vec![], "a card without its program is not an app");
        std::fs::write(&program, "x").unwrap();
        assert_eq!(installed(&d), vec![Installed { app: AppId::Voltage, version: "0.1.0".into(), program: program.clone(), answers: vec![] }]);
        announce(&d, AppId::Voltage, "0.2.0", &program).unwrap();
        assert_eq!(installed(&d)[0].version, "0.2.0", "the newest one that ran is the one that opens");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_broken_or_relative_card_is_left_out() {
        let d = folder("broken");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("pilot.json"), "{").unwrap();
        std::fs::write(d.join("statics.json"), r#"{"version":"1","program":"statics.exe"}"#).unwrap();
        std::fs::write(d.join("someone-else.json"), r#"{"version":"1","program":"/bin/sh"}"#).unwrap();
        assert_eq!(installed(&d), vec![]);
        assert_eq!(look(&d, AppId::Pilot), Found::Damaged(d.join("pilot.json")));
        assert_eq!(look(&d, AppId::Statics), Found::Damaged(d.join("statics.json")));
        assert_eq!(look(&d, AppId::Kernel), Found::Never);
        announce(&d, AppId::Pilot, "1", &d.join("gone")).unwrap();
        assert_eq!(look(&d, AppId::Pilot), Found::Gone(d.join("gone")), "a start writes a damaged card again");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn an_app_that_stops_at_once_is_told_with_its_last_words() {
        use std::os::unix::fs::PermissionsExt;
        let d = folder("stops");
        std::fs::create_dir_all(&d).unwrap();
        let log = d.join("Hub/kernel-start.txt");
        let run = |script: &str, mode: u32| {
            let program = d.join("kernel");
            std::fs::write(&program, script).unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(mode)).unwrap();
            start(&Installed { app: AppId::Kernel, version: "1".into(), program, answers: vec![] }, None, &log, Duration::from_millis(400))
        };
        let e = run("#!/bin/sh\necho first >&2\necho 'libvulkan is missing' >&2\necho 'note: run again' >&2\nexit 3\n", 0o755).unwrap_err();
        assert!(e.contains("stopped right after it started (exit status: 3)") && e.ends_with("It said: libvulkan is missing"), "{e}");
        assert!(run("#!/bin/sh\nexit 1\n", 0o755).unwrap_err().ends_with("(exit status: 1)."));
        assert_eq!(run("#!/bin/sh\nexit 0\n", 0o755), Ok(()));
        assert_eq!(run("#!/bin/sh\nsleep 1\nexit 1\n", 0o755), Ok(()), "one that stays is running");
        assert!(run("x", 0o644).unwrap_err().starts_with("Kernel did not start: "), "a program that may not run");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_file_that_is_gone_is_said_so_and_nothing_starts() {
        let to = Installed { app: AppId::Pilot, version: "1".into(), program: "/no/such/program".into(), answers: vec![] };
        assert!(open(&to, Path::new("/no/such/file.ulg"), None).unwrap_err().contains("not there any more"));
    }

    /// Without a version file nobody knows the version: the Hub's own number is not the app's.
    #[test]
    fn a_set_without_version_files_gives_no_number_as_the_version() {
        let set = set_with(&["Hub", "Kernel"], "nonumber");
        let Some(Found::Here(k)) = look_set(&set.join("Hub").join(if cfg!(windows) { "Hub.exe" } else { "Hub" }), AppId::Kernel) else { panic!("Kernel is in the set") };
        assert!(k.version.starts_with("built "), "{}", k.version);
    }

}
