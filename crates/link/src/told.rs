//! What an app worked out about one of its files, left beside it for the others. Statics knows the weight of a part, and
//! Pilot needs it for the balance of an aircraft: so Statics writes it down when the part is saved, and Pilot reads it
//! without having to build the part itself. No app has to run for another, and the numbers say when they are old.
//!
//! The notes stand under `.quarter/told` beside the file, one for each.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use quarter_versions::Sum;

/// Grams, and millimetres from the origin of the part.
pub const MASS: &str = "mass g";
pub const CENTRE: &str = "centre mm";
pub const SIZE: &str = "size mm";
/// Around the centre of the part, along its x, y and z. It belongs to the mass that stands beside it.
pub const INERTIA: &str = "inertia g mm2";

#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    pub by: String,
    pub values: BTreeMap<String, Vec<f64>>,
    /// The file is still the one that this was worked out for.
    pub fresh: bool,
}

impl Told {
    pub fn one(&self, name: &str) -> Option<f64> {
        self.values.get(name)?.first().copied()
    }
}

fn note(file: &Path) -> Option<PathBuf> {
    Some(file.parent()?.join(".quarter").join("told").join(format!("{}.txt", file.file_name()?.to_str()?)))
}

fn sum(file: &Path) -> Option<String> {
    std::fs::File::open(file).ok().and_then(|mut f| Sum::of(&mut f).ok()).map(|s| s.0)
}

/// The size of a file and when it was changed: with both the same, it is not read again to see whether it is the same.
fn looks(file: &Path) -> Option<String> {
    let m = std::fs::metadata(file).ok()?;
    Some(format!("{} {}", m.len(), m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos()))
}

fn put(to: &Path, text: &str) -> Result<(), String> {
    let half = to.with_extension("half");
    to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&half, text)).and_then(|()| std::fs::rename(&half, to)).map_err(|e| e.to_string())
}

/// How a file looked before it was read, for [`tell_of`].
#[derive(Debug, Clone, PartialEq)]
pub struct Before(Option<String>);

pub fn before(file: &Path) -> Before {
    Before(looks(file))
}

/// Leaves what was worked out about a file beside it. The caller knows that the values are of the file as it is now.
pub fn tell(file: &Path, by: &str, values: &[(&str, &[f64])]) -> Result<(), String> {
    tell_of(file, &before(file), by, values)
}

/// As [`tell`], for values that took a while to work out: `seen` was taken before the file was read. When the file changed since,
/// as one that is still being copied does, nothing is left, or the values of the old bytes would stand as those of the new ones.
pub fn tell_of(file: &Path, seen: &Before, by: &str, values: &[(&str, &[f64])]) -> Result<(), String> {
    let to = note(file).ok_or("the file has no place")?;
    let sum = sum(file).ok_or("the file cannot be read")?;
    if before(file) != *seen {
        return Err("the file changed while it was read".into());
    }
    let mut s = format!("quarter told 1\nby {by}\nof {sum}\n");
    if let Some(l) = &seen.0 {
        s += &format!("at {l}\n");
    }
    for (name, v) in values.iter().filter(|x| x.1.iter().all(|v| v.is_finite())) {
        s += &format!("{name} = {}\n", v.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" "));
    }
    if std::fs::read_to_string(&to).is_ok_and(|old| old == s) {
        return Ok(());
    }
    put(&to, &s)
}

/// What is known about a file, and whether that is still true. Nothing when the file is gone.
pub fn ask(file: &Path) -> Option<Told> {
    let now = looks(file)?;
    let at = note(file)?;
    let text = std::fs::read_to_string(&at).ok()?;
    let mut l = text.lines();
    (l.next()? == "quarter told 1").then_some(())?;
    let by = l.next()?.strip_prefix("by ")?.to_string();
    let of = l.next()?.strip_prefix("of ")?;
    let values = l.filter_map(|l| { let (k, v) = l.split_once(" = ")?; Some((k.to_string(), v.split(' ').map(|v| v.parse::<f64>().ok().filter(|v| v.is_finite())).collect::<Option<Vec<_>>>()?)) }).collect();
    let seen = text.lines().nth(3).and_then(|l| l.strip_prefix("at "));
    // A file can change again in the step of a coarse clock in which it was written (two seconds on FAT), and look
    // the same. Its look is taken for it only when the note came three seconds or more after the file.
    let changed = |p: &Path| std::fs::metadata(p).ok()?.modified().ok();
    let after = |from: Option<std::time::SystemTime>, to: Option<std::time::SystemTime>| from.zip(to).is_some_and(|(f, t)| t.duration_since(f).is_ok_and(|d| d.as_secs() >= 3));
    let rested = after(changed(file), changed(&at));
    let fresh = (rested && seen == Some(now.as_str())) || sum(file)? == of;
    // The same file with another time, such as a copy: the next one who asks need not read it whole again.
    if fresh && let Some(old) = seen.filter(|o| *o != now) {
        let _ = put(&at, &text.replacen(&format!("\nat {old}\n"), &format!("\nat {now}\n"), 1));
    } else if fresh && !rested && after(changed(file), Some(std::time::SystemTime::now())) {
        // Read whole and found the same: the note is written again, so that it is the later one from now on.
        let _ = put(&at, &text);
    }
    Some(Told { by, values, fresh })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_app_tells_and_another_asks() {
        let d = std::env::temp_dir().join(format!("quarter-told-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("sled.part");
        std::fs::write(&f, "one").unwrap();
        assert!(ask(&f).is_none());
        tell(&f, "Statics", &[(MASS, &[12.5]), (CENTRE, &[1., 0., -2.25]), ("odd", &[f64::NAN])]).unwrap();
        let t = ask(&f).unwrap();
        assert_eq!((t.by.as_str(), t.fresh, t.one(MASS), t.values[CENTRE].clone(), t.values.len()), ("Statics", true, Some(12.5), vec![1., 0., -2.25], 2));
        // The part changed, and nobody weighed it again.
        std::fs::write(&f, "two").unwrap();
        assert!(!ask(&f).unwrap().fresh);
        // A copy has another time and the same bytes.
        std::fs::write(&f, "one").unwrap();
        assert!(ask(&f).unwrap().fresh);
        let seen = std::fs::read_to_string(note(&f).unwrap()).unwrap();
        assert!(seen.contains(&format!("\nat {}\n", looks(&f).unwrap())) && ask(&f).unwrap().one(MASS) == Some(12.5));
        // And one that is gone weighs nothing.
        std::fs::remove_file(&f).unwrap();
        assert!(ask(&f).is_none());
        std::fs::write(&f, "two").unwrap();
        std::fs::write(note(&f).unwrap(), "something else").unwrap();
        assert!(ask(&f).is_none());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn what_was_worked_out_of_half_a_file_is_not_left_beside_the_whole_one() {
        let d = std::env::temp_dir().join(format!("quarter-told-half-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("flight.ulg");
        std::fs::write(&f, "half").unwrap();
        let seen = before(&f);
        // The rest of the copy comes while the first half is worked on.
        std::fs::write(&f, "half and the rest").unwrap();
        assert!(tell_of(&f, &seen, "Pilot", &[("air s", &[30.])]).unwrap_err().contains("changed while"));
        assert!(ask(&f).is_none());
        // Read again, it is left.
        let seen = before(&f);
        tell_of(&f, &seen, "Pilot", &[("air s", &[60.])]).unwrap();
        let t = ask(&f).unwrap();
        assert!(t.fresh && t.one("air s") == Some(60.));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn inertia_is_passed_on_with_the_mass_it_belongs_to() {
        let d = std::env::temp_dir().join(format!("quarter-told-inertia-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("wheel.part");
        std::fs::write(&f, "a wheel").unwrap();
        // A steel cube of 10 mm: 7.85 g, and 7.85 g * (10 mm)² / 6 = 130.833… g·mm² around each axis.
        let i = 7.85 * 100. / 6.;
        tell(&f, "Statics", &[(MASS, &[7.85]), (INERTIA, &[i, i, i])]).unwrap();
        let t = ask(&f).unwrap();
        std::fs::remove_dir_all(d).unwrap();
        // Every digit comes back, so whoever asks works with the same number.
        assert_eq!((t.one(MASS), t.values[INERTIA].as_slice()), (Some(7.85), &[i, i, i][..]));
    }

    /// A disk that keeps time in steps of two seconds (FAT: https://learn.microsoft.com/en-us/windows/win32/sysinfo/file-times)
    /// gives a second write in the same step the same moment, and a number changed in place keeps the length.
    #[test]
    fn a_part_changed_in_the_same_tick_of_the_clock_is_not_weighed_as_before() {
        let d = std::env::temp_dir().join(format!("quarter-told-tick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("arm.part");
        std::fs::write(&f, "wall 10 mm").unwrap();
        let at = std::fs::metadata(&f).unwrap().modified().unwrap();
        tell(&f, "Statics", &[(MASS, &[12.5])]).unwrap();
        assert!(ask(&f).unwrap().fresh);
        std::fs::write(&f, "wall 20 mm").unwrap();
        std::fs::File::options().write(true).open(&f).unwrap().set_modified(at).unwrap();
        let fresh = ask(&f).unwrap().fresh;
        std::fs::remove_dir_all(d).unwrap();
        assert!(!fresh, "the wall is twice as thick, and the old weight is given as true");
    }
}
