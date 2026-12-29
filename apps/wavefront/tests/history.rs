//! Row 147: the revision history of an optical design, through the real program.

mod common;
use common::{wavefront, Dir};

const A: &str = "surface,radius_mm,thickness_mm,glass,semi_diameter_mm\n1,50,4,N-BK7,6\n2,-50,46,air,6\n";

#[test]
fn row_147_the_revision_history_of_an_optical_design() {
    let d = Dir::new("j147");
    let log = d.0.join("design.log").to_string_lossy().into_owned();
    let a = d.file("a.csv", A);
    let b = d.file("b.csv", &A.replace("1,50,4,N-BK7", "1,48.5,4,N-K5"));
    let c = d.file("c.csv", &format!("{}3,inf,1,air,7\n", A.replace("1,50,4,N-BK7", "1,48.5,3.8,N-K5")));
    let add = |file: &str, rev: &str, why: &str| wavefront(&["history", "add", &log, file, &format!(", revision {rev}, by Ana Ruiz, why {why}")]);
    let r = add(&a, "A", "first design");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let r = add(&b, "B", "cheaper glass");
    assert!(r.code == 0 && r.out.contains("surface 1 radius 50 to 48.5 (-1.5); surface 1 glass N-BK7 to N-K5"), "{}{}", r.out, r.err);
    assert_eq!(add(&c, "C", "thinner front").code, 0);
    // The list says who, why and what.
    let r = wavefront(&["history", "show", &log]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Revision A").contains("by Ana Ruiz: first design") && r.line("Revision C").contains("thinner front. Changed: surface 1 thickness 4 to 3.8 (-0.2); surface 3 was added"), "{}", r.out);
    let r = wavefront(&["history", "diff", &log, ", from C, to A"]);
    assert!(r.code == 0 && r.out.contains("surface 1 radius 48.5 to 50 (+1.5)") && r.out.contains("surface 3 was removed"), "{}{}", r.out, r.err);
    // An old revision comes back as it was.
    let old = d.0.join("old.csv").to_string_lossy().into_owned();
    assert_eq!(wavefront(&["history", "get", &log, ", revision A", "--to", &old]).code, 0);
    assert_eq!(std::fs::read_to_string(&old).unwrap(), A);
    // Which revision is on the bench?
    assert_eq!(wavefront(&["history", "check", &log, &c]).code, 0);
    let r = wavefront(&["history", "check", &log, &b]);
    assert!(r.code == 3 && r.out.contains("the old revision B; the newest is C"), "{}{}", r.out, r.err);
    let other = d.file("other.csv", &A.replace("50,4", "51,4"));
    assert!(wavefront(&["history", "check", &log, &other]).out.contains("none of the revisions"));
    // The same name, the same lens, and a change without a reason are refused, and the file stays as it was.
    let kept = std::fs::read_to_string(&log).unwrap();
    assert_eq!(add(&a, "b", "again").code, 2);
    assert_eq!(add(&c, "D", "nothing").code, 2);
    assert_eq!(wavefront(&["history", "add", &log, &a, ", revision D, by Ana Ruiz"]).code, 2);
    assert_eq!(std::fs::read_to_string(&log).unwrap(), kept);
    // A number changed later, or a file that lost its end, is found, and nothing is added to it.
    for (name, text) in [("changed.log", kept.replacen("| 1,48.5,4,N-K5", "| 1,48.6,4,N-K5", 1)), ("cut.log", kept[..kept.len() - 40].to_string())] {
        let file = d.file(name, &text);
        let r = wavefront(&["history", "show", &file]);
        assert!(r.code == 5 && r.out.contains("Not checked history"), "{name}: {}{}", r.out, r.err);
        assert_eq!(wavefront(&["history", "add", &file, &a, ", revision D, by Ana Ruiz, why back again"]).code, 5);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    }
    // Without its last revision the file is a sound older history. That cannot be found, so the end is named.
    let older = d.file("older.log", &kept[..kept.find("revision C\n").unwrap()]);
    let r = wavefront(&["history", "check", &older, &b]);
    assert!(r.code == 0 && r.out.contains("The history ends with revision B of ") && r.out.contains("would not be seen"), "{}{}", r.out, r.err);
    assert_eq!(wavefront(&["history", "show", &a]).code, 2);
}

/// A new file in the place of the old one belonged to the person who added last, and in a shared folder the others could not open it any
/// more. The old file has a second name here: it has the new lines too only when they were written into that file.
#[test]
fn a_new_revision_goes_to_the_end_of_the_same_file() {
    let d = Dir::new("j147-same");
    let log = d.0.join("design.log").to_string_lossy().into_owned();
    let add = |file: &str, rev: &str| wavefront(&["history", "add", &log, file, &format!(", revision {rev}, by Ana Ruiz, why a change")]);
    assert_eq!(add(&d.file("a.csv", A), "A").code, 0);
    let (kept, held) = (std::fs::read_to_string(&log).unwrap(), d.0.join("held.log"));
    std::fs::hard_link(&log, &held).unwrap();
    let r = add(&d.file("b.csv", &A.replace("50,4", "51,4")), "B");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let now = std::fs::read_to_string(&log).unwrap();
    assert_eq!(std::fs::read_to_string(&held).unwrap(), now);
    assert!(now.starts_with(&kept) && now.contains("\nrevision B\n"), "{now}");
    let r = wavefront(&["history", "show", &log]);
    assert!(r.code == 0 && r.out.contains("2 revisions"), "{}{}", r.out, r.err);
}

/// Two adds at one moment: both start from the same history, and the seal of the second one does not fit. While one adds, the other is refused.
#[test]
fn a_second_add_at_the_same_moment_is_refused_and_no_revision_is_lost() {
    let d = Dir::new("j147-two");
    let log = d.0.join("design.log").to_string_lossy().into_owned();
    let lock = d.0.join("design.log.lock");
    let add = |file: &str, rev: &str| wavefront(&["history", "add", &log, file, &format!(", revision {rev}, by Ana Ruiz, why a change")]);
    assert_eq!(add(&d.file("a.csv", A), "A").code, 0);
    assert!(!lock.exists());
    let kept = std::fs::read_to_string(&log).unwrap();
    let b = d.file("b.csv", &A.replace("50,4", "51,4"));
    // The other add is at work.
    std::fs::write(&lock, "").unwrap();
    let r = add(&b, "B");
    assert!(r.code == 2 && r.err.contains("nothing was added") && r.err.contains("design.log.lock"), "{}{}", r.out, r.err);
    assert!(lock.exists(), "it belongs to the other one");
    assert_eq!(std::fs::read_to_string(&log).unwrap(), kept);
    assert_eq!(wavefront(&["history", "show", &log]).code, 0, "reading goes on");
    std::fs::remove_file(&lock).unwrap();
    assert_eq!(add(&b, "B").code, 0);
    // A refused add leaves nothing behind either.
    assert_eq!(add(&b, "C").code, 2);
    assert!(!lock.exists());
}

/// A shared folder can let a person change the history and make no new file. No lock can stand there, and the
/// revision is added all the same.
#[cfg(unix)]
#[test]
fn a_history_in_a_folder_that_takes_no_new_file_still_gets_its_revision() {
    use std::os::unix::fs::PermissionsExt;
    let d = Dir::new("j147-closed");
    let log = d.0.join("design.log").to_string_lossy().into_owned();
    let (a, b) = (d.file("a.csv", A), d.file("b.csv", &A.replace("50,4", "51,4")));
    assert_eq!(wavefront(&["history", "add", &log, &a, ", revision A, by Ana Ruiz, why a change"]).code, 0);
    let kept = std::fs::read_to_string(&log).unwrap();
    // The same history as an editor may save it: in UTF-16, with its mark.
    let wide = d.0.join("wide.log").to_string_lossy().into_owned();
    std::fs::write(&wide, format!("\u{feff}{kept}").encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>()).unwrap();
    let add = |to: &str| {
        std::fs::set_permissions(&d.0, std::fs::Permissions::from_mode(0o555)).unwrap();
        let r = wavefront(&["history", "add", to, &b, ", revision B, by Ana Ruiz, why a change"]);
        std::fs::set_permissions(&d.0, std::fs::Permissions::from_mode(0o755)).unwrap();
        r
    };
    let r = add(&log);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let now = std::fs::read_to_string(&log).unwrap();
    assert!(now.starts_with(&kept) && now.contains("\nrevision B\n"), "{now}");
    let r = wavefront(&["history", "show", &log]);
    assert!(r.code == 0 && r.out.contains("2 revisions"), "{}{}", r.out, r.err);
    // Lines in UTF-8 at the end of it would shut the revisions before them.
    add(&wide);
    let r = wavefront(&["history", "show", &wide]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}
