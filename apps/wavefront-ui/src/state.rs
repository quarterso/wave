//! What Wave's window has open, and what its commands do. The judgement is the command line's: the text of a result is
//! what `wave check` and `wave calc` print, cut into rows, and nothing in this file decides PASS or FAIL.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui::{Context, Entity, EntityInputHandler, FocusHandle, KeyDownEvent, PathPromptOptions, Subscription, Window, prelude::*};
use quarter_kit::c;
use quarter_kit::drafts::{Work, unfiled};
use quarter_kit::input::{Input, InputEvent};
use quarter_kit::inputs::{self, Inputs, Look};
use quarter_kit::report::As;
use quarter_report::Report;
use quarter_shell::theme::Theme;

use crate::design::LEFT;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Lens,
    Check,
    Calc,
    Jobs,
}

/// What a line of the result says first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Word {
    Pass,
    Fail,
    NotChecked,
}

/// One line of what the command line prints, as the window shows it. `word` is set on a verdict.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Row {
    pub word: Option<Word>,
    pub text: String,
}

/// The result of one run: every line the command line prints, its exit code, or why nothing was calculated.
#[derive(Clone, Debug)]
pub struct Shown {
    pub rows: Vec<Row>,
    pub code: u8,
    pub error: Option<String>,
}

/// The word a verdict line starts with, as `wave` writes it: the result, then padding.
pub fn word_of(line: &str) -> Option<Word> {
    // "Not checked:" with a colon heads the list of a sign-off block, and is no verdict.
    if line.starts_with("Not checked ") {
        Some(Word::NotChecked)
    } else if line.starts_with("PASS ") {
        Some(Word::Pass)
    } else if line.starts_with("FAIL ") {
        Some(Word::Fail)
    } else {
        None
    }
}

impl Shown {
    pub fn of_text(text: &str, code: u8) -> Shown {
        Shown { rows: text.lines().filter(|l| !l.trim().is_empty()).map(|l| Row { word: word_of(l), text: l.to_string() }).collect(), code, error: None }
    }

    /// Nothing was calculated, and the reason is all there is to show: never a number.
    pub fn refused(why: impl Into<String>) -> Shown {
        Shown { rows: vec![], code: 2, error: Some(why.into()) }
    }
}

/// What a calc line says, as `wave calc LINE` prints it. None for an empty line. A line that cannot be read says why.
pub fn calc_line(line: &str) -> Option<Shown> {
    let l = line.trim();
    if l.is_empty() {
        return None;
    }
    let low = l.to_lowercase();
    // The command line takes a file name or an option in this place; the window reads one line only.
    if l.starts_with('-') || low.ends_with(".csv") || low.ends_with(".txt") {
        return Some(Shown::refused("write one line such as: beam, wavelength 1064 nm, waist 0.5 mm. A file or an option is not a line"));
    }
    let out = wavefront::run(&["calc".to_string(), l.to_string()]);
    if out.code == 2 {
        return Some(Shown::refused(refusal_text(out.stderr.trim().trim_start_matches("wave: "))));
    }
    // Numbers that overflowed come back as NaN or inf and the engine judges them FAIL. The window works the line out at every key,
    // so a typist passes through such lines: nothing could be judged there, and it must not read as a failure.
    if has_no_number(&out.stdout) {
        return Some(Shown { rows: vec![Row { word: Some(Word::NotChecked), text: "Not checked  the numbers in this line are too large or too small to work out".into() }], code: 5, error: None });
    }
    Some(Shown::of_text(&out.stdout, out.code))
}

/// The window reads one line, so a refusal names it as line 1, and a number too large to read says how to fix it.
fn refusal_text(why: &str) -> String {
    let named = if why.starts_with("line ") { why.to_string() } else { format!("line 1: {why}") };
    if named.contains("too large a number") { format!("{named}. Write a smaller number, or a smaller unit") } else { named }
}

/// Whether a result has a value that is not a number (NaN) or infinite, which the engine writes as "inf". The word "infinity"
/// is no such value: "the image is at infinity" is a good answer, and the other results of that line count.
fn has_no_number(text: &str) -> bool {
    text.contains("not a number") || text.split(|c: char| !c.is_alphanumeric()).any(|w| w.eq_ignore_ascii_case("nan") || w.eq_ignore_ascii_case("inf"))
}

/// A file that was read, or an example that is part of the program.
#[derive(Clone, Debug)]
pub struct Source {
    pub name: String,
    pub text: String,
    pub path: Option<PathBuf>,
    /// The SHA-256 of the file as it is on the disk. None for an example, whose text is all there is.
    pub sha256: Option<String>,
    /// The file as it was right before it was read, to see that it changes. Nothing for an example.
    pub seen: Inputs,
}

/// Reads a text file as the command line does: UTF-8, or UTF-16 with its mark, and not Excel.
pub fn read_source(path: &Path) -> Result<Source, String> {
    let name = path.display().to_string();
    if [".xlsx", ".xlsm", ".xls"].iter().any(|e| name.to_lowercase().ends_with(e)) {
        return Err("Excel files are not read. In Excel choose Save As, pick CSV UTF-8, and open that file.".into());
    }
    let seen = Inputs::of([path]);
    // The check runs as the file is opened, so the window takes no more of one than it does of any sheet.
    let bytes = quarter_report::read_file(path, quarter_kit::disk::LARGEST_SHEET).map_err(|e| format!("{name}: {e}"))?;
    let sha256 = Some(quarter_report::sha256(&bytes));
    let text = wavefront::text_of(&name, bytes).map_err(|e| format!("{e}. If it is a CSV file, save it again: in Excel as CSV UTF-8, in Notepad with the encoding UTF-8."))?;
    Ok(Source { name, text, path: Some(path.to_path_buf()), sha256, seen })
}

/// A measured file starts with a header that names the columns quantity and value; a spec has no header. The name of a
/// file says nothing sure: `results.csv` and `inspection.csv` held the wrong slot before.
pub fn is_measured(text: &str) -> bool {
    text.trim_start_matches('\u{feff}').lines().map(str::trim).find(|l| !wavefront::blank_row(l) && !wavefront::is_comment(l)).is_some_and(|l| {
        let head: Vec<String> = l.split(',').map(|c| c.trim().to_lowercase()).collect();
        head.iter().any(|c| c == "quantity") && head.iter().any(|c| c == "value")
    })
}

/// What a file is for, by what is in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Holds {
    Spec,
    /// A measured file that names its own columns.
    Measured,
    /// Anything else: it may be a table of a bench, which needs a layout.
    Table,
    Layout,
    SignOff,
}

/// A sign-off names who signs, or gives their statement, and holds no numbers to check. One with a wrong line is still one:
/// Open sign-off says what is wrong with it. A line with cells, no colon in the first, and a plain number or a limit in one is a
/// row of a table or of a spec. A statement can go on over some lines, with numbers in them, up to the next line of a sign-off.
fn is_sign_off(text: &str) -> bool {
    let lines = || text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !wavefront::blank_row(l) && !wavefront::is_comment(l));
    let signs = |l: &str| l.split_once(':').is_some_and(|(role, _)| ["statement", "prepared by", "checked by", "approved by"].iter().any(|r| r.eq_ignore_ascii_case(role.trim())));
    let row = |l: &str| l.split_once([',', ';', '\t']).is_some_and(|(first, _)| !first.contains(':')) && (has_number(l) || has_limit(l));
    let all: Vec<&str> = lines().collect();
    let of_statement = |i: usize| {
        let states = |l: &str| l.split_once(':').is_some_and(|(role, _)| role.trim().eq_ignore_ascii_case("statement"));
        all[..i].iter().rfind(|l| signs(l)).is_some_and(|l| states(l)) && all[i..].iter().any(|l| signs(l))
    };
    all.iter().any(|l| signs(l)) && !all.iter().enumerate().any(|(i, l)| row(l) && !of_statement(i))
}

fn first_line(text: &str) -> &str {
    text.trim_start_matches('\u{feff}').lines().map(str::trim).find(|l| !wavefront::blank_row(l) && !wavefront::is_comment(l)).unwrap_or_default()
}

/// The lines under the first one, without the empty ones and the comments.
fn lines_below(text: &str) -> impl Iterator<Item = &str> {
    text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !wavefront::blank_row(l) && !wavefront::is_comment(l)).skip(1)
}

/// True for a line with a cell that is a plain number, as the rows of a table have.
fn has_number(line: &str) -> bool {
    let number = |c: &str| c.trim().replace(',', ".").parse::<f64>().is_ok_and(f64::is_finite);
    line.split(['\t', ';'].into_iter().find(|s| line.contains(*s)).unwrap_or(',')).any(number)
}

/// A first line with a limit in it is a line of a spec, also when the rest of it is wrong. The headings of a table may have one
/// too, such as "Pass if >= 0.35". Under those are rows, and a row has a cell that is a plain number.
fn limit_first(text: &str) -> bool {
    has_limit(first_line(text)) && !lines_below(text).any(has_number)
}

/// Whether the text is a spec. A spec with a mistake in it may have a plain number too (`focal length, 22` without its unit), and
/// the first heading of a table may be a word of a spec (Distortion). So a text with plain numbers whose first line starts as a
/// spec does is one only when that line can be read whole, has a cell that is a limit (`>= 0.35`, a heading seldom is one), or
/// when a line under it is one of a spec with its limit.
fn is_spec(text: &str) -> bool {
    // A line with semicolons is looked at as if it had commas.
    let commas = |l: &str| if l.contains(';') { l.replace(',', ".").replace(';', ",") } else { l.to_string() };
    let first = commas(first_line(text));
    let of_a_spec = |l: &str| has_limit(l) && wavefront::starts_like_spec(&commas(l));
    let limit_cell = first.split(',').any(|c| c.trim().starts_with(['<', '>', '\u{2264}', '\u{2265}']));
    limit_first(text) || (wavefront::starts_like_spec(&first) && (limit_cell || wavefront::is_requirement(&first) || lines_below(text).any(of_a_spec) || !lines_below(text).any(has_number)))
}

/// True for a line with commas or semicolons and a limit.
fn has_limit(first: &str) -> bool {
    !first.contains('\t') && first.contains([',', ';']) && [">=", "<=", "\u{2265}", "\u{2264}", " .. "].iter().any(|s| first.contains(s))
}

pub fn holds(text: &str) -> Holds {
    if wavefront::is_layout(text) {
        Holds::Layout
    } else if is_sign_off(text) {
        Holds::SignOff
    } else if is_measured(text) {
        Holds::Measured
    } else if first_line(text).is_empty() || is_spec(text) {
        Holds::Spec
    } else {
        Holds::Table
    }
}

/// What the other file buttons say of a sign-off.
const IS_SIGN_OFF: &str = "It is a sign-off: it names who signs. Use Open sign-off… for it.";

/// Reads a layout. Whether it is finished is said by the check.
pub fn read_layout(path: &Path) -> Result<Source, String> {
    let src = read_source(path)?;
    if is_sign_off(&src.text) {
        return Err(IS_SIGN_OFF.into());
    }
    if wavefront::is_layout(&src.text) { Ok(src) } else { Err("It has no lines such as separator = tab and heading starts with = Frequency, so it is not read as a layout. To make one, open the table and press Start a layout….".into()) }
}

/// Said when the files change under a sign-off.
const TAKEN_OFF: &str = "The sign-off was taken off: it was opened for the files before. Open it again if it is for these.";

/// Said when a sign-off is not opened because the result is another one now.
const NOT_SIGNED: &str = "The sign-off was not opened. Look at what the page says now, then open it again.";

/// Said when Check again cannot read a file. It is no news any more once the files are read.
const NOT_AGAIN: &str = "so nothing was checked again";

/// Why there is no answer, when a file behind it cannot be read again.
fn not_read(path: &Path, why: &str) -> String {
    if matches!(path.try_exists(), Ok(false)) { format!("{} is no longer there.", name_of(path)) } else { format!("{} could not be read again. {why}", name_of(path)) }
}

/// Said when files changed on the disk and the answer on the page is of them as they are now.
fn changed_words(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => format!("{one} changed on disk, so it was read again."),
        all => format!("{} changed on disk, so they were read again.", all.join(", ")),
    }
}

/// One look at all the files behind the answer. While one of them may still be written, nothing is read.
fn look_all<'a>(files: impl Iterator<Item = &'a mut Source>, how: fn(&mut Inputs) -> Look) -> Look {
    let (mut all, mut moving, mut settled) = (vec![], false, false);
    for f in files {
        match how(&mut f.seen) {
            Look::Same => {}
            Look::Moving(m) => {
                moving = true;
                all.extend(m);
            }
            Look::Settled(m) => {
                settled = true;
                all.extend(m);
            }
        }
    }
    if moving {
        Look::Moving(all)
    } else if settled {
        Look::Settled(all)
    } else {
        Look::Same
    }
}

/// Why a report is not written: a file that it is made of, with the SHA-256 it had, is another one now. A dialog can stand open for
/// a long time, and the report was made before it. None when all are the same.
fn moved_since(files: &[(PathBuf, String)]) -> Option<String> {
    let same = |(path, sum): &&(PathBuf, String)| quarter_report::read_file(path, quarter_kit::disk::LARGEST_SHEET).is_ok_and(|b| quarter_report::sha256(&b) == *sum);
    let names: Vec<String> = files.iter().filter(|f| !same(f)).map(|f| name_of(&f.0)).collect();
    (!names.is_empty()).then(|| format!("{} changed on disk since this answer", names.join(", ")))
}

/// What the Check page says of a table that has no layout yet.
pub const NEEDS_LAYOUT: &str = "This table needs a layout. Open the layout file, or start one from this table.";

/// Said of a file whose first line names the columns of a measured file, but in quotes, as R writes them.
const IN_QUOTES: &str = "The names in its first line are in quotes, and Wave reads a measured file without quotes. Take the quotes out in a text editor, and open it again.";

/// Why the open file is not read as a measured file. A table with quotes and a layout is still opened.
fn why_no_table(text: &str) -> &'static str {
    if is_measured(&text.replace('"', "")) {
        IN_QUOTES
    } else if is_measured(&text.replace('\t', ",")) {
        wavefront::TABS
    } else {
        NEEDS_LAYOUT
    }
}

/// Follows the reason why a file is no spec, when it looks like a table.
const OPEN_AS_TABLE: &str = " If this file is a table with measured numbers, open it with Open measured file….";

/// Reads a file for the spec or for the measured file. A file that belongs in a different place, or that has semicolons for
/// commas, is refused with what to do about it: the engine would say only that a cell or a column is not there.
pub fn read_as(path: &Path, measured: bool) -> Result<Source, String> {
    let src = read_source(path)?;
    if wavefront::is_layout(&src.text) {
        return Err("It is a layout: it says what the columns of a table are. Use Open layout… for it.".into());
    }
    if is_sign_off(&src.text) {
        return Err(IS_SIGN_OFF.into());
    }
    let first = first_line(&src.text);
    // A table may have semicolons, and its layout says so. A measured file with known names, and a spec, may not.
    let names = |n: &str| first.split(';').any(|c| c.trim().eq_ignore_ascii_case(n));
    // They separate the columns when one stands before the first comma: that comma is then in a number such as 0,7.
    if first.split(',').next().is_some_and(|c| c.contains(';')) && (!measured || is_spec(&src.text) || (names("quantity") && names("value"))) {
        let table = if !measured && holds(&src.text) == Holds::Table { OPEN_AS_TABLE } else { "" };
        return Err(format!("{}{table}", wavefront::SEMICOLONS));
    }
    // A table of a bench has tabs too, and rows of numbers.
    if wavefront::is_spec_with_tabs(&src.text) && !lines_below(&src.text).any(has_number) {
        return Err(wavefront::TABS.into());
    }
    match (measured, is_measured(&src.text)) {
        (false, true) => Err("It is a measured file: its first line names the columns quantity and value. Use Open measured file… for it.".into()),
        (true, false) if first.is_empty() || is_spec(&src.text) => Err("Its first line does not name the columns quantity and value, with commas between and no quotes, so it is not read as a measured file. If it is the spec, use Open spec….".into()),
        _ => Ok(src),
    }
}

/// Why a spec is refused, with the button to use when the file looks like a table that was opened in the wrong place.
fn spec_refusal(why: String, spec: &Source) -> String {
    if why.starts_with(&format!("{}: ", spec.name)) && holds(&spec.text) == Holds::Table { format!("{why}.{OPEN_AS_TABLE}") } else { why }
}

/// What is wrong with a spec that is open alone, so that it is said at once and not after the second file. None when it reads.
fn spec_alone(spec: &Source) -> Option<Checked> {
    let e = wavefront::check(&spec.name, &spec.text, "measured.csv", "quantity,value\n").err()?;
    Some(Checked { shown: Shown::refused(spec_refusal(e, spec)), report: None })
}

/// The same for a table and its layout that are open without a spec: any spec line will do to read them.
fn table_alone(table: &Source, layout: &Source) -> Option<Checked> {
    let e = wavefront::check_with("spec.csv", SPEC_SHAPE, &table.name, &table.text, Some((layout.name.as_str(), layout.text.as_str()))).err()?;
    Some(Checked { shown: Shown::refused(e), report: None })
}

/// A spec against a measured file, or against a table and its layout: the command line's own `check_with` and `text`.
pub struct Checked {
    pub shown: Shown,
    pub report: Option<Report>,
}

pub fn run_check(spec: &Source, meas: &Source, layout: Option<&Source>, sign: Option<&Source>) -> Checked {
    let made = wavefront::check_with(&spec.name, &spec.text, &meas.name, &meas.text, layout.map(|l| (l.name.as_str(), l.text.as_str()))).and_then(|mut r| {
        if let Some(s) = sign {
            wavefront::sign(&mut r, &s.name, &s.text)?;
        }
        let sums: Vec<Option<&str>> = [Some(spec), Some(meas), layout, sign].into_iter().flatten().map(|s| s.sha256.as_deref()).collect();
        wavefront::put_hashes(&mut r, &sums);
        Ok(r)
    });
    match made {
        Ok(mut r) => {
            // A saved report of an example must not pass for one of a real part.
            if spec.path.is_none() && meas.path.is_none() {
                r.summary.push_str(" This is a built-in example of Wave: the numbers are made up.");
            }
            Checked { shown: Shown::of_text(&wavefront::text(&r), r.exit_code() as u8), report: Some(r) }
        }
        Err(e) => Checked { shown: Shown::refused(spec_refusal(e, spec)), report: None },
    }
}

/// What an exit code means, in the words of `wave --help`.
pub fn code_words(shown: &Shown) -> &'static str {
    match shown.code {
        0 if !shown.rows.iter().any(|r| r.word.is_some()) => "no requirement was given, so nothing was judged",
        0 => "every requirement passed",
        2 => "something could not be read",
        3 => "a requirement failed",
        5 => "something was not checked",
        _ => "",
    }
}

pub const SAMPLES: [(&str, &str, &str, &str, &str, &str); 4] = [
    (
        "vr-lens",
        "VR lens: one fails, one not checked",
        "A spec and a measured file for a pancake lens, made up. MTF fails, distortion has no measured point, eye relief passes.",
        "vr-lens-spec.csv",
        include_str!("../../wavefront/example/vr-lens-spec.csv"),
        include_str!("../../wavefront/example/vr-lens-measured.csv"),
    ),
    (
        "ri",
        "Relative illumination",
        "The brightness of the corner against the centre, made up. A range, a point that was not measured, and one that fails.",
        "ri-spec.csv",
        include_str!("../../wavefront/example/ri-spec.csv"),
        include_str!("../../wavefront/example/ri-measured.csv"),
    ),
    (
        "brightness",
        "Brightness and uniformity",
        "A display measured at nine points, made up. One point passes, the worst point fails, the uniformity passes, and one is not checked.",
        "brightness-spec.csv",
        include_str!("../../wavefront/example/brightness-spec.csv"),
        include_str!("../../wavefront/example/brightness-measured.csv"),
    ),
    (
        "headset",
        "Headset: field, colour, wavefront",
        "Field of view, pixels per degree, white point, colour, wavefront error, Strehl ratio, and MTF in cycles per degree. Made up.",
        "headset-spec.csv",
        include_str!("../../wavefront/example/headset-spec.csv"),
        include_str!("../../wavefront/example/headset-measured.csv"),
    ),
];

/// What the two files of a check look like, as the Check page shows them: a few lines that `check` reads as they stand.
pub const SPEC_SHAPE: &str = "\
mtf, 30 lp/mm, field 0.7, >= 0.35
distortion, field 1.0, <= 2 %
eyebox width, >= 10 mm
";
pub const MEASURED_SHAPE: &str = "\
quantity,frequency,field,value,unit
mtf,30 lp/mm,0.7,0.41,
distortion,,1.0,-1.2,%
eyebox width,,,11.5,mm
";
/// A layout for a table with the headings Frequency, T 0.7, S 0.7 and Remark.
pub const LAYOUT_SHAPE: &str = "\
separator = tab
decimal = point
heading starts with = Frequency
frequency column = Frequency, unit lp/mm
column \"T 0.7\" = mtf, field 0.7, tangential
column \"S 0.7\" = mtf, field 0.7, sagittal
not used = Remark
";

/// Writes an example's two files into a folder, so that a person has files to copy and change. A file that is there is
/// never written over: then nothing is written.
pub fn write_example(folder: &Path, files: [(&str, &str); 2]) -> Result<[PathBuf; 2], String> {
    let paths = files.map(|(name, _)| folder.join(name));
    // Both are looked for before either is written, so that nothing is left half done.
    if let Some(p) = paths.iter().find(|p| p.symlink_metadata().is_ok()) {
        return Err(format!("{} is there already, so nothing was written. Pick another folder.", p.display()));
    }
    for (i, (path, (_, text))) in paths.iter().zip(files).enumerate() {
        let made = std::fs::OpenOptions::new().write(true).create_new(true).open(path).and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes()));
        if let Err(e) = made {
            paths[..i].iter().for_each(|p| _ = std::fs::remove_file(p));
            return Err(format!("{} could not be written: {e}", path.display()));
        }
    }
    Ok(paths)
}

/// Calc lines to start from: title, what it shows, the line.
pub const CALC: [(&str, &str, &str); 6] = [
    ("Laser beam", "How far the beam stays narrow, with a limit on it.", "beam, wavelength 1064 nm, waist 0.5 mm, rayleigh range >= 500 mm"),
    ("Beam size at a distance", "The beam diameter 2 m from the waist, against a limit.", "beam, wavelength 1064 nm, waist 0.5 mm, m2 1.3, at 2 m, beam diameter <= 4 mm"),
    ("Magnification", "A lens with the object at twice its focal length: the image is the same size, upside down.", "train, space 200 mm, lens 100 mm, magnification -1.2 .. -0.8"),
    ("Pupils of a lens", "Where the entrance and exit pupil of a stop between two lenses are, and the f number.", "train, lens 50 mm, space 10 mm, stop 10 mm, space 10 mm, lens 50 mm, entrance pupil diameter >= 12 mm"),
    ("Pixels per degree", "A display behind a lens: the average over the field, and the centre.", "display, pixels 2064, field of view 96 deg, pixel 24 um, focal length 22 mm, average pixels per degree >= 20 ppd"),
    ("Fibre", "Is the fibre single mode at this wavelength?", "fibre, core index 1.4682, cladding index 1.4629, core radius 4.1 um, wavelength 1550 nm, v number <= 2.405"),
];

/// Commands, their words and their keys.
pub const COMMANDS: &[(&str, &str, &str)] = &[
    ("lens.new", "New lens", "ctrl-n"),
    ("lens.open", "Open lens file…", "ctrl-l"),
    ("lens.save", "Save lens", "ctrl-s"),
    ("lens.save-as", "Save lens as…", "ctrl-shift-s"),
    ("lens.undo", "Undo in the lens", "ctrl-z"),
    ("lens.redo", "Redo in the lens", "ctrl-y"),
    ("file.spec", "Open spec…", "ctrl-o"),
    ("file.measured", "Open measured file…", "ctrl-shift-o"),
    ("file.layout", "Open layout…", ""),
    ("file.layout-start", "Start a layout from this table…", ""),
    ("file.again", "Check again", "ctrl-r"),
    ("file.sign", "Open sign-off…", ""),
    ("file.report", "Save report…", "ctrl-e"),
    ("file.excel", "Export to Excel…", ""),
    ("file.copy-result", "Copy the result as text", "ctrl-shift-c"),
    ("view.lens", "Lens", "ctrl-d"),
    ("view.check", "Check", "ctrl-1"),
    ("view.calc", "Calc", "ctrl-2"),
    ("view.jobs", "Jobs", "ctrl-j"),
    ("app.settings", "Settings", "ctrl-,"),
    ("help.about", "About Wave", ""),
];

/// Whether a menu has Save report…, Export to Excel… and Open sign-off… here: only with something that a report can be made of.
pub fn report_offered(id: &str, page: Page, has_check: bool, has_line: bool) -> bool {
    match id {
        "lens.save" | "lens.save-as" | "lens.undo" | "lens.redo" => page == Page::Lens,
        "file.again" | "file.layout-start" => page == Page::Check,
        "file.sign" => page == Page::Check && has_check,
        "file.report" | "file.excel" | "file.copy-result" => (page == Page::Check && has_check) || (page == Page::Calc && has_line),
        _ => true,
    }
}

fn recent_file() -> Option<PathBuf> {
    Some(quarter_kit::settings::quarter_dir()?.join("Wavefront").join("recent.json"))
}

pub fn name_of(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

pub struct Wavefront {
    pub focus: FocusHandle,
    pub menu: Entity<quarter_kit::menu::MenuBar>,
    pub theme: Theme,
    pub page: Page,
    /// The lens of the Lens page. None until one is made or opened.
    pub bench: Option<crate::design::Bench>,
    /// How wide the window is.
    pub wide: f32,
    /// The box of the calc line, and what the line says now.
    pub calc: Entity<Input>,
    pub calc_shown: Option<Shown>,
    pub spec: Option<Source>,
    pub meas: Option<Source>,
    /// What the columns of the measured file are, when that is a table without known names.
    pub layout: Option<Source>,
    /// The names, dates and statement that people typed for these two files.
    pub sign: Option<Source>,
    pub checked: Option<Checked>,
    /// The answer was taken away: a file that it rests on is being written, is gone or cannot be read.
    pub away: bool,
    /// The file that could not be opened when they were read again, such as one that another program holds. It is tried again.
    shut: Option<PathBuf>,
    pub recent: Vec<PathBuf>,
    pub notice: Option<(String, bool)>,
    /// The page of the other jobs of the command line.
    pub jobs: Entity<quarter_kit::jobs::Jobs>,
    /// What those jobs opened, to take a result away that is of older files.
    pub behind: crate::behind::Behind,
    /// The typed line, kept beside the settings for the next start.
    pub drafts: quarter_kit::drafts::Keeper,
    _seen: Vec<Subscription>,
}

impl Wavefront {
    /// A window. Two files are the spec and the measured file, as on the command line, and a third is the layout; one is opened by
    /// what is in it.
    pub fn new(files: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let theme = quarter_kit::theme_for(window, cx);
        let menu = cx.new(|_| quarter_kit::menu::MenuBar::new(theme.clone(), vec![]));
        cx.subscribe_in(&menu, window, |s: &mut Self, _, e: &quarter_kit::menu::Pick, w, cx| s.command(&e.0, w, cx)).detach();
        let seen = vec![
            cx.observe_global_in::<quarter_kit::Prefs>(window, |s, w, cx| s.look(w, cx)),
            cx.observe_window_appearance(window, |s, w, cx| s.look(w, cx)),
            cx.observe_window_activation(window, |s: &mut Self, w, cx| {
                if w.is_window_active() {
                    quarter_kit::settings::reload(cx);
                    s.behind.look(&s.jobs, cx);
                    s.look_now(cx);
                }
            }),
        ];
        let t = theme.clone();
        let calc = cx.new(|cx| Input::new("beam, wavelength 1064 nm, waist 0.5 mm, rayleigh range >= 500 mm", t, cx));
        cx.subscribe(&calc, |s, _, e, cx| {
            if matches!(e, InputEvent::Changed) {
                s.calc_changed(cx);
            }
        })
        .detach();
        let recent = recent_file().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str::<Vec<PathBuf>>(&t).ok()).unwrap_or_default().into_iter().filter(|p| p.is_file()).collect();
        let t = theme.clone();
        let behind = crate::behind::Behind::default();
        let jobs = behind.page(crate::behind::own_program(), t, cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        quarter_kit::keep_focus(&focus, window, cx);
        let mut s = Wavefront { focus, menu, theme, page: Page::Home, bench: None, wide: 1200., calc, calc_shown: None, spec: None, meas: None, layout: None, sign: None, checked: None, away: false, shut: None, recent, notice: None, jobs, behind, _seen: seen,
            // A test keeps nothing unless it says where.
            drafts: if cfg!(test) { Default::default() } else { quarter_kit::drafts::Keeper::new("Wavefront") } };
        quarter_kit::drafts::follow(cx, |s| &mut s.drafts, Wavefront::unsaved_work);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(inputs::EVERY).await;
                // Also while another window is in front: an editor beside Wave is the normal case.
                if this.update(cx, |s, cx| s.look_at_files(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        if let Some(r) = quarter_kit::settings::quarter_dir().and_then(|d| quarter_kit::crash::last(&d.join("Wavefront"))) {
            s.notice = Some((format!("Wave closed because of an internal error last time. Details are in {}. Nothing was sent.", r.display()), false));
        }
        if matches!(files.len(), 1..=3) {
            s.bring_back(cx);
        }
        match files.as_slice() {
            [spec, meas] => {
                s.keeping_problem(cx, |s, cx| s.set_spec(spec, cx));
                s.keeping_problem(cx, |s, cx| s.set_measured(meas, cx));
            }
            [spec, meas, layout] => {
                s.keeping_problem(cx, |s, cx| s.set_spec(spec, cx));
                s.keeping_problem(cx, |s, cx| s.set_measured(meas, cx));
                s.keeping_problem(cx, |s, cx| s.set_layout(layout, cx));
            }
            [one] => s.keeping_problem(cx, |s, cx| s.open_any(one, cx)),
            _ => s.restore_left(cx),
        }
        let weak = cx.entity().downgrade();
        let (ask, save, gone) = (weak.clone(), weak.clone(), weak);
        quarter_kit::titlebar::before_close_ask_then(
            window,
            cx,
            move |cx| ask.update(cx, |s, _| s.close_question()).ok().flatten(),
            move |_, cx| save.update(cx, |s, cx| s.save_at_close(cx)).unwrap_or(false),
            // Only the lens was asked about: the calc line comes back at the next start, as it always does.
            move |_, cx| _ = gone.update(cx, |s, _| s.drafts.done(&unfiled("lens"))),
        );
        s
    }

    /// Opens one more file and keeps a problem that was said before it: a file that reads would take the sentence away,
    /// and nobody would know that the other one did not open.
    fn keeping_problem(&mut self, cx: &mut Context<Self>, open: impl FnOnce(&mut Self, &mut Context<Self>)) {
        let before = self.notice.take().filter(|n| !n.1);
        open(self, cx);
        // That a sign-off was taken off does not replace a file that did not open, and is no news when these files have one again.
        if let Some(mut problem) = before.filter(|b| self.notice.as_ref().is_none_or(|n| n.1 || n.0 == TAKEN_OFF) && !(b.0 == TAKEN_OFF && self.sign.is_some())) {
            // Nor does it take away that a lens which is in no file is behind the one that was opened.
            if self.notice.as_ref().is_some_and(|n| n.0.ends_with(LEFT)) {
                problem.0 = format!("{} {LEFT}", problem.0);
            }
            self.notice = Some(problem);
            cx.notify();
        }
    }

    /// What a person typed here and would lose: the calc line, and each lens that is in no file yet, also with a cell that cannot be read.
    pub fn unsaved_work(&self, cx: &gpui::App) -> Vec<Work> {
        let line = self.calc.read(cx).text();
        // An example that was only pressed is not a line of theirs: it is not brought back at the next start.
        let mut all: Vec<Work> = (!line.trim().is_empty() && !CALC.iter().any(|x| x.2 == line.trim())).then(|| Work { file: unfiled("calc"), text: line.to_string(), was: String::new() }).into_iter().collect();
        if let Some(text) = self.bench.as_ref().and_then(|b| b.history.to_draft()) {
            all.push(Work { file: unfiled("lens"), text, was: String::new() });
        }
        all
    }

    /// The calc line of last time.
    pub fn restore_left(&mut self, cx: &mut Context<Self>) {
        if self.bring_back(cx) {
            self.page = Page::Calc;
            // A crash is told at the same start, and the crash matters more.
            if self.notice.is_none() {
                self.say("The calc line you typed last time is back.", true, cx);
            }
        }
        if self.bench.is_some() {
            self.page = Page::Lens;
            if self.notice.is_none() {
                let more = self.bench.as_ref().is_some_and(|b| !b.history.left().is_empty());
                self.say(if more { "The lenses you had not saved are back. Press Undo to get the one before." } else { "The lens you had not saved is back." }, true, cx);
            }
        }
    }

    /// Puts the calc line of last time back in its box without leaving the page: a window that was asked to open files
    /// keeps it too, or the next line typed there would take its place. Whether there was one.
    pub fn bring_back(&mut self, cx: &mut Context<Self>) -> bool {
        let page = self.page;
        // The lens that was not saved comes back too, without a change of page.
        if let Some(d) = self.drafts.find(&unfiled("lens"), "") {
            match wavefront::editor::History::from_draft(&d.text) {
                Ok(all) => all.into_iter().for_each(|lens| self.bring_back_lens(lens, cx)),
                Err(_) => {
                    let place = self.drafts.unread(&unfiled("lens")).map_or("It is still kept.".to_string(), |to| format!("Its text is in {}.", to.display()));
                    self.say(format!("The lens you had not saved cannot be read any more. {place}"), false, cx);
                }
            }
            self.page = page;
        }
        let Some(found) = self.drafts.find(&unfiled("calc"), "") else { return false };
        self.calc_set(&found.text, cx);
        self.page = page;
        true
    }

    fn look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let t = quarter_kit::theme_for(window, cx);
        if t != self.theme {
            self.theme = t.clone();
            self.jobs.update(cx, |j, cx| j.look(t.clone(), cx));
            self.calc.update(cx, |i, _| i.theme = t);
            self.theme_boxes(cx);
            cx.notify();
        }
    }

    pub fn say(&mut self, text: impl Into<String>, good: bool, cx: &mut Context<Self>) {
        self.notice = Some((text.into(), good));
        // A good word goes by itself after a while; one about a problem stays until it is closed.
        if good {
            let said = self.notice.clone();
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(std::time::Duration::from_secs(12)).await;
                this.update(cx, |s, cx| {
                    if s.notice == said {
                        s.notice = None;
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
        cx.notify();
    }

    // ---------- calc

    /// The line changed: work it out again, at every key.
    pub fn calc_changed(&mut self, cx: &mut Context<Self>) {
        self.calc_shown = calc_line(self.calc.read(cx).text());
        cx.notify();
    }

    /// Puts a line in the box and works it out.
    pub fn calc_set(&mut self, line: &str, cx: &mut Context<Self>) {
        // The cursor goes to the end: with the whole line selected, the first key would wipe it.
        self.calc.update(cx, |i, cx| {
            i.set(line, cx);
            i.to_end(cx);
        });
        self.page = Page::Calc;
        self.calc_changed(cx);
    }

    /// An example that was pressed: its line is in the box, and the box has the keys.
    pub fn calc_try(&mut self, line: &str, window: &mut Window, cx: &mut Context<Self>) {
        let over = !self.unsaved_work(cx).is_empty() && self.calc.read(cx).text().trim() != line;
        // Typed over what is there, and not set: undo in the box brings the line of before back.
        self.calc.update(cx, |i, cx| {
            let all = 0..i.text().encode_utf16().count();
            i.replace_text_in_range(Some(all), line, window, cx);
        });
        self.calc_changed(cx);
        self.go_to(Page::Calc, window, cx);
        if over {
            self.say(format!("Your line was replaced by the example. Press {} in the box to get it back.", quarter_kit::key_text("ctrl-z")), true, cx);
        }
    }

    // ---------- check

    pub fn ask(&mut self, cx: &mut Context<Self>, done: impl FnOnce(&mut Self, PathBuf, &mut Context<Self>) + 'static) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some("Open".into()) });
        cx.spawn(async move |this, cx| match rx.await {
            Ok(Ok(Some(p))) => {
                if let Some(f) = p.into_iter().next() {
                    this.update(cx, |s, cx| done(s, f, cx)).ok();
                }
            }
            // Some Linux systems have no file dialog to offer. A button that does nothing would not say so.
            Ok(Err(e)) => {
                this.update(cx, |s, cx| s.say(format!("The file dialog did not open: {e}. Drop the file on the window instead."), false, cx)).ok();
            }
            _ => {}
        })
        .detach();
    }

    pub fn ask_spec(&mut self, cx: &mut Context<Self>) {
        self.ask(cx, |s, f, cx| s.set_spec(&f, cx));
    }

    pub fn ask_measured(&mut self, cx: &mut Context<Self>) {
        self.ask(cx, |s, f, cx| s.set_measured(&f, cx));
    }

    pub fn set_spec(&mut self, path: &Path, cx: &mut Context<Self>) {
        match read_as(path, false) {
            Ok(src) => {
                self.remember(path);
                self.spec = Some(src);
                // The made-up numbers of an example are never held against a person's own spec.
                self.meas.take_if(|m| m.path.is_none());
                self.opened(cx);
            }
            Err(e) => self.say(format!("{} could not be opened. {e}", name_of(path)), false, cx),
        }
    }

    pub fn set_measured(&mut self, path: &Path, cx: &mut Context<Self>) {
        match read_as(path, true) {
            Ok(src) => {
                self.remember(path);
                self.meas = Some(src);
                self.spec.take_if(|s| s.path.is_none());
                self.opened(cx);
            }
            Err(e) => self.say(format!("{} could not be opened. {e}", name_of(path)), false, cx),
        }
    }

    pub fn ask_layout(&mut self, cx: &mut Context<Self>) {
        self.ask(cx, |s, f, cx| s.set_layout(&f, cx));
    }

    pub fn set_layout(&mut self, path: &Path, cx: &mut Context<Self>) {
        match read_layout(path) {
            // The layout would not be used, and the page would show its name beside a result that has nothing to do with it.
            Ok(_) if self.meas.as_ref().is_some_and(|m| m.path.is_some() && is_measured(&m.text)) => self.say(format!("{} was not opened: the measured file names its own columns, so it needs no layout. Open the table first.", name_of(path)), false, cx),
            Ok(src) => {
                self.remember(path);
                self.layout = Some(src);
                self.spec.take_if(|s| s.path.is_none());
                self.meas.take_if(|m| m.path.is_none());
                self.opened(cx);
            }
            Err(e) => self.say(format!("{} could not be opened. {e}", name_of(path)), false, cx),
        }
    }

    /// Whether the open measured file is a table that has no layout yet.
    pub fn needs_layout(&self) -> bool {
        self.layout.is_none() && self.meas.as_ref().is_some_and(|m| !is_measured(&m.text))
    }

    /// Asks where the new layout goes: beside the table, with a name of its own.
    pub fn ask_start_layout(&mut self, cx: &mut Context<Self>) {
        let Some(table) = self.meas.as_ref().filter(|m| !is_measured(&m.text)).and_then(|m| m.path.clone()) else {
            return self.say("Open a table with Open measured file… first. A layout is started from its headings.", false, cx);
        };
        let name = format!("{}-layout.txt", table.file_stem().unwrap_or_default().to_string_lossy());
        let rx = cx.prompt_for_new_path(&quarter_kit::save::dir(table.parent()), Some(&name));
        cx.spawn(async move |this, cx| match rx.await {
            Ok(Ok(Some(to))) => {
                this.update(cx, |s, cx| s.start_layout(to, cx)).ok();
            }
            Ok(Err(e)) => {
                this.update(cx, |s, cx| s.say(format!("The save dialog did not open, so nothing was saved: {e}."), false, cx)).ok();
            }
            _ => {}
        })
        .detach();
    }

    /// Writes a layout with every heading of the open table and no meaning, and opens it. A file that is there is never written
    /// over: it may be a layout that somebody filled in.
    fn start_layout(&mut self, to: PathBuf, cx: &mut Context<Self>) {
        // The table may have changed while the dialog stood open.
        self.look_now(cx);
        let Some(table) = self.meas.clone() else { return };
        let to = quarter_kit::save::with_extension(to, "txt");
        let text = match wavefront::start_layout(&name_of(Path::new(&table.name)), &table.text) {
            Ok(t) => t,
            Err(e) => return self.say(format!("No layout was written: {e}."), false, cx),
        };
        if let Err(e) = std::fs::OpenOptions::new().write(true).create_new(true).open(&to).and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes())) {
            let why = if e.kind() == std::io::ErrorKind::AlreadyExists { "it is there already, and a file is never written over. Pick a different name".to_string() } else { e.to_string() };
            return self.say(format!("{} was not written: {why}.", to.display()), false, cx);
        }
        quarter_kit::save::used(&to);
        self.set_layout(&to, cx);
        self.say(format!("Saved {}. Fill in what is blank in a text editor and save it there: Wave then checks it again.", to.display()), true, cx);
    }

    /// A file that was dropped or picked from the recent ones: what is in it says which one it is. Said, so that a wrong
    /// guess is seen, and with the file that it took the place of.
    pub fn open_any(&mut self, path: &Path, cx: &mut Context<Self>) {
        // A lens goes to the Lens page. A .zmx file is one by its name; a table by its heading.
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zmx")) || read_source(path).is_ok_and(|s| wavefront::editor::is_lens(path, &s.text)) {
            return self.open_lens(path, cx);
        }
        let kind = match read_source(path) {
            Ok(src) => holds(&src.text),
            Err(e) => return self.say(format!("{} could not be opened. {e}", name_of(path)), false, cx),
        };
        let slot = match kind {
            Holds::Spec => &self.spec,
            Holds::Measured | Holds::Table => &self.meas,
            Holds::Layout => &self.layout,
            Holds::SignOff => &self.sign,
        };
        let before = slot.as_ref().map(|s| name_of(Path::new(&s.name))).filter(|n| *n != name_of(path));
        match kind {
            Holds::Spec => self.set_spec(path, cx),
            Holds::Measured | Holds::Table => self.set_measured(path, cx),
            Holds::Layout => self.set_layout(path, cx),
            Holds::SignOff if self.checked.as_ref().is_some_and(|k| k.report.is_some()) => self.set_sign(path, cx),
            Holds::SignOff => return self.say(format!("{} is a sign-off, and it goes on the report of a check. Open a spec and a measured file that can be read first, then drop it again.", name_of(path)), false, cx),
        }
        if self.notice.is_none() {
            let what = match kind {
                Holds::Spec => "the spec",
                Holds::Measured => "the measured file",
                Holds::Table => "the table with the measured numbers",
                Holds::Layout => "the layout",
                Holds::SignOff => "the sign-off",
            };
            let place = before.map_or(String::new(), |n| format!(", in place of {n}"));
            self.say(format!("{} was opened as {what}{place}.", name_of(path)), true, cx);
        }
    }

    /// Files dropped on the window: one spec and one measured file, and the layout when there is one. The Jobs page has boxes of its own and is not left.
    pub fn dropped(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        if self.page == Page::Jobs {
            return self.say("A file dropped on this page is not taken. Pick it with a box of the job.", false, cx);
        }
        self.notice = None;
        let is_layout = |f: &PathBuf| read_source(f).is_ok_and(|s| wavefront::is_layout(&s.text));
        // A sign-off is not one of the files of the check: it goes on their report, so it comes after them.
        let (signs, files): (Vec<&PathBuf>, Vec<&PathBuf>) = paths.iter().partition(|f| read_source(f).is_ok_and(|s| is_sign_off(&s.text)));
        let (most, what) = if files.iter().take(3).any(|f| is_layout(f)) { (3, "three") } else { (2, "two") };
        // The layout goes after the table: whether it is needed depends on it.
        let (last, first): (Vec<&PathBuf>, Vec<&PathBuf>) = files.iter().copied().take(most).partition(|f| is_layout(f));
        first.into_iter().chain(last).chain(signs).for_each(|f| self.keeping_problem(cx, |s, cx| s.open_any(f, cx)));
        if files.len() > most && self.notice.as_ref().is_none_or(|n| n.1) {
            self.say(format!("Only the first {what} of the {} files were looked at: one spec, one measured file and a layout if there is one.", files.len()), false, cx);
        }
    }

    pub fn sample(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some((_, _, _, name, spec, meas)) = SAMPLES.iter().find(|s| s.0 == id) else { return };
        let measured = name.replace("spec", "measured");
        self.spec = Some(Source { name: name.to_string(), text: spec.to_string(), path: None, sha256: None, seen: Inputs::default() });
        self.meas = Some(Source { name: measured, text: meas.to_string(), path: None, sha256: None, seen: Inputs::default() });
        self.layout = None;
        self.new_files(cx);
    }

    /// Asks for a folder, and saves there the two files of the example that is open, else of the first example.
    pub fn ask_example(&mut self, cx: &mut Context<Self>) {
        let which = self.spec.as_ref().filter(|s| s.path.is_none()).and_then(|s| SAMPLES.iter().position(|x| x.3 == s.name)).unwrap_or(0);
        let rx = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Save here".into()) });
        cx.spawn(async move |this, cx| match rx.await {
            Ok(Ok(Some(p))) => {
                if let Some(folder) = p.into_iter().next() {
                    this.update(cx, |s, cx| s.save_example(which, &folder, cx)).ok();
                }
            }
            Ok(Err(e)) => {
                this.update(cx, |s, cx| s.say(format!("The folder dialog did not open, so nothing was saved: {e}."), false, cx)).ok();
            }
            _ => {}
        })
        .detach();
    }

    /// The job that traces and draws a lens, run with its made-up lens.
    pub fn trace_example(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to(Page::Jobs, window, cx);
        self.jobs.update(cx, |j, cx| {
            j.open("rays", cx);
            j.try_example(cx);
        });
    }

    /// The job that opens a Zemax lens file, run with its made-up lens.
    pub fn zmx_example(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to(Page::Jobs, window, cx);
        self.jobs.update(cx, |j, cx| {
            j.open("zmx", cx);
            j.try_example(cx);
        });
    }

    /// Asks for a folder for the two tables of the example lens, so that a person has files of their own to change.
    pub fn ask_lens(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Save here".into()) });
        cx.spawn(async move |this, cx| match rx.await {
            Ok(Ok(Some(p))) => {
                if let Some(folder) = p.into_iter().next() {
                    this.update(cx, |s, cx| s.save_lens(&folder, cx)).ok();
                }
            }
            Ok(Err(e)) => {
                this.update(cx, |s, cx| s.say(format!("The folder dialog did not open, so nothing was saved: {e}."), false, cx)).ok();
            }
            _ => {}
        })
        .detach();
    }

    fn save_lens(&mut self, folder: &Path, cx: &mut Context<Self>) {
        let Some(job) = crate::jobs::JOBS.iter().find(|j| j.id == "rays") else { return };
        let [(_, lens), (_, index)] = job.example.files else { return };
        match write_example(folder, [("example-lens.csv", *lens), ("example-index.csv", *index)]) {
            Ok([a, b]) => {
                self.page = Page::Jobs;
                self.jobs.update(cx, |j, cx| {
                    j.open("rays", cx);
                    j.set(0, &a.display().to_string(), cx);
                    j.set(1, &b.display().to_string(), cx);
                    j.set(2, job.example.values[2], cx);
                    j.start(cx);
                });
                self.say(format!("Saved example-lens.csv and example-index.csv, a made-up lens, in {}. Change the table in a spreadsheet or text editor, save it, and press Run.", folder.display()), true, cx);
            }
            Err(e) => self.say(e, false, cx),
        }
    }

    /// The saved files are opened, so that the names on the page are the files to change.
    fn save_example(&mut self, which: usize, folder: &Path, cx: &mut Context<Self>) {
        let (_, _, _, name, spec, meas) = SAMPLES[which];
        let measured = name.replace("spec", "measured");
        match write_example(folder, [(name, spec), (measured.as_str(), meas)]) {
            Ok([a, b]) => {
                self.set_spec(&a, cx);
                self.set_measured(&b, cx);
                self.say(format!("Saved {name} and {measured} in {}. Change a number in a text editor and save it there: Wave then checks it again.", folder.display()), true, cx);
            }
            Err(e) => self.say(e, false, cx),
        }
    }

    /// Reads the open files from the disk again, when a person asks for it, and checks them.
    pub fn check_again(&mut self, cx: &mut Context<Self>) {
        if [&self.spec, &self.meas, &self.layout].into_iter().flatten().all(|s| s.path.is_none()) {
            let why = if self.spec.is_some() { "This example is part of Wave and has no files to read again. Press Save these as files… first." } else { "No file is open yet. Open a spec and a measured file first." };
            return self.say(why, false, cx);
        }
        match self.read_again(cx) {
            Ok(changed) if self.notice.is_none() => self.say(if changed.is_empty() { "The files were read again. Nothing in them has changed." } else { "The changed file was read again." }, true, cx),
            Ok(_) => {}
            Err(e) => self.say(e, false, cx),
        }
    }

    /// Reads the open files again and checks them: the names of those with another text. When one cannot be read, none is taken, the
    /// answer goes, and the reason comes back.
    fn read_again(&mut self, cx: &mut Context<Self>) -> Result<Vec<String>, String> {
        let on_disk = |s: &Option<Source>| s.as_ref().and_then(|s| s.path.clone());
        let (spec, meas, layout) = (on_disk(&self.spec), on_disk(&self.meas), on_disk(&self.layout));
        // All are read before any is taken: a new spec under the result of the old one would show a PASS of nothing.
        let mut read = vec![];
        for (path, kind) in [(spec, Holds::Spec), (meas, Holds::Measured), (layout, Holds::Layout)] {
            let Some(path) = path else { continue };
            match if kind == Holds::Layout { read_layout(&path) } else { read_as(&path, kind == Holds::Measured) } {
                Ok(src) => read.push((src, kind)),
                // The result on the page is of the files as they were, so it does not go on standing.
                Err(e) => {
                    self.take_away(not_read(&path, &e), 2, cx);
                    self.shut = std::fs::File::open(&path).is_err().then(|| path.clone());
                    return Err(format!("{} could not be read again, {NOT_AGAIN}. {e}", name_of(&path)));
                }
            }
        }
        let mut changed = vec![];
        for (src, kind) in read {
            let slot = match kind {
                Holds::Spec => &mut self.spec,
                Holds::Layout => &mut self.layout,
                _ => &mut self.meas,
            };
            if slot.as_ref().is_none_or(|old| old.text != src.text) {
                changed.push(name_of(Path::new(&src.name)));
            }
            *slot = Some(src);
        }
        if !changed.is_empty() {
            self.new_files(cx);
            return Ok(changed);
        }
        self.checked_again(cx);
        // The sign-off is a file too: its names and dates may be the thing that was corrected.
        let signed = self.checked.as_ref().is_some_and(|k| k.report.is_some());
        if let Some(path) = self.sign.as_ref().and_then(|s| s.path.clone()).filter(|_| signed) {
            let before = self.sign.as_ref().map(|s| s.text.clone());
            match self.take_sign(&path, cx) {
                Ok(()) if self.sign.as_ref().map(|s| &s.text) != before.as_ref() => changed.push(name_of(&path)),
                Ok(()) => {}
                // The names of a file that is gone do not stay under the result. The result is of the other files, and stands.
                Err(e) => {
                    self.sign = None;
                    self.checked_again(cx);
                    self.say(format!("The sign-off was taken off. {}", not_read(&path, &e)), false, cx);
                }
            }
        }
        Ok(changed)
    }

    // ---------- the files behind the answer

    fn open_files(&mut self) -> impl Iterator<Item = &mut Source> {
        [&mut self.spec, &mut self.meas, &mut self.layout, &mut self.sign].into_iter().flatten()
    }

    /// The look of the clock.
    pub fn look_at_files(&mut self, cx: &mut Context<Self>) {
        self.behind.look(&self.jobs, cx);
        let look = look_all(self.open_files(), Inputs::look);
        self.looked(look, cx);
    }

    /// The look when the window comes to the front, or right before the answer is put to use. True when the page says something else
    /// now than before.
    pub fn look_now(&mut self, cx: &mut Context<Self>) -> bool {
        let look = look_all(self.open_files(), Inputs::look_now);
        self.looked(look, cx)
    }

    fn looked(&mut self, look: Look, cx: &mut Context<Self>) -> bool {
        match look {
            // A file that another program held is as it was, and may be open to us now.
            Look::Same => self.shut.as_ref().is_some_and(|p| std::fs::File::open(p).is_ok()) && self.read_moved(cx),
            Look::Moving(moved) => {
                let why = inputs::say(&moved);
                // With one file open there is no answer to take away. No words: the file is as it was at first, and is read at the next look.
                if self.checked.is_some() && !why.is_empty() {
                    self.take_away(why, 5, cx);
                }
                true
            }
            Look::Settled(_) => self.read_moved(cx),
        }
    }

    /// Reads the files again because one of them moved. The person may be on another page, and stays there. True when the page says
    /// something else now.
    fn read_moved(&mut self, cx: &mut Context<Self>) -> bool {
        let (page, before) = (self.page, self.notice.take().filter(|n| !n.0.contains(NOT_AGAIN)));
        let read = self.read_again(cx);
        self.page = page;
        let news = self.notice.take();
        cx.notify();
        match (read, news) {
            // The page has the reason.
            (Err(_), _) => {
                self.notice = before;
                true
            }
            (Ok(names), None) if names.is_empty() => {
                self.notice = before;
                false
            }
            (Ok(names), news) => {
                let good = news.as_ref().is_none_or(|n| n.1);
                let words = [changed_words(&names), news.map(|n| n.0).unwrap_or_default()];
                self.say(words.into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "), good, cx);
                true
            }
        }
    }

    /// The answer goes, and the reason stands in its place.
    fn take_away(&mut self, why: String, code: u8, cx: &mut Context<Self>) {
        if self.away && self.checked.as_ref().is_some_and(|k| k.shown.error.as_ref() == Some(&why)) {
            return;
        }
        self.away = true;
        self.checked = Some(Checked { shown: Shown { rows: vec![], code, error: Some(why) }, report: None });
        cx.notify();
    }

    /// Right before the answer is put to use, such as in a report. When it is another one now, `stop` is said and true comes back: the
    /// person has not seen the new one yet.
    fn moved_on(&mut self, stop: &str, cx: &mut Context<Self>) -> bool {
        let before = self.notice.take();
        if !self.look_now(cx) {
            self.notice = before;
            return false;
        }
        let news = self.notice.take().map_or(String::new(), |n| n.0 + " ");
        self.say(format!("{news}{stop}"), false, cx);
        true
    }

    /// A file was opened. The others may have changed since they were read, or may be gone, and then they are read again too.
    fn opened(&mut self, cx: &mut Context<Self>) {
        let away = self.away;
        self.new_files(cx);
        if away {
            self.read_moved(cx);
        } else {
            self.look_now(cx);
        }
    }

    /// Names that were typed for the files before are not carried over to these.
    fn new_files(&mut self, cx: &mut Context<Self>) {
        let had = self.sign.take().is_some();
        // A layout is for a table. A file that names its own columns is read by those names.
        let unused = self.meas.as_ref().filter(|m| is_measured(&m.text)).and_then(|_| self.layout.take());
        self.checked_again(cx);
        if let Some(l) = unused {
            self.say(format!("{} was closed: this measured file names its own columns, so it needs no layout.", name_of(Path::new(&l.name))), true, cx);
        }
        if had {
            self.say(TAKEN_OFF, false, cx);
        }
    }

    pub fn ask_sign(&mut self, cx: &mut Context<Self>) {
        if self.checked.as_ref().is_none_or(|k| k.report.is_none()) {
            return self.say("Open a spec and a measured file that can be read first. A sign-off goes on their report.", false, cx);
        }
        let shown = self.made_of();
        self.ask(cx, move |s, f, cx| {
            // The clock goes on while the dialog stands open. Nobody signs for a result that came up behind it.
            if s.made_of() != shown {
                // Which file it was, when the clock has just said it.
                let news = s.notice.take().filter(|n| n.0.contains("changed on disk")).map_or(String::new(), |n| n.0 + " ");
                return s.say(format!("{news}{NOT_SIGNED}"), false, cx);
            }
            s.set_sign(&f, cx);
        });
    }

    /// What the result on the page is made of: the SHA-256 of each file behind it.
    fn made_of(&self) -> [Option<String>; 3] {
        [&self.spec, &self.meas, &self.layout].map(|s| s.as_ref().and_then(|s| s.sha256.clone()))
    }

    /// A sign-off that cannot be read is refused with its reason, and the result stays as it was. Nobody signs for files that
    /// changed since the result.
    pub fn set_sign(&mut self, path: &Path, cx: &mut Context<Self>) {
        if self.moved_on(NOT_SIGNED, cx) {
            return;
        }
        if let Err(e) = self.take_sign(path, cx) {
            self.say(format!("{} could not be opened. {e}", name_of(path)), false, cx);
        }
    }

    /// Reads a sign-off and puts it on the result. When that cannot be done, nothing is changed.
    fn take_sign(&mut self, path: &Path, cx: &mut Context<Self>) -> Result<(), String> {
        let src = read_source(path)?;
        let mut r = self.checked.as_ref().and_then(|k| k.report.clone()).ok_or("there is no check to sign yet")?;
        r.sign = None;
        wavefront::sign(&mut r, &src.name, &src.text)?;
        self.sign = Some(src);
        self.checked_again(cx);
        Ok(())
    }

    /// The files are there: the command line's check of them, shown on the Check page. One is missing: the page asks for it.
    fn checked_again(&mut self, cx: &mut Context<Self>) {
        self.page = Page::Check;
        self.notice = None;
        (self.away, self.shut) = (false, None);
        self.checked = match (&self.spec, &self.meas, &self.layout) {
            (_, Some(b), _) if self.needs_layout() => Some(Checked { shown: Shown::refused(why_no_table(&b.text)), report: None }),
            (Some(a), Some(b), with) => Some(run_check(a, b, with.as_ref(), self.sign.as_ref())),
            (Some(a), None, _) => spec_alone(a),
            (None, Some(b), Some(with)) => table_alone(b, with),
            _ => None,
        };
        cx.notify();
    }

    pub fn remember(&mut self, path: &Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(24);
        if let Some(file) = recent_file() {
            let _ = file.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(file, serde_json::json!(self.recent).to_string());
        }
    }

    // ---------- the report

    /// Saves the page that is in front as a page or a workbook, through the kit's save dialog. A calc line is made into a
    /// report by the same function as a design file.
    pub fn save_report(&mut self, how: As, cx: &mut Context<Self>) {
        // A calc line rests on no file.
        let on_files = self.page == Page::Check;
        if on_files && self.moved_on("No report was made. Look at what the page says now, then make it again.", cx) {
            return;
        }
        let (report, name, folder) = match self.page {
            Page::Check => match self.checked.as_ref().and_then(|k| k.report.clone()) {
                Some(r) => {
                    let stem = self.meas.as_ref().map(|m| Path::new(&m.name).file_stem().unwrap_or_default().to_string_lossy().into_owned()).unwrap_or_default();
                    let folder = self.meas.as_ref().and_then(|m| m.path.as_deref()).and_then(Path::parent).map(Path::to_path_buf).unwrap_or_default();
                    (r, format!("optics-check-{stem}"), folder)
                }
                None => return self.say("Open a spec and a measured file that can be read first. A report is saved from what the check says.", false, cx),
            },
            Page::Calc => {
                // As `wave calc` reads it: a comma at the end of the line ends nothing.
                let line = self.calc.read(cx).text().trim().trim_end_matches(',').to_string();
                if self.calc_shown.as_ref().is_none_or(|s| s.error.is_some()) {
                    return self.say("Type a line that can be read first. A report is saved from what the line says.", false, cx);
                }
                // The engine would write such a line as failed, and the window says that it was not judged.
                if has_no_number(&wavefront::run(&["calc".to_string(), line.clone()]).stdout) {
                    return self.say("Not saved: the numbers in this line are too large or too small to work out.", false, cx);
                }
                match wavefront::optics::design("calc line", &line) {
                    Ok((r, _)) => (r, "optics-calc".to_string(), PathBuf::new()),
                    Err(e) => return self.say(format!("Not saved: {e}."), false, cx),
                }
            }
            Page::Jobs => return self.say("Use Save result… beside the answer of the job.", false, cx),
            Page::Lens => return self.say("Save lens writes the lens as a .zmx file.", false, cx),
            Page::Home => return self.say("Open a check or type a calc line first. A report is saved from those pages.", false, cx),
        };
        let made_of: Vec<(PathBuf, String)> = if on_files { self.open_files().filter_map(|s| Some((s.path.clone()?, s.sha256.clone()?))).collect() } else { vec![] };
        quarter_kit::report::keep_at(&report, how, &folder, &name, true, move |_: &mut Self, _: &Path| moved_since(&made_of), cx, |s, text, good, cx| {
            // Not saved because a file changed meanwhile: the page has the new answer then.
            if good || !s.moved_on(&text, cx) {
                s.say(text, good, cx);
            }
        });
    }

    // ---------- commands

    pub fn go_to(&mut self, to: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.page = to;
        if to == Page::Calc {
            let f = self.calc.read(cx).focus.clone();
            window.focus(&f, cx);
        }
        cx.notify();
    }

    pub fn key_of(&self, id: &str, cx: &gpui::App) -> String {
        let own = quarter_kit::prefs(cx).own_keys().into_iter().find(|k| k.0 == id).map(|k| k.1);
        own.unwrap_or_else(|| COMMANDS.iter().find(|c| c.0 == id).map(|c| c.2.to_string()).unwrap_or_default())
    }

    pub fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if quarter_kit::tab_moves(e, window, cx) {
            return;
        }
        let k = &e.keystroke;
        let (typing, held) = (!self.focus.is_focused(window), k.modifiers.control || k.modifiers.platform);
        if k.key == "escape" {
            window.focus(&self.focus, cx);
            self.notice = None;
            return cx.notify();
        }
        if typing && !held {
            return;
        }
        let mut name = String::new();
        for (on, n) in [(held, "ctrl-"), (k.modifiers.alt, "alt-"), (k.modifiers.shift, "shift-")] {
            if on {
                name += n;
            }
        }
        name += &k.key;
        if let Some(id) = COMMANDS.iter().map(|c| c.0).find(|id| self.key_of(id, cx) == name) {
            self.command(id, window, cx);
            cx.stop_propagation();
        }
    }

    pub fn command(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match id {
            "file.spec" => self.ask_spec(cx),
            "file.measured" => self.ask_measured(cx),
            "file.layout" => self.ask_layout(cx),
            "file.layout-start" => self.ask_start_layout(cx),
            "file.again" => self.check_again(cx),
            "file.sign" => self.ask_sign(cx),
            "file.copy-result" => self.save_report(As::Text, cx),
            "file.report" | "file.excel" => self.save_report(if id == "file.report" { As::Page } else { As::Excel }, cx),
            "lens.new" => self.new_lens(cx),
            "lens.open" => self.ask_lens_file(cx),
            "lens.save" if self.page == Page::Lens => self.save_design(false, cx),
            "lens.save-as" if self.page == Page::Lens => self.save_design(true, cx),
            "lens.undo" if self.page == Page::Lens => self.undo_lens(false, cx),
            "lens.redo" if self.page == Page::Lens => self.undo_lens(true, cx),
            "view.lens" => self.go_to(Page::Lens, window, cx),
            "view.check" => self.go_to(Page::Check, window, cx),
            "view.calc" => self.go_to(Page::Calc, window, cx),
            "view.jobs" => self.go_to(Page::Jobs, window, cx),
            "app.settings" => self.settings("look", cx),
            "help.about" => self.settings("about", cx),
            _ => {}
        }
        cx.notify();
    }

    pub fn settings(&mut self, page: &str, cx: &mut Context<Self>) {
        use quarter_kit::settings::{About, Command, Extra};
        let me = cx.entity();
        let about = About {
            name: "Wave",
            app_id: "quarter.wavefront",
            extras: vec![Extra {
                page: "about",
                title: "Wave",
                about: "version about licence",
                draw: Rc::new(|t, _, _| {
                    let pair = |a: &str, b: String| gpui::div().flex().gap_4().px_4().py_2().child(gpui::div().w(gpui::px(150.)).text_color(c(t.ink_2)).child(a.to_string())).child(b);
                    gpui::div()
                        .child(pair("Made by", "Quarter".into()))
                        .children(quarter_kit::settings::company(t))
                        .child(pair("Version", env!("CARGO_PKG_VERSION").to_string()))
                        .child(pair("Files", "A lens as .zmx or a LENS.csv table. A spec and a measured file as CSV, or a table as text with its layout. Excel files are not read".into()))
                        .child(pair("Judged by", "The same program as the command line: wave check, wave calc and the jobs beside them".into()))
                        .child(pair("Drawn with", quarter_kit::settings::drawn_with()))
                        .into_any_element()
                }),
            }],
            commands: Rc::new(move |cx| COMMANDS.iter().map(|(id, title, _)| Command { id, title, keys: me.read(cx).key_of(id, cx) }).collect()),
            act: Rc::new(|_, _, _| {}),
        };
        let page = page.to_string();
        cx.defer(move |cx| quarter_kit::settings::open(about, &page, cx));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_a_measured_one_by_its_header_and_not_by_its_name() {
        assert!(is_measured("# bench 3\nquantity,frequency,field,value,unit\nmtf,30 lp/mm,0.7,0.41,\n"));
        assert!(is_measured("\u{feff}Quantity, Value, Unit\n"));
        assert!(!is_measured("mtf, 30 lp/mm, field 0.7, >= 0.35\n"));
        assert!(!is_measured(""));
    }

    /// R writes the names of the columns in quotes. That is no table that needs a layout.
    #[test]
    fn a_measured_file_in_quotes_is_told_about_its_quotes() {
        assert_eq!(why_no_table("\"quantity\",\"frequency\",\"field\",\"value\",\"unit\"\n\"mtf\",\"30 lp/mm\",0.7,0.41,\"\"\n"), IN_QUOTES);
        assert_eq!(why_no_table("Frequency\tT 0.7\n30\t0.41\n"), NEEDS_LAYOUT);
        assert_eq!(why_no_table("\"Frequency\",\"T 0.7\"\n30,0.41\n"), NEEDS_LAYOUT);
        assert_eq!(why_no_table("quantity\tfrequency\tfield\tvalue\tunit\nmtf\t30 lp/mm\t0.7\t0.41\t\n"), wavefront::TABS);
    }

    /// A file in the wrong place, with semicolons, from Excel or in another encoding is refused, and each reason says what to do.
    #[test]
    fn a_file_that_cannot_be_used_says_what_to_do_next() {
        let dir = std::env::temp_dir().join(format!("wavefront-ui-read-as-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let why = |name: &str, bytes: &[u8], measured: bool| {
            let p = dir.join(name);
            std::fs::write(&p, bytes).unwrap();
            read_as(&p, measured).err().unwrap_or_default()
        };
        assert!(why("m.csv", MEASURED_SHAPE.as_bytes(), false).contains("Use Open measured file"));
        assert!(why("s.csv", SPEC_SHAPE.as_bytes(), true).contains("use Open spec"));
        assert!(why("semi.csv", b"quantity;value;unit\neye relief;13,5;mm\n", true).contains("each semicolon to a comma"));
        // The decimal commas of the same sheet. A semicolon behind the first comma separates no columns.
        assert!(why("de.csv", b"mtf;30 lp/mm;field 0,7;>= 0,35\n", false).contains("each semicolon to a comma"));
        assert!(why("de.csv", b"mtf;30 lp/mm;field 0,7;>= 0,35\n", true).contains("each semicolon to a comma"));
        assert_eq!(why("late.csv", b"mtf, 30 lp/mm, field 0.7, >= 0.35 ; rev B\n", false), "");
        // The same cells copied out of Excel, with either button. A table of a bench is still opened for its layout.
        for measured in [false, true] {
            assert_eq!(why("tabs.txt", b"mtf\t30 lp/mm\tfield 0,7\t>= 0,35\neyebox width\t>= 10 mm\n", measured), wavefront::TABS);
        }
        assert_eq!(why("bench.txt", b"Distortion\tPass if >= 0.35\n0.7\t0.41\n", true), "");
        assert!(why("book.xls", b"x", true).contains("pick CSV UTF-8"));
        assert!(why("ansi.csv", b"quantity,value,unit\nlateral color,2,\xb5m\n", true).contains("encoding UTF-8"));
        assert_eq!((why("s.csv", SPEC_SHAPE.as_bytes(), false), why("m.csv", MEASURED_SHAPE.as_bytes(), true)), (String::new(), String::new()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wavefront-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Two files that are saved one after the other: nothing is read before both are still.
    #[test]
    fn nothing_is_read_while_one_of_the_files_is_being_written() {
        let dir = folder("look-all");
        let (a, b) = (dir.join("a.csv"), dir.join("b.csv"));
        for f in [&a, &b] {
            std::fs::write(f, "one").unwrap();
        }
        let mut files = [read_source(&a).unwrap(), read_source(&b).unwrap(), Source { name: "example.csv".into(), text: String::new(), path: None, sha256: None, seen: Inputs::default() }];
        let mut look = || look_all(files.iter_mut(), Inputs::look);
        let changed = |f: &PathBuf| (f.clone(), inputs::Moved::Changed);
        assert_eq!(look(), Look::Same);
        std::fs::write(&a, "one two").unwrap();
        assert_eq!(look(), Look::Moving(vec![changed(&a)]));
        std::fs::write(&b, "one two").unwrap();
        assert_eq!(look(), Look::Moving(vec![changed(&a), changed(&b)]));
        assert_eq!(look(), Look::Settled(vec![changed(&b)]));
        assert_eq!(look(), Look::Same);
        // The window came to the front: no second look is waited for.
        std::fs::write(&a, "one two three").unwrap();
        assert_eq!(look_all(files.iter_mut(), Inputs::look_now), Look::Settled(vec![changed(&a)]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_report_is_not_written_of_a_file_that_is_another_one_now() {
        let dir = folder("moved-since");
        let (a, b) = (dir.join("spec.csv"), dir.join("measured.csv"));
        std::fs::write(&a, "one").unwrap();
        std::fs::write(&b, "two").unwrap();
        let of: Vec<(PathBuf, String)> = [&a, &b].into_iter().map(|f| (f.clone(), read_source(f).unwrap().sha256.unwrap())).collect();
        assert_eq!((moved_since(&of), moved_since(&[])), (None, None));
        // The same words saved again are the same file.
        std::fs::write(&a, "one").unwrap();
        assert_eq!(moved_since(&of), None);
        std::fs::write(&a, "One").unwrap();
        assert_eq!(moved_since(&of).as_deref(), Some("spec.csv changed on disk since this answer"));
        std::fs::remove_file(&b).unwrap();
        assert_eq!(moved_since(&of).as_deref(), Some("spec.csv, measured.csv changed on disk since this answer"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_words_name_the_file() {
        assert_eq!(changed_words(&[]), "");
        assert_eq!(changed_words(&["spec.csv".into()]), "spec.csv changed on disk, so it was read again.");
        assert_eq!(changed_words(&["spec.csv".into(), "layout.txt".into()]), "spec.csv, layout.txt changed on disk, so they were read again.");
        let dir = folder("not-read");
        let f = dir.join("measured.csv");
        assert_eq!(not_read(&f, "why"), "measured.csv is no longer there.");
        std::fs::write(&f, "x").unwrap();
        assert_eq!(not_read(&f, "why"), "measured.csv could not be read again. why");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A spec with a bad line says so before a measured file is there. Every example's spec reads alone.
    #[test]
    fn a_spec_that_is_open_alone_is_read_at_once() {
        let src = |text: &str| Source { name: "spec.csv".into(), text: text.into(), path: None, sha256: None, seen: Inputs::default() };
        let bad = spec_alone(&src("mtf, 30 lp/mm, field 0.7, banana\n")).expect("the reason");
        assert!(bad.report.is_none() && bad.shown.error.is_some_and(|e| e.contains("spec.csv") && e.contains("line 1")));
        for s in SAMPLES {
            assert!(spec_alone(&src(s.4)).is_none(), "{}", s.0);
        }
    }

    #[test]
    fn the_file_shapes_on_the_check_page_are_read_and_every_line_passes() {
        let made = wavefront::check("spec.csv", SPEC_SHAPE, "measured.csv", MEASURED_SHAPE).unwrap();
        assert_eq!(made.verdicts.len(), 3);
        assert_eq!(made.exit_code(), 0, "{}", wavefront::text(&made));
    }

    /// The layout on the Check page reads a table with its headings. By hand: the worse curve is 0.40, which is over 0.35.
    #[test]
    fn the_layout_shape_on_the_check_page_reads_a_table() {
        let table = "Frequency\tT 0.7\tS 0.7\tRemark\n30\t0.41\t0.40\t\n";
        let made = wavefront::check_with("spec.csv", "mtf, 30 lp/mm, field 0.7, >= 0.35\n", "table.txt", table, Some(("layout.txt", LAYOUT_SHAPE))).unwrap();
        assert_eq!(made.exit_code(), 0, "{}", wavefront::text(&made));
    }

    /// A sign-off is no table of numbers: it is known for what it is, and the other places name its button.
    #[test]
    fn a_sign_off_is_not_taken_for_a_table() {
        assert_eq!(holds(include_str!("../../wavefront/example/signoff.txt")), Holds::SignOff);
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wavefront/example/signoff.txt");
        for measured in [false, true] {
            assert!(read_as(&path, measured).is_err_and(|e| e.contains("Use Open sign-off")));
        }
        assert!(read_layout(&path).is_err_and(|e| e.contains("Use Open sign-off")));
        // A wrong line leaves it a sign-off, so that it is refused with its line and the result stays.
        assert_eq!(holds("Prepared by: Ana\nReviewed by: Ben Lee | 2026-12-18\n"), Holds::SignOff);
        assert_eq!(holds("Prepared by: Lee, Ana\nBen Lee\n,,,\n"), Holds::SignOff);
        assert_eq!(holds("Prepared by: Ana | 2026-12-17\nReviewed by Ben Lee, 2026-12-18\n"), Holds::SignOff);
        assert_eq!(holds("Statement: Measured on bench 3,\nat 23 C, one eye\nPrepared by: Ana\n"), Holds::SignOff);
        assert_eq!(holds("Statement: Measured at\n10, 20 and 30 lp/mm\nPrepared by: Ana\n"), Holds::SignOff);
        // With no line of a sign-off behind them they are the rows of a table.
        assert_ne!(holds("Statement: bench 3\n10, 20, 30\n11, 21, 31\n"), Holds::SignOff);
        assert_ne!(holds("Prepared by: Ana\neye relief, >= 12 mm\n"), Holds::SignOff);
        // What a bench wrote above its table does not make the table a sign-off.
        assert_eq!(holds("Prepared by: Ana\nFrequency\tT 0.7\n30\t0.41\n"), Holds::Table);
        // A cleared row at the top of a sheet does not change what a file is.
        assert_eq!(holds(",,,,\nquantity,frequency,field,value,unit\neye relief,,,13,mm\n"), Holds::Measured);
        assert_eq!(holds(",,,\neye relief,>= 12 mm,,\n"), Holds::Spec);
    }

    #[test]
    fn what_is_in_a_file_says_what_it_is_for() {
        assert_eq!([SPEC_SHAPE, MEASURED_SHAPE, LAYOUT_SHAPE, "Frequency\tT 0.7\n30\t0.41\n"].map(holds), [Holds::Spec, Holds::Measured, Holds::Layout, Holds::Table]);
        // A spec with a word that is not known has its limit, and a table may have a title above its headings.
        assert_eq!((holds("mft, 30 lp/mm, field 0.7, >= 0.35\n"), holds("Bench 3\nFrequency;T 0.7\n30;0,41\n")), (Holds::Spec, Holds::Table));
        // Excel puts a comment with a comma in quotes. It says as little about what the file is as one without.
        assert_eq!((holds(&format!("\"# VR lens, rev B\",,,\n{SPEC_SHAPE}")), holds(&format!("\"# Bench 3, 23 C\",,,,\n{MEASURED_SHAPE}"))), (Holds::Spec, Holds::Measured));
        // A spec with semicolons is still a spec, and a bench that names its separator has written no layout.
        assert_eq!((holds("mtf;30 lp/mm;field 0.7;>= 0.35\n"), holds("Separator = Tab\nFrequency\tT 0.7\n30\t0.41\n")), (Holds::Spec, Holds::Table));
    }

    /// The headings of a table may have a limit in them, and the command line reads such a table. By hand: the worse curve is
    /// 0.40, which is over 0.35. A spec, also one with a mistake in it, has no cell that is a plain number and stays a spec.
    #[test]
    fn a_table_with_a_limit_in_its_headings_is_read_as_a_table() {
        let dir = std::env::temp_dir().join(format!("wavefront-ui-limit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let open = |name: &str, text: &str| {
            let p = dir.join(name);
            std::fs::write(&p, text).unwrap();
            read_as(&p, true)
        };
        let src = |name: &str, text: &str| Source { name: name.into(), text: text.into(), path: None, sha256: None, seen: Inputs::default() };
        let (spec, table) = ("mtf, 30 lp/mm, field 0.7, >= 0.35\n", "Frequency;T 0.7;S 0.7;Pass if >= 0.35\n30;0.41;0.40;yes\n");
        for (sign, word) in [(";", "semicolon"), (",", "comma")] {
            let text = table.replace(';', sign);
            assert_eq!(holds(&text), Holds::Table, "{word}");
            let read = open(&format!("{word}.txt"), &text).unwrap_or_else(|e| panic!("{word}: {e}"));
            let layout = LAYOUT_SHAPE.replace("separator = tab", &format!("separator = {word}")).replace("not used = Remark", "not used = Pass if >= 0.35");
            let k = run_check(&src("spec.csv", spec), &read, Some(&src("layout.txt", &layout)), None);
            assert_eq!((k.shown.code, k.shown.error), (0, None), "{word}");
        }
        assert_eq!(holds("Bench 3, pass >= 0.35\nFrequency\tT 0.7\n30\t0.41\n"), Holds::Table);
        for (text, words) in [("mft, 30 lp/mm, field 0.7, >= 0.35\nmtf, 30 lp/mm, field 0, >= 0.50\n", "use Open spec"), ("mtf;30 lp/mm;field 0.7;>= 0.35\nmtf;30 lp/mm;field 0;>= 0.50\n", "each semicolon to a comma")] {
            assert_eq!(holds(text), Holds::Spec, "{text}");
            assert!(open("spec.txt", text).is_err_and(|e| e.contains(words)), "{text}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A spec that is opened as the measured file, and a table that is opened as the spec, each get the button to use. A good file
    /// with a word or a number of the other kind in it goes to its own place.
    #[test]
    fn a_spec_and_a_table_in_the_wrong_place_name_the_button_to_use() {
        let dir = std::env::temp_dir().join(format!("wavefront-ui-wrong-place-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let open = |text: &str, measured: bool| {
            let p = dir.join("file.csv");
            std::fs::write(&p, text).unwrap();
            read_as(&p, measured)
        };
        // Specs, also with a forgotten unit, which leaves a plain number in a cell.
        for spec in [
            "mtf, 30 lp/mm, field 0.7, >= 0.35\nfocal length, 22\n",
            "mtf, 30, field 0.7, >= 0.35\nmtf, 30, field 0, >= 0.50\n",
            "focal length, 22 mm\nmtf, 30 cycles/degree, field 0, >= 0.35\n",
            // Two units forgotten: no line can be read whole.
            "mtf, 30, field 0.7, >= 0.35\nfocal length, 22\n",
        ] {
            assert_eq!(holds(spec), Holds::Spec, "{spec}");
            assert!(open(spec, true).is_err_and(|e| e.contains("use Open spec…")), "{spec}");
            assert!(open(spec, false).is_ok(), "{spec}");
        }
        assert!(open("mtf;30 lp/mm;field 0.7;>= 0.35\nfocal length;22\n", true).is_err_and(|e| e.contains("each semicolon to a comma")));
        // Tables whose first heading, or a line above the headings, is a word of a spec.
        for table in ["Distortion, T 0.7, Pass if >= 0.35\n-1.2,0.41,yes\n", "Distortion;T 0,7;Pass if >= 0,35\n-1,2;0,41;yes\n", "Focal length, 22 mm\nFrequency, T 0.7\n30,0.41\n", "Distortion\nMTF, T, S\n30,0.41,0.40\n", "Frequency\tT 0.7\n30\t0.41\n"] {
            assert_eq!(holds(table), Holds::Table, "{table}");
            assert!(open(table, true).is_ok(), "{table}");
        }
        // The same kind of file opened as the spec: the reason, and then the button.
        for table in ["Distortion, T 0.7, Pass if >= 0.35\n-1.2,0.41,yes\n", "Frequency\tT 0.7\n30\t0.41\n", "Frequency;T 0.7\n30;0.41\n"] {
            let why = match open(table, false) {
                Ok(src) => spec_alone(&src).and_then(|k| k.shown.error).unwrap_or_default(),
                Err(e) => e,
            };
            assert_eq!(why.matches("open it with Open measured file…").count(), 1, "{table}: {why}");
        }
        // A spec with a mistake is no table, and gets only its reason.
        let bad = open("mtf, 30 lp/mm, field 0.7, banana\n", false).ok().and_then(|s| spec_alone(&s)).and_then(|k| k.shown.error).unwrap_or_default();
        assert!(bad.contains("line 1") && !bad.contains("Open measured file"), "{bad}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_example_is_saved_as_two_files_that_check_reads_and_never_over_a_file() {
        let dir = std::env::temp_dir().join(format!("wavefront-ui-example-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (_, _, _, name, spec, meas) in SAMPLES {
            let measured = name.replace("spec", "measured");
            let [a, b] = write_example(&dir, [(name, spec), (measured.as_str(), meas)]).unwrap();
            let (a, b) = (read_source(&a).unwrap(), read_source(&b).unwrap());
            assert!((a.text.as_str(), b.text.as_str()) == (spec, meas) && !is_measured(&a.text) && is_measured(&b.text), "{name}");
            assert!(run_check(&a, &b, None, None).report.is_some(), "{name}");
        }
        // One of the two is there, with other words: it stays, and the other is not written.
        std::fs::remove_file(dir.join("vr-lens-spec.csv")).unwrap();
        std::fs::write(dir.join("vr-lens-measured.csv"), "mine").unwrap();
        let (_, _, _, name, spec, meas) = SAMPLES[0];
        assert!(write_example(&dir, [(name, spec), ("vr-lens-measured.csv", meas)]).unwrap_err().contains("nothing was written"));
        assert_eq!(std::fs::read_to_string(dir.join("vr-lens-measured.csv")).unwrap(), "mine");
        assert!(!dir.join("vr-lens-spec.csv").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A verdict line is read by its first word, and the quantity lines of a calc (which start with two spaces) are not.
    #[test]
    fn a_line_is_a_verdict_by_the_word_the_command_line_starts_it_with() {
        assert_eq!(word_of("PASS         Eye relief: 13.5 mm"), Some(Word::Pass));
        assert_eq!(word_of("FAIL         MTF: 0.31"), Some(Word::Fail));
        assert_eq!(word_of("Not checked  Distortion: nothing was measured"), Some(Word::NotChecked));
        assert_eq!(word_of("  rayleigh range         738.16 mm"), None);
        assert_eq!(word_of("PASSIVE"), None);
    }

    /// A line that cannot be read gives its reason and no row: nothing in it could be taken for a number.
    #[test]
    fn a_line_that_cannot_be_read_has_a_reason_and_no_rows() {
        let s = calc_line("beam, wavelength 1064 nm, waist five mm").expect("a line");
        assert!(s.rows.is_empty() && s.error.is_some() && s.code == 2, "{s:?}");
        assert!(calc_line("   ").is_none());
        for hostile in ["--help", "-h", "design.csv", "notes.TXT"] {
            let s = calc_line(hostile).expect("a line");
            assert!(s.rows.is_empty() && s.error.is_some(), "{hostile}: {s:?}");
        }
    }

    /// Exit code 0 with no verdict row judged nothing, and the status bar must not say a requirement passed.
    /// Line from the finding of the review (a test run: code 0, no PASS or FAIL row).
    #[test]
    fn a_calc_line_with_no_limit_does_not_say_every_requirement_passed() {
        let s = calc_line("train, space 200 mm, lens 100 mm").expect("a line");
        assert_eq!(s.code, 0, "{s:?}");
        assert!(s.rows.iter().all(|r| r.word.is_none()), "{s:?}");
        assert!(!code_words(&s).contains("passed"), "{}", code_words(&s));
        let p = calc_line("beam, wavelength 1064 nm, waist 0.5 mm, rayleigh range >= 500 mm").expect("a line");
        assert_eq!((p.code, code_words(&p)), (0, "every requirement passed"));
    }

    /// An object at the focal point has its image at infinity, and the focal length is 100 mm all the same: below 120 mm it fails.
    #[test]
    fn an_image_at_infinity_does_not_hide_the_other_results_of_the_line() {
        let s = calc_line("train, space 100 mm, lens 100 mm, efl >= 120 mm").expect("a line");
        assert_eq!(s.code, 3, "{s:?}");
        assert!(s.rows.iter().any(|r| r.text.contains("at infinity")) && s.rows.iter().any(|r| r.word == Some(Word::Fail) && r.text.contains("100 mm")), "{s:?}");
        assert!(has_no_number("  efl  inf mm") && has_no_number("  efl  NaN mm"));
    }

    /// A number too large to read is a malformed line, as in every Quarter app: refused as bad input (exit 2), naming its line and the reason,
    /// never a PASS and never a FAIL. (The test of 5ff3c730 expected Not checked, code 5; the engine rule of 826075d5 is the later one.)
    #[test]
    fn a_number_too_large_to_read_is_refused_as_bad_input_naming_the_line() {
        let s = calc_line("train, space 1e308 m, lens 1e-308 mm, magnification -1.2 .. -0.8").expect("a line");
        assert_eq!(s.code, 2, "{s:?}");
        assert!(s.rows.is_empty(), "no row, so no PASS and no FAIL: {s:?}");
        let why = s.error.clone().expect("a reason");
        assert!(why.contains("line 1") && why.contains("space is too large a number") && why.contains("smaller number"), "{why}");
        assert!(!why.to_lowercase().contains("nan") && !why.contains("PASS") && !why.contains("FAIL"), "{why}");
    }

    /// A spec that cannot be read gives the command line's reason, exit code 2 and no row, and no report to save.
    #[test]
    fn a_spec_that_cannot_be_read_has_a_reason_and_no_rows() {
        let src = |name: &str, text: &str| Source { name: name.into(), text: text.into(), path: None, sha256: None, seen: Inputs::default() };
        let k = run_check(&src("spec.csv", "mtf, 30 lp/mm, field 0.7, banana\n"), &src("measured.csv", "mtf,30 lp/mm,0.7,0.41\n"), None, None);
        assert!(k.shown.rows.is_empty() && k.shown.code == 2 && k.report.is_none(), "{:?}", k.shown);
        assert!(k.shown.error.is_some_and(|e| e.contains("spec.csv") && e.contains("line 1")));
    }

    #[test]
    fn a_report_is_offered_only_with_something_to_save() {
        assert!(report_offered("file.report", Page::Check, true, false) && report_offered("file.excel", Page::Calc, false, true));
        assert!(!report_offered("file.report", Page::Check, false, true), "no check yet");
        assert!(!report_offered("file.excel", Page::Home, true, true), "the start page");
        assert!(report_offered("file.spec", Page::Home, false, false));
        assert!(report_offered("file.again", Page::Check, false, false) && !report_offered("file.again", Page::Calc, true, true));
    }
}

#[cfg(test)]
mod draft_tests {
    use wavefront::editor::Column;

    use super::{Page, Wavefront};

    fn keeping<'a>(cx: &'a mut gpui::TestAppContext, drafts: &std::path::Path) -> (gpui::Entity<Wavefront>, &'a mut gpui::VisualTestContext) {
        cx.update(|cx| quarter_kit::settings::init("Wavefront", &[], cx));
        let (w, cx) = cx.add_window_view(|window, cx| Wavefront::new(vec![], window, cx));
        w.update(cx, |w, cx| {
            w.drafts.dir = Some(drafts.into());
            w.restore_left(cx);
        });
        cx.run_until_parked();
        (w, cx)
    }

    /// A calc line that was typed comes back after a window that went without a word. Wave writes no file, so there is
    /// none to leave untouched or to have changed.
    #[gpui::test]
    fn a_typed_line_comes_back_after_a_crash(cx0: &mut gpui::TestAppContext) {
        let drafts = std::env::temp_dir().join(format!("wavefront-draft-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&drafts);
        let typed = "beam, wavelength 1064 nm, waist 0.7 mm";
        {
            let (w, cx) = keeping(cx0, &drafts);
            let calc = w.read_with(cx, |w, _| w.calc.clone());
            calc.update(cx, |i, cx| i.set_by_automation(typed, cx));
            cx.run_until_parked();
            cx.executor().advance_clock(std::time::Duration::from_millis(1500));
            cx.run_until_parked();
            cx.update(|w, _| w.remove_window());
        }
        cx0.run_until_parked();
        let (w, cx) = keeping(cx0, &drafts);
        let (line, shown) = w.read_with(cx, |w, cx| (w.calc.read(cx).text().to_string(), w.calc_shown.is_some()));
        assert_eq!(line, typed);
        assert!(shown, "and it is worked out again");
        let _ = std::fs::remove_dir_all(drafts);
    }

    /// A lens with a half typed number and a glass that Wave does not know comes back with both. After Don't save it does not, and the
    /// calc line, which nobody asked about, does.
    #[gpui::test]
    fn a_lens_with_a_cell_that_cannot_be_read_comes_back(cx0: &mut gpui::TestAppContext) {
        let drafts = std::env::temp_dir().join(format!("wavefront-draft-lens-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&drafts);
        let typed = "beam, wavelength 1064 nm, waist 0.7 mm";
        let kept = |cx: &mut gpui::VisualTestContext| {
            cx.run_until_parked();
            cx.executor().advance_clock(std::time::Duration::from_millis(1500));
            cx.run_until_parked();
        };
        {
            let (w, cx) = keeping(cx0, &drafts);
            w.update(cx, |w, cx| {
                w.new_lens(cx);
                w.change_lens(|l| l.set_cell(1, Column::Radius, "-300"), cx);
            });
            // Kept once while it could be read, and then again with what cannot.
            kept(cx);
            w.update(cx, |w, cx| {
                w.change_lens(|l| l.set_cell(0, Column::Radius, "-"), cx);
                w.change_lens(|l| l.set_cell(0, Column::Glass, "unobtanium"), cx);
            });
            kept(cx);
            cx.update(|w, _| w.remove_window());
        }
        cx0.run_until_parked();
        {
            let (w, cx) = keeping(cx0, &drafts);
            let cells = w.read_with(cx, |w, _| w.bench.as_ref().map(|b| [(0, Column::Radius), (0, Column::Glass), (1, Column::Radius)].map(|(row, column)| b.history.now().cell(row, column).to_string())));
            assert_eq!(cells, Some(["-", "unobtanium", "-300"].map(String::from)));
            assert!(w.read_with(cx, |w, _| w.page == Page::Lens && w.bench.as_ref().is_some_and(|b| b.unsaved())));
            let calc = w.read_with(cx, |w, _| w.calc.clone());
            calc.update(cx, |i, cx| i.set_by_automation(typed, cx));
            kept(cx);
            cx.update(|w, cx| quarter_kit::titlebar::close(w, cx));
            cx.update(|w, cx| quarter_kit::ask::answer(1, w, cx)); // Don't save, in the kit's own question
            cx.run_until_parked();
            assert_eq!(cx.windows().len(), 0);
        }
        cx0.run_until_parked();
        let (w, cx) = keeping(cx0, &drafts);
        let (line, lens) = w.read_with(cx, |w, cx| (w.calc.read(cx).text().to_string(), w.bench.is_some()));
        assert_eq!((line.as_str(), lens), (typed, false));
        let _ = std::fs::remove_dir_all(drafts);
    }

    /// Wave closed by an internal error, and is started with another lens file. The lens that was not saved is one Undo back: that is
    /// said beside the error, and it comes back once more at the start after.
    #[gpui::test]
    fn a_lens_from_before_a_crash_is_kept_when_another_one_is_opened(cx0: &mut gpui::TestAppContext) {
        let drafts = std::env::temp_dir().join(format!("wavefront-draft-behind-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&drafts);
        std::fs::create_dir_all(&drafts).unwrap();
        let other = drafts.join("other.zmx");
        std::fs::write(&other, wavefront::editor::Lens::doublet().to_zmx().unwrap()).unwrap();
        let kept = |cx: &mut gpui::VisualTestContext| {
            cx.run_until_parked();
            cx.executor().advance_clock(std::time::Duration::from_millis(1500));
            cx.run_until_parked();
        };
        {
            let (w, cx) = keeping(cx0, &drafts);
            w.update(cx, |w, cx| {
                w.new_lens(cx);
                w.change_lens(|l| l.set_cell(0, Column::Radius, "80"), cx);
            });
            kept(cx);
            cx.update(|w, _| w.remove_window());
        }
        cx0.run_until_parked();
        {
            // As `Wavefront::new` does it for one file.
            let (w, cx) = cx0.add_window_view(|window, cx| Wavefront::new(vec![], window, cx));
            w.update(cx, |w, cx| {
                w.drafts.dir = Some(drafts.clone());
                w.notice = Some(("Wave closed because of an internal error last time.".into(), false));
                w.bring_back(cx);
                w.keeping_problem(cx, |w, cx| w.open_any(&other, cx));
            });
            kept(cx);
            let (surfaces, notice) = w.read_with(cx, |w, _| (w.bench.as_ref().map(|b| b.history.now().surfaces.len()), w.notice.clone()));
            assert_eq!(surfaces, Some(3), "the file is in front");
            assert!(notice.is_some_and(|(t, good)| !good && t.starts_with("Wave closed because") && t.contains("Press Undo to get it back")));
            cx.update(|w, _| w.remove_window());
        }
        cx0.run_until_parked();
        let (w, cx) = keeping(cx0, &drafts);
        assert_eq!(w.read_with(cx, |w, _| w.bench.as_ref().map(|b| b.history.now().surfaces[0].radius.clone())).as_deref(), Some("80"));
        let _ = std::fs::remove_dir_all(drafts);
    }
}
