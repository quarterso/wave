//! An app's engine is shipped once, inside the program of its window. The command line beside it (`cli\entropy.exe`,
//! `statics-part.exe`) is this small launcher under that name: it starts the app's program with one word in front
//! (`--cli`, `--part`), passes on what it was given, and ends with the same exit code.
//!
//! The window's program is built without a console on Windows. So the launcher gives it pipes, and copies what comes out
//! of them: that works in a terminal, in a script and under another program alike.

use std::path::{Path, PathBuf};

/// The app's program and the word that makes it a command line, by the launcher's own name without its ending.
pub fn target(stem: &str) -> Option<(&'static str, &'static str)> {
    match stem.to_ascii_lowercase().as_str() {
        "entropy" => Some(("Entropy", "--cli")),
        "statics-part" => Some(("Statics", "--part")),
        _ => None,
    }
}

/// The file name of an app's program on this system.
pub fn program(app: &str) -> String {
    if cfg!(windows) { format!("{app}.exe") } else { app.to_string() }
}

/// Where the app's program is, seen from the launcher: in the same folder (`Statics\statics-part.exe`), or one above
/// (`Entropy\cli\entropy.exe`). Never anywhere else, so no other program of that name is started.
pub fn find(launcher: &Path, app: &str) -> Option<PathBuf> {
    let dir = launcher.parent()?;
    let name = program(app);
    [Some(dir), dir.parent()].into_iter().flatten().map(|d| d.join(&name)).find(|p| p.is_file() && !same(p, launcher))
}

fn same(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// For the window's program, when it is started as a command line by hand in a terminal on Windows: it has no console
/// of its own, so it takes the one it was started from, and what it prints is seen. Under the launcher this changes
/// nothing, because the pipes are already there. Does nothing on other systems.
pub fn use_parent_console() {
    #[cfg(windows)]
    win::use_parent_console();
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    type Handle = *mut c_void;
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    const STD_OUTPUT: u32 = -11i32 as u32;
    const STD_ERROR: u32 = -12i32 as u32;
    const GENERIC_READ_WRITE: u32 = 0x8000_0000 | 0x4000_0000;
    const SHARE_READ_WRITE: u32 = 1 | 2;
    const OPEN_EXISTING: u32 = 3;
    const FILE_TYPE_UNKNOWN: u32 = 0;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process: u32) -> i32;
        fn GetStdHandle(which: u32) -> Handle;
        fn SetStdHandle(which: u32, handle: Handle) -> i32;
        fn GetFileType(handle: Handle) -> u32;
        fn CreateFileW(name: *const u16, access: u32, share: u32, security: *const c_void, how: u32, flags: u32, template: Handle) -> Handle;
    }

    pub fn use_parent_console() {
        // SAFETY: plain calls into kernel32 with constants and a NUL-ended name that lives through the call.
        unsafe {
            if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
                return;
            }
            for which in [STD_OUTPUT, STD_ERROR] {
                let h = GetStdHandle(which);
                // A pipe or a file that the starter gave stays. Only where nothing usable is there, the console is taken.
                if h.is_null() || h as isize == -1 || GetFileType(h) == FILE_TYPE_UNKNOWN {
                    let name: Vec<u16> = "CONOUT$\0".encode_utf16().collect();
                    let out = CreateFileW(name.as_ptr(), GENERIC_READ_WRITE, SHARE_READ_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut());
                    if !out.is_null() && out as isize != -1 {
                        SetStdHandle(which, out);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_launcher_knows_its_app_and_no_other_name_does() {
        assert_eq!(target("entropy"), Some(("Entropy", "--cli")));
        assert_eq!(target("Entropy"), Some(("Entropy", "--cli")), "Windows does not mind capitals");
        assert_eq!(target("statics-part"), Some(("Statics", "--part")));
        for other in ["quarter-launch", "voltage", "", "entropy-app", "statics"] {
            assert_eq!(target(other), None, "{other}");
        }
    }

    #[test]
    fn the_app_is_found_beside_or_one_folder_above_and_nowhere_else() {
        let root = std::env::temp_dir().join(format!("quarter-launch-find-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Entropy/cli")).unwrap();
        std::fs::create_dir_all(root.join("Statics")).unwrap();
        let (app, part) = (root.join("Entropy").join(program("Entropy")), root.join("Statics").join(program("Statics")));
        let launcher = root.join("Entropy/cli").join(program("entropy"));
        assert_eq!(find(&launcher, "Entropy"), None, "not there yet");
        std::fs::write(&app, "x").unwrap();
        std::fs::write(&part, "x").unwrap();
        std::fs::write(&launcher, "y").unwrap();
        assert_eq!(find(&launcher, "Entropy"), Some(app.clone()), "one folder above");
        assert_eq!(find(&root.join("Statics").join(program("statics-part")), "Statics"), Some(part), "in the same folder");
        assert_eq!(find(&launcher, "Statics"), None, "an app two folders away is not taken");
        // The launcher never takes itself for the app.
        assert_eq!(find(&app, "Entropy"), None, "never itself");
        let _ = std::fs::remove_dir_all(&root);
    }
}
