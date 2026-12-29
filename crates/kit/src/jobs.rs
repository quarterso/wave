//! The page "Jobs" of an app: every job its command line does, with a box for each thing the job asks for. The app gives a
//! list of [`Job`]s; the page fills in the words of the command, runs the app's own program with them and shows what it says.
//! Nothing is judged here: the words and the exit code are the command line's, so the window cannot say something else. A
//! result goes when a file that it rests on changes.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use gpui::{AnyElement, ClipboardItem, Context, Div, Entity, FontWeight, ObjectFit, PathPromptOptions, Render, Role, SharedString, Stateful, Window, div, img, prelude::*, px};
use quarter_shell::theme::Theme;

use crate::FollowsFocus;
use crate::input::{Input, InputEvent};
use crate::inputs::{self, Seen};
use crate::look::{Kind, button, c, icon, small_title};
use crate::pieces::{check, chip, field, page_title};
use crate::scale;

/// What a box of a job takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    /// A file to read.
    File,
    /// Files to read, one or more.
    Files,
    Folder,
    Text,
    /// The name of one column of the job's first file. The names are offered when the app can read them.
    Column,
    /// One or more of them, with commas between.
    Columns,
    /// One of these words.
    One(&'static [&'static str]),
    /// On or off.
    Switch,
    /// A new file with this ending, that the job writes.
    New(&'static str),
    /// A chart that the job draws as an SVG file: always asked for, and shown under the result.
    Chart,
}

/// Where the answer goes in the command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goes {
    /// A word of its own, in the order of the boxes and before everything else.
    Place,
    /// After this option, such as `--limit`.
    After(&'static str),
    /// After this option, once for each part between semicolons.
    Each(&'static str),
    /// A cell of the one line with commas that ends the command, such as `return loss >= {}`.
    Cell(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub label: &'static str,
    pub ask: Ask,
    pub goes: Goes,
    /// The job cannot start without it.
    pub must: bool,
    /// Grey in the empty box: a value as a person would type it.
    pub hint: &'static str,
}

impl Field {
    pub const fn must(label: &'static str, ask: Ask, goes: Goes, hint: &'static str) -> Field {
        Field { label, ask, goes, must: true, hint }
    }

    pub const fn may(label: &'static str, ask: Ask, goes: Goes, hint: &'static str) -> Field {
        Field { label, ask, goes, must: false, hint }
    }
}

/// Values and files to try a job with. All of it is made up, and the page says so.
#[derive(Clone, Copy, Debug)]
pub struct Example {
    /// The files, by name and text. They are written into a new folder for temporary files.
    pub files: &'static [(&'static str, &'static str)],
    /// One value for each box, in their order. `@name` is a file of this example, or a new one beside them; `@` alone is their
    /// folder; `on` turns a switch on; an empty value leaves the box empty. Several files: `@a.csv;@b.csv`.
    pub values: &'static [&'static str],
    /// What the job says of it: the exit code, and words that stand in the answer. Each app holds its examples to this.
    pub gives: (i32, &'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Job {
    /// Unique in the app.
    pub id: &'static str,
    pub group: &'static str,
    pub title: &'static str,
    /// What it answers, and what it needs, in one or two sentences.
    pub about: &'static str,
    /// The first words of the command, after the name of the program.
    pub command: &'static [&'static str],
    pub fields: &'static [Field],
    pub example: Example,
}

/// The words of the command for these answers (one for each box), or what is missing or cannot be used, as a sentence.
pub fn words(job: &Job, answers: &[String]) -> Result<Vec<String>, String> {
    let (mut places, mut options, mut cells) = (vec![], vec![], vec![]);
    for (f, a) in job.fields.iter().zip(answers) {
        let a = a.trim();
        if a.is_empty() || f.ask == Ask::Switch && a != "on" {
            if f.must {
                return Err(format!("{} is needed.", f.label));
            }
            continue;
        }
        // The command would take such an answer for an option of its own.
        if a.starts_with("--") {
            return Err(format!("{} cannot begin with two dashes.", f.label));
        }
        match f.goes {
            Goes::Place if f.ask == Ask::Files => places.extend(a.split('\n').map(str::to_string)),
            Goes::Place if f.ask == Ask::Columns => places.extend(a.split(',').map(str::trim).filter(|w| !w.is_empty()).map(str::to_string)),
            Goes::Place => places.push(a.to_string()),
            Goes::After(o) if f.ask == Ask::Switch => options.push(o.to_string()),
            Goes::After(o) => options.extend([o.to_string(), a.to_string()]),
            Goes::Each(o) => a.split(if f.ask == Ask::Files { '\n' } else { ';' }).map(str::trim).filter(|w| !w.is_empty()).for_each(|w| options.extend([o.to_string(), w.to_string()])),
            Goes::Cell(line) => {
                // A comma ends a cell: 0,5 would be read as 0 and lose the rest. A box for whole limits takes them.
                if a.contains(',') && matches!(f.ask, Ask::File | Ask::New(_)) {
                    return Err(format!("{}: this job cannot read a file with a comma in its name or folder.", f.label));
                }
                if line != "{}" && a.contains(',') {
                    return Err(format!("{}: write a point and not a comma in \"{a}\".", f.label));
                }
                cells.push(line.replace("{}", a));
            }
        }
    }
    let mut all: Vec<String> = job.command.iter().map(|w| w.to_string()).collect();
    all.extend(places);
    all.extend(options);
    if !cells.is_empty() {
        all.push(cells.join(", "));
    }
    Ok(all)
}

/// The command as a person types it in a terminal: a word with a space or a sign in it stands in quotes.
pub fn typed(program: &str, words: &[String]) -> String {
    let plain = |w: &str| !w.is_empty() && w.chars().all(|ch| ch.is_alphanumeric() || "-_./\\:=+%,".contains(ch));
    std::iter::once(program.to_string()).chain(words.iter().map(|w| if plain(w) { w.clone() } else { format!("\"{}\"", w.replace('"', "\\\"")) })).collect::<Vec<_>>().join(" ")
}

/// The folder of the first file that was chosen to read: a new file is offered beside it. Of several files in one box the first one counts.
fn beside(fields: &[Field], answers: &[String]) -> Option<PathBuf> {
    let first = answers.iter().zip(fields).filter(|(_, f)| matches!(f.ask, Ask::File | Ask::Files)).find_map(|(a, _)| a.split('\n').next().filter(|a| !a.is_empty()))?;
    Path::new(first).parent().map(Path::to_path_buf)
}

/// Said behind the name of a file that changed.
const RUN_AGAIN: &str = "Press Run for the answer of the files as they are now.";

/// The files that a result rests on: those in the boxes to read, those of a folder, and those that one of them names, such as
/// the spec or the folder of pictures in the plan of a report. A named file can name files too: the inspection in the plan
/// names a curve. It ends there. What the job writes is not among them.
#[derive(Clone, Debug, Default)]
struct Behind {
    files: Vec<PathBuf>,
    folders: Vec<PathBuf>,
    written: Vec<PathBuf>,
    /// The time and size of each right before the job read them.
    seen: Vec<Seen>,
}

impl Behind {
    fn of(fields: &[Field], answers: &[String]) -> Behind {
        let mut b = Behind::default();
        for (f, a) in fields.iter().zip(answers) {
            let paths = a.split('\n').map(str::trim).filter(|p| !p.is_empty()).map(PathBuf::from);
            match f.ask {
                Ask::File | Ask::Files => paths.for_each(|p| {
                    let named = named_in(&p);
                    let mut further = BTreeSet::new();
                    for n in &named {
                        if further.len() >= NAMES {
                            break;
                        }
                        further.extend(named_in(n));
                    }
                    b.folders.extend(folders_in(&p));
                    b.files.extend(named.into_iter().chain(further));
                    b.files.push(p);
                }),
                Ask::Folder => b.folders.extend(paths),
                Ask::New(_) => b.written.extend(paths),
                _ => {}
            }
        }
        b.seen = b.look();
        b
    }

    /// One look: the time and size of each file. None of them is read.
    fn look(&self) -> Vec<Seen> {
        let in_folders = self.folders.iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && !passing(p) && !self.written.contains(p)));
        let mut all: Vec<PathBuf> = self.files.iter().cloned().chain(in_folders).collect();
        all.sort();
        all.dedup();
        all.into_iter().map(|path| {
            let stamp = std::fs::metadata(&path).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
            Seen { path, stamp }
        }).collect()
    }

    /// The page saved a file of its own, which may be in a folder of the job.
    fn wrote(&mut self, path: &Path) {
        self.written.push(path.to_path_buf());
        let files = &self.files;
        self.seen.retain(|s| s.path.as_path() != path || files.contains(&s.path));
    }

    /// What to say when the files are not as they were. None while they are.
    fn since(&self) -> Option<String> {
        let mut now = self.look();
        if now == self.seen {
            return None;
        }
        let mut was = self.seen.clone();
        // A file that came into a folder was not there before, and one that left it is not there now.
        let none = |s: &Seen| Seen { path: s.path.clone(), stamp: None };
        let came: Vec<Seen> = now.iter().filter(|n| was.iter().all(|w| w.path != n.path)).map(none).collect();
        let left: Vec<Seen> = was.iter().filter(|w| now.iter().all(|n| n.path != w.path)).map(none).collect();
        was.extend(came);
        now.extend(left);
        let moved = inputs::moved(&was, &now);
        match moved.len() {
            0 => None,
            1..=3 => Some(inputs::say(&moved)),
            n => Some(format!("{n} files of this job changed on disk.")),
        }
    }
}

/// A file that a system or a program puts into a folder for itself: it is no file of a job.
fn passing(p: &Path) -> bool {
    p.file_name().is_some_and(|n| {
        let n = n.to_string_lossy().to_lowercase();
        n.starts_with('.') || n.starts_with("~$") || n == "thumbs.db" || n == "desktop.ini"
    })
}

/// The most names of one file that are looked for on the disk.
const NAMES: usize = 500;

/// The cells of a small text file, for a name with a space in it, and each word of them, for a line such as
/// `check spec.csv measured.csv`. A name on another computer is left out: only asking for it would sign this person in there.
fn words_in(file: &Path) -> BTreeSet<String> {
    if !std::fs::metadata(file).is_ok_and(|m| m.is_file() && m.len() <= 1 << 20) {
        return BTreeSet::new();
    }
    let Ok(text) = std::fs::read_to_string(file) else { return BTreeSet::new() };
    let away = |w: &str| w.starts_with(['/', '\\']) && w[1..].starts_with(['/', '\\', '?']);
    text.split([',', ';', '\t', '\n', '"']).flat_map(|cell| std::iter::once(cell.trim()).chain(cell.split_whitespace())).filter(|w| w.contains(char::is_alphanumeric) && !away(w)).map(str::to_string).collect()
}

/// The files that a small text file names and that stand beside it.
fn named_in(file: &Path) -> Vec<PathBuf> {
    let Some(dir) = file.parent() else { return vec![] };
    // A name ends in a point and a few letters. A number such as 1.5e3 is none.
    let a_name = |w: &String| w.parse::<f64>().is_err() && w.rsplit_once('.').is_some_and(|(name, end)| !name.is_empty() && (1..=5).contains(&end.len()) && end.chars().all(|c| c.is_ascii_alphanumeric()) && end.contains(|c: char| c.is_ascii_alphabetic()));
    words_in(file).into_iter().filter(a_name).take(NAMES).map(|w| dir.join(w)).filter(|p| p.is_file() && p.as_path() != file).collect()
}

/// The folders that a small text file names, such as the pictures of an edge in the plan of a report.
fn folders_in(file: &Path) -> Vec<PathBuf> {
    let Some(dir) = file.parent() else { return vec![] };
    // Any word can be the name of a folder, so what lies beside the file is listed once and not asked for word by word.
    let there: BTreeSet<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_lowercase()).collect();
    let may_be = |w: &String| w.contains(['/', '\\']) || !w.is_ascii() || there.contains(&w.to_lowercase());
    words_in(file).into_iter().filter(may_be).take(NAMES).map(|w| dir.join(w)).filter(|p| p.is_dir()).collect()
}

static EXAMPLES: AtomicU32 = AtomicU32::new(0);

/// Writes the files of an example into a new folder, and gives the answers for the boxes. The folder is new each time, so
/// an example that a person changed is not written over.
pub fn lay_out(job: &Job) -> Result<(PathBuf, Vec<String>), String> {
    let dir = std::env::temp_dir().join(format!("quarter-example-{}-{}-{}", job.id, std::process::id(), EXAMPLES.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&dir).map_err(|e| format!("The example was not written: {e}."))?;
    for (name, text) in job.example.files {
        std::fs::write(dir.join(name), text).map_err(|e| format!("The example was not written: {e}."))?;
    }
    let one = |v: &str| match v.strip_prefix('@') {
        Some("") => dir.display().to_string(),
        Some(name) => dir.join(name).display().to_string(),
        None => v.to_string(),
    };
    let answers = job.fields.iter().zip(job.example.values).map(|(f, v)| if f.ask == Ask::Files { v.split(';').map(one).collect::<Vec<_>>().join("\n") } else { one(v) }).collect();
    Ok((dir, answers))
}

/// What the program said.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    pub out: String,
    pub err: String,
    /// None when it was stopped or ended by a fault.
    pub code: Option<i32>,
}

/// Runs the words of a command. The flag is set when a person presses Stop.
pub type Run = Arc<dyn Fn(&[String], &AtomicBool) -> Result<Said, String> + Send + Sync>;

/// The app's own program as its command line, `Pilot.exe --cli ...`: a process of its own, so a job that takes long or ends by
/// a fault does not take the window with it.
pub fn own_program() -> Run {
    Arc::new(|words, stop| {
        let me = std::env::current_exe().map_err(|e| format!("The program was not found: {e}."))?;
        program(&me, &["--cli"], words, stop)
    })
}

/// The most that is read of an answer. The rest is not shown, and that is said.
const MOST: u64 = 8 << 20;

pub fn program(exe: &Path, first: &[&str], words: &[String], stop: &AtomicBool) -> Result<Said, String> {
    let mut child = Command::new(exe).args(first).args(words).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("The job did not start: {e}."))?;
    let read = |from: Option<Box<dyn Read + Send>>| std::thread::spawn(move || {
        let mut bytes = vec![];
        if let Some(mut from) = from {
            let _ = from.by_ref().take(MOST).read_to_end(&mut bytes);
            // The rest is read and dropped, or the program would wait for ever for room to write.
            if std::io::copy(&mut from, &mut std::io::sink()).unwrap_or(0) > 0 {
                bytes.extend(b"\n(The answer is longer than 8 MB. The rest is not shown.)\n");
            }
        }
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let out = read(child.stdout.take().map(|p| Box::new(p) as _));
    let err = read(child.stderr.take().map(|p| Box::new(p) as _));
    let ended = loop {
        if stop.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        match child.try_wait() {
            Ok(Some(s)) => break s.code(),
            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
            Err(e) => return Err(format!("The job was lost: {e}.")),
        }
    };
    Ok(Said { out: out.join().unwrap_or_default(), err: err.join().unwrap_or_default(), code: ended })
}

/// What an exit code of the suite means. It says no PASS: only a line of the answer does.
pub fn code_words(code: Option<i32>) -> &'static str {
    match code {
        Some(0) => "Finished. Nothing failed.",
        Some(1) => "Finished. Something was found: a difference, a signal or a failed check.",
        Some(2) => "It could not start or could not read something. The reason is below.",
        Some(3) => "Finished. A limit is not held.",
        Some(5) => "Finished, but not everything was checked.",
        Some(_) => "It ended in a way that is not known. Do not use the result.",
        None => "It was stopped or ended by a fault. There is no result.",
    }
}

/// How a line of an answer reads: by the word it begins with, and nothing else.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Good,
    Bad,
    Open,
    Plain,
}

pub fn tone(line: &str) -> Tone {
    let l = line.trim_start().trim_start_matches('[');
    let word = |w: &str| l.strip_prefix(w).is_some_and(|r| r.chars().next().is_none_or(|ch| !ch.is_alphanumeric()));
    if word("PASS") || line.trim_start().starts_with("[pass]") {
        Tone::Good
    } else if word("FAIL") || word("FAILS") || word("FAILED") || line.trim_start().starts_with("[fail]") {
        Tone::Bad
    } else if word("Not checked") || word("NOT CHECKED") || line.trim_start().starts_with("[not checked]") {
        Tone::Open
    } else {
        Tone::Plain
    }
}

/// The lines that are drawn. A longer answer is saved or copied whole.
const DRAWN: usize = 600;

/// Reads the names of the columns of a file.
pub type Columns = fn(&Path) -> Result<Vec<String>, String>;

struct Sheet {
    answers: Vec<String>,
    boxes: Vec<Option<Entity<Input>>>,
    columns: Vec<String>,
    /// The folder of the example that was run, and what it put in the boxes. A box that was changed since is emptied here.
    example: Option<(PathBuf, Vec<String>)>,
    result: Option<(Vec<String>, Said)>,
    /// The files that the result rests on.
    behind: Behind,
    chart: Option<PathBuf>,
    wrong: Option<String>,
}

/// What the page and the record say while the boxes hold something of the example, so that what comes out of it is never
/// taken for real. None when they hold nothing of it.
fn made_up(fields: &[Field], s: &Sheet) -> Option<(&'static str, &'static str)> {
    let (dir, given) = s.example.as_ref()?;
    // As it was run, or with a file of the example still read.
    let read = |(f, a): (&Field, &String)| matches!(f.ask, Ask::File | Ask::Files | Ask::Folder) && a.split('\n').any(|p| Path::new(p).starts_with(dir));
    if s.answers == *given || fields.iter().zip(&s.answers).any(read) {
        return Some(("The files and numbers of the example are made up.", "The files and numbers are those of the example: made up."));
    }
    let number = |((f, a), g): ((&Field, &String), &String)| f.ask == Ask::Text && a == g && g.chars().any(|c| c.is_ascii_digit());
    let some = "Some numbers are still those of the example: made up.";
    fields.iter().zip(&s.answers).zip(given).any(number).then_some((some, some))
}

pub struct Jobs {
    pub theme: Theme,
    /// The command line's name, `pilot`.
    program: &'static str,
    version: &'static str,
    jobs: &'static [Job],
    run: Run,
    names: Option<Columns>,
    find: Entity<Input>,
    pub on: Option<usize>,
    sheets: Vec<Option<Sheet>>,
    going: Option<(usize, Arc<AtomicBool>)>,
    note: Option<(String, Option<PathBuf>)>,
}

impl Jobs {
    pub fn new(program: &'static str, version: &'static str, jobs: &'static [Job], run: Run, names: Option<Columns>, theme: Theme, cx: &mut Context<Self>) -> Self {
        let find = cx.new(|cx| Input::new("Find a job", theme.clone(), cx));
        cx.subscribe(&find, |_, _, e, cx| if matches!(e, InputEvent::Changed) { cx.notify() }).detach();
        // The results follow their files, also while another window is in front.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(inputs::EVERY).await;
                if this.update(cx, |s, cx| s.look_at_files(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        Jobs { theme, program, version, jobs, run, names, find, on: None, sheets: jobs.iter().map(|_| None).collect(), going: None, note: None }
    }

    /// The window has another look now.
    pub fn look(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.find.update(cx, |i, _| i.theme = theme.clone());
        for b in self.sheets.iter().flatten().flat_map(|s| s.boxes.iter().flatten()) {
            b.update(cx, |i, _| i.theme = theme.clone());
        }
        self.theme = theme;
        cx.notify();
    }

    pub fn open(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(n) = self.jobs.iter().position(|j| j.id == id) else { return };
        if self.sheets[n].is_none() {
            let job = &self.jobs[n];
            let boxes = job.fields.iter().enumerate().map(|(i, f)| matches!(f.ask, Ask::Text | Ask::Column | Ask::Columns).then(|| {
                let b = cx.new(|cx| Input::new(f.hint, self.theme.clone(), cx));
                cx.subscribe(&b, move |s: &mut Self, b, e, cx| match e {
                    InputEvent::Changed => {
                        let text = b.read(cx).text().to_string();
                        s.answered(n, i, text, cx);
                    }
                    InputEvent::Enter { .. } => s.start(cx),
                    _ => {}
                }).detach();
                b
            })).collect();
            self.sheets[n] = Some(Sheet { answers: vec![String::new(); job.fields.len()], boxes, columns: vec![], example: None, result: None, behind: Behind::default(), chart: None, wrong: None });
        }
        self.on = Some(n);
        self.note = None;
        cx.notify();
    }

    /// One answer changed. The result below was of other answers, so it goes.
    fn answered(&mut self, n: usize, i: usize, answer: String, cx: &mut Context<Self>) {
        if let Some((_, stop)) = self.going.take_if(|g| g.0 == n) {
            stop.store(true, Ordering::Relaxed);
        }
        let first = self.jobs[n].fields.iter().position(|f| matches!(f.ask, Ask::File | Ask::Files));
        let Some(s) = &mut self.sheets[n] else { return };
        if let Some(given) = s.example.as_mut().and_then(|e| e.1.get_mut(i)).filter(|g| **g != answer) {
            given.clear();
        }
        s.answers[i] = answer;
        (s.result, s.chart, s.wrong) = (None, None, None);
        self.note = None;
        if first == Some(i) {
            self.read_columns(n, i, cx);
        }
        cx.notify();
    }

    fn read_columns(&mut self, n: usize, i: usize, cx: &mut Context<Self>) {
        let wanted = self.jobs[n].fields.iter().any(|f| matches!(f.ask, Ask::Column | Ask::Columns));
        let (Some(names), Some(s)) = (self.names.filter(|_| wanted), &mut self.sheets[n]) else { return };
        s.columns.clear();
        let file = s.answers[i].split('\n').next().unwrap_or_default().to_string();
        let path = PathBuf::from(&file);
        let read = cx.background_spawn(async move { names(&path) });
        cx.spawn(async move |this, cx| {
            let got = read.await;
            this.update(cx, |s, cx| {
                // The answer of a file that was changed since is of no use.
                if let Some(s) = s.sheets[n].as_mut().filter(|s| s.answers[i].split('\n').next() == Some(&file)) {
                    s.columns = got.unwrap_or_default();
                    cx.notify();
                }
            }).ok();
        }).detach();
    }

    /// Fills a box as a person would, and lets the page know.
    pub fn set(&mut self, i: usize, answer: &str, cx: &mut Context<Self>) {
        let Some(n) = self.on else { return };
        if let Some(b) = self.sheets[n].as_ref().and_then(|s| s.boxes[i].clone()) {
            b.update(cx, |b, cx| b.set(answer, cx));
        }
        self.answered(n, i, answer.to_string(), cx);
    }

    fn choose(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(n) = self.on else { return };
        let f = &self.jobs[n].fields[i];
        if let Ask::New(end) = f.ask {
            let near = self.sheets[n].as_ref().and_then(|s| beside(self.jobs[n].fields, &s.answers));
            let rx = cx.prompt_for_new_path(&crate::save::dir(near.as_deref()), Some(&format!("{}.{end}", self.jobs[n].id)));
            cx.spawn(async move |this, cx| {
                if let Ok(Ok(Some(p))) = rx.await {
                    let p = crate::save::with_extension(p, end);
                    this.update(cx, |s, cx| s.answered(n, i, p.display().to_string(), cx)).ok();
                }
            }).detach();
            return;
        }
        let (folder, many) = (f.ask == Ask::Folder, f.ask == Ask::Files);
        let rx = cx.prompt_for_paths(PathPromptOptions { files: !folder, directories: folder, multiple: many, prompt: Some("Choose".into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(all))) = rx.await {
                if let Some(p) = all.first() {
                    crate::save::used(p);
                }
                let all = all.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n");
                this.update(cx, |s, cx| s.answered(n, i, all, cx)).ok();
            }
        }).detach();
    }

    /// Puts the example in the boxes and runs it.
    pub fn try_example(&mut self, cx: &mut Context<Self>) {
        let Some(n) = self.on else { return };
        // It would write over what is typed here, and then not run.
        if self.going.as_ref().is_some_and(|g| g.0 != n) {
            return;
        }
        match lay_out(&self.jobs[n]) {
            Ok((dir, answers)) => {
                for (i, a) in answers.iter().enumerate() {
                    self.set(i, a, cx);
                }
                if let Some(s) = &mut self.sheets[n] {
                    s.example = Some((dir, answers));
                }
                self.start(cx);
            }
            Err(e) => {
                self.note = Some((e, None));
                cx.notify();
            }
        }
    }

    pub fn start(&mut self, cx: &mut Context<Self>) {
        let Some(n) = self.on else { return };
        if self.going.is_some() {
            return;
        }
        let job = &self.jobs[n];
        let Some(s) = &mut self.sheets[n] else { return };
        (s.result, s.chart, s.wrong) = (None, None, None);
        // The chart goes to a file for temporary files, and is shown from there.
        let mut answers = s.answers.clone();
        let mut chart = None;
        if let Some(i) = job.fields.iter().position(|f| f.ask == Ask::Chart) {
            let to = std::env::temp_dir().join(format!("quarter-chart-{}-{}-{}.svg", job.id, std::process::id(), EXAMPLES.fetch_add(1, Ordering::Relaxed)));
            answers[i] = to.display().to_string();
            chart = Some(to);
        }
        let words = match words(job, &answers) {
            Ok(w) => w,
            Err(e) => {
                s.wrong = Some(e);
                return cx.notify();
            }
        };
        let stop = Arc::new(AtomicBool::new(false));
        self.going = Some((n, stop.clone()));
        self.note = None;
        let (fields, asked) = (job.fields, s.answers.clone());
        let (run, given, mine) = (self.run.clone(), words.clone(), stop.clone());
        // The files are noted before the job reads them, and not on the thread of the window: a plan can name many.
        let work = cx.background_spawn(async move {
            let behind = Behind::of(fields, &asked);
            (behind, run(&given, &stop))
        });
        cx.spawn(async move |this, cx| {
            let (behind, said) = work.await;
            this.update(cx, |s, cx| {
                // An answer changed while it ran: this result is of the older answers.
                if !s.going.as_ref().is_some_and(|g| Arc::ptr_eq(&g.1, &mine)) {
                    return;
                }
                s.going = None;
                if let Some(sheet) = &mut s.sheets[n] {
                    // An answer that comes after its files changed is of the older files: it is not shown.
                    match (behind.since(), said) {
                        (Some(why), _) => sheet.wrong = Some(format!("{why} {RUN_AGAIN}")),
                        (None, Ok(said)) => {
                            sheet.chart = chart.filter(|f| f.is_file() && said.code.is_some_and(|c| c != 2));
                            sheet.result = Some((words, said));
                            sheet.behind = behind;
                        }
                        (None, Err(e)) => sheet.wrong = Some(e),
                    }
                }
                cx.notify();
            }).ok();
        }).detach();
        cx.notify();
    }

    /// Stops the job that runs. It ends with "stopped", and shows no result.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if let Some((_, stop)) = &self.going {
            stop.store(true, Ordering::Relaxed);
        }
        cx.notify();
    }

    /// Takes away each result whose files are not as they were when its job read them, and says why. True when the result of
    /// the job in front went.
    fn look_at_files(&mut self, cx: &mut Context<Self>) -> bool {
        let mut front = false;
        for (n, s) in self.sheets.iter_mut().enumerate() {
            let Some(s) = s.as_mut().filter(|s| s.result.is_some()) else { continue };
            let Some(why) = s.behind.since() else { continue };
            (s.result, s.chart, s.wrong) = (None, None, Some(format!("{why} {RUN_AGAIN}")));
            front |= self.on == Some(n);
            cx.notify();
        }
        front
    }

    /// The answer as a record: the command, the program and its version, the exit code, then every line.
    pub fn record(&self) -> Option<String> {
        let n = self.on?;
        let sheet = self.sheets[n].as_ref()?;
        let (words, said) = sheet.result.as_ref()?;
        let code = said.code.map_or("none".to_string(), |c| c.to_string());
        let example = made_up(self.jobs[n].fields, sheet).map_or(String::new(), |m| format!("{}\n", m.1));
        Some(format!("{}\n{} {}\nExit code {code}: {}\n{example}\n{}{}", typed(self.program, words), self.program, self.version, code_words(said.code), said.out, said.err))
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.look_at_files(cx) {
            self.note = Some(("Nothing was saved.".into(), None));
            return;
        }
        let (Some(n), Some(text)) = (self.on, self.record()) else { return };
        let behind = self.sheets[n].as_ref().map_or_else(Behind::default, |s| s.behind.clone());
        let rx = cx.prompt_for_new_path(&crate::save::dir(None), Some(&format!("{}.txt", self.jobs[n].id)));
        self.write(rx, "txt", text.into_bytes(), behind, cx);
    }

    fn save_chart(&mut self, cx: &mut Context<Self>) {
        if self.look_at_files(cx) {
            self.note = Some(("Nothing was saved.".into(), None));
            return;
        }
        let Some(n) = self.on else { return };
        let behind = self.sheets[n].as_ref().map_or_else(Behind::default, |s| s.behind.clone());
        let Some(bytes) = self.sheets[n].as_ref().and_then(|s| s.chart.as_ref()).and_then(|f| std::fs::read(f).ok()) else {
            self.note = Some(("The chart is not there any more. Run the job again.".into(), None));
            return cx.notify();
        };
        let rx = cx.prompt_for_new_path(&crate::save::dir(None), Some(&format!("{}.svg", self.jobs[n].id)));
        self.write(rx, "svg", bytes, behind, cx);
    }

    fn write<E: 'static>(&mut self, rx: impl Future<Output = Result<Result<Option<PathBuf>, E>, impl Sized + 'static>> + 'static, end: &'static str, bytes: Vec<u8>, behind: Behind, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(p))) = rx.await {
                // The dialog may have stood open for long: one more look before anything is written.
                if let Some(why) = behind.since() {
                    this.update(cx, |s, cx| {
                        s.look_at_files(cx);
                        s.note = Some((format!("Not saved. {why}"), None));
                        cx.notify();
                    }).ok();
                    return;
                }
                let p = crate::save::with_extension(p, end);
                let done = quarter_versions::whole(&p, bytes);
                this.update(cx, |s, cx| {
                    s.note = Some(match done {
                        Ok(_) => {
                            // What the page wrote itself is no change of a job's files.
                            s.sheets.iter_mut().flatten().for_each(|sheet| sheet.behind.wrote(&p));
                            crate::save::used(&p);
                            (format!("Saved {}", p.display()), Some(p))
                        }
                        Err(e) => (format!("{} was not saved: {e}.", p.display()), None),
                    });
                    cx.notify();
                }).ok();
            }
        }).detach();
    }

    // ---------- drawing

    fn list(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let want = self.find.read(cx).text().trim().to_lowercase();
        let shown = |j: &Job| want.split_whitespace().all(|w| format!("{} {} {} {}", j.title, j.group, j.about, j.command.join(" ")).to_lowercase().contains(w));
        let mut rows: Vec<AnyElement> = vec![];
        let mut group = "";
        for (n, j) in self.jobs.iter().enumerate().filter(|(_, j)| shown(j)) {
            if j.group != group {
                group = j.group;
                rows.push(div().px(px(scale::S2)).pt(px(scale::S3)).pb(px(scale::S1)).child(small_title(t, group)).into_any_element());
            }
            let (on, id, hover) = (self.on == Some(n), j.id, c(t.surface_hover));
            rows.push(crate::look::reach(t, div().id(SharedString::from(format!("job {id}")))).debug_selector(|| format!("job {id}")).role(Role::Button).aria_label(j.title).flex().flex_none().items_center().min_h(px(scale::FORM_ROW)).px(px(scale::S2)).py(px(scale::S1)).rounded(px(8.)).cursor_pointer()
                .when(on, |d| d.bg(c(t.accent_soft)).text_color(c(t.accent_ink)))
                .when(!on, |d| d.hover(move |h| h.bg(hover)))
                .child(div().flex_1().min_w_0().child(j.title))
                .on_click(cx.listener(move |s, _, _, cx| s.open(id, cx))).into_any_element());
        }
        if rows.is_empty() {
            rows.push(div().px(px(scale::S2)).pt(px(scale::S3)).text_color(c(t.ink_2)).child("No job has these words.").into_any_element());
        }
        div().flex().flex_col().flex_none().w(px(260.)).min_h_0().gap(px(scale::S2)).p(px(scale::S3))
            .child(div().flex().flex_none().child(field(t, self.find.clone(), "", false)))
            .child(div().id("jobs").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().children(rows))
    }

    fn answer_box(&self, i: usize, f: &Field, s: &Sheet, cx: &Context<Self>) -> AnyElement {
        let t = &self.theme;
        let answer = &s.answers[i];
        let several = f.ask == Ask::Columns;
        match f.ask {
            Ask::Text | Ask::Column | Ask::Columns => {
                let picked: Vec<&str> = answer.split(',').map(str::trim).collect();
                let names = s.columns.iter().take(if f.ask == Ask::Text { 0 } else { 24 }).enumerate().map(|(k, name)| {
                    let (name, on) = (name.clone(), picked.iter().any(|p| p.eq_ignore_ascii_case(name)));
                    chip(t, SharedString::from(format!("column {i} {k}")), name.clone(), on).on_click(cx.listener(move |s, _, _, cx| s.pick_column(i, &name, several, cx)))
                });
                div().flex().flex_col().flex_1().min_w_0().gap(px(scale::S1))
                    .child(div().flex().flex_none().child(field(t, s.boxes[i].clone().map_or_else(|| div().into_any_element(), |b| b.into_any_element()), "", false)))
                    .when(!s.columns.is_empty() && f.ask != Ask::Text, |d| d.child(div().flex().flex_wrap().gap(px(scale::S1)).children(names)))
                    .into_any_element()
            }
            Ask::One(all) => div().flex().flex_wrap().flex_1().min_w_0().gap(px(scale::S1)).children(all.iter().enumerate().map(|(k, w)| {
                let on = answer == w;
                chip(t, SharedString::from(format!("one {i} {k}")), *w, on).on_click(cx.listener(move |s, _, _, cx| s.set(i, if on { "" } else { w }, cx)))
            })).into_any_element(),
            Ask::Switch => {
                let on = answer == "on";
                crate::look::reach(t, div().id(SharedString::from(format!("switch {i}")))).debug_selector(|| format!("switch {i}")).role(Role::CheckBox).aria_label(f.label).aria_selected(on).flex().items_center().gap(px(scale::S2)).cursor_pointer().child(check(t, on)).child(div().text_color(c(t.ink_2)).child(f.hint)).on_click(cx.listener(move |s, _, _, cx| s.set(i, if on { "" } else { "on" }, cx))).into_any_element()
            }
            Ask::Chart => div().text_color(c(t.ink_2)).child("Drawn under the result.").into_any_element(),
            Ask::File | Ask::Files | Ask::Folder | Ask::New(_) => {
                let names: Vec<String> = answer.split('\n').filter(|a| !a.is_empty()).map(|a| Path::new(a).file_name().map_or(a.to_string(), |n| n.to_string_lossy().into_owned())).collect();
                let words = match f.ask { Ask::New(_) => "Save as…", Ask::Folder => "Choose a folder…", Ask::Files => "Choose files…", _ => "Choose a file…" };
                div().flex().flex_1().min_w_0().items_center().gap(px(scale::S2))
                    .child(button(t, SharedString::from(format!("choose {i}")), words, Some("folder-open"), Kind::Quiet, cx.listener(move |s, _, _, cx| s.choose(i, cx))))
                    .child(div().id(SharedString::from(format!("named {i}"))).flex_1().min_w_0().truncate().text_color(c(if names.is_empty() { t.ink_3 } else { t.ink })).child(if names.is_empty() { f.hint.to_string() } else { names.join(", ") }))
                    .when(!names.is_empty() && !f.must, |d| d.child(button(t, SharedString::from(format!("clear {i}")), "Clear", None, Kind::Quiet, cx.listener(move |s, _, _, cx| s.set(i, "", cx)))))
                    .into_any_element()
            }
        }
    }

    fn pick_column(&mut self, i: usize, name: &str, several: bool, cx: &mut Context<Self>) {
        let Some(s) = self.on.and_then(|n| self.sheets[n].as_ref()) else { return };
        let mut now: Vec<String> = s.answers[i].split(',').map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect();
        if let Some(at) = now.iter().position(|w| w.eq_ignore_ascii_case(name)) {
            now.remove(at);
        } else {
            if !several {
                now.clear();
            }
            now.push(name.to_string());
        }
        self.set(i, &now.join(","), cx);
    }

    fn line(&self, i: usize, text: &str) -> Stateful<Div> {
        let t = &self.theme;
        let paint = match tone(text) {
            Tone::Good => Some((t.added_ink, t.added_bg)),
            Tone::Bad => Some((t.removed_ink, t.removed_bg)),
            Tone::Open => Some((t.changed_ink, t.changed_bg)),
            Tone::Plain => None,
        };
        div().id(SharedString::from(format!("line {i}"))).role(Role::ListItem).aria_label(SharedString::from(text.to_string())).flex_none().px(px(scale::S2)).min_h(px(18.)).rounded(px(6.))
            .when_some(paint, |d, (ink, bg)| d.text_color(c(ink)).bg(c(bg)))
            .child(text.to_string())
    }

    fn result(&self, s: &Sheet, cx: &Context<Self>) -> Option<Div> {
        let t = &self.theme;
        let (words, said) = s.result.as_ref()?;
        let text = format!("{}{}", said.err, said.out);
        let lines: Vec<&str> = text.lines().collect();
        let (glyph, ink) = match said.code {
            Some(0) => ("circle-check", t.ink_2),
            Some(1 | 3) => ("circle-x", t.removed_ink),
            _ => ("alert", t.changed_ink),
        };
        let command = typed(self.program, words);
        let copy = command.clone();
        Some(div().flex().flex_col().flex_none().gap(px(scale::S3)).pt(px(scale::S2))
            .child(div().flex().flex_none().items_center().gap(px(scale::S2))
                .child(icon(glyph, 16., c(ink)))
                .child(div().id("ended").role(Role::Label).aria_label(code_words(said.code)).flex_1().min_w_0().font_weight(FontWeight::SEMIBOLD).child(code_words(said.code)))
                .child(button(t, "copy-result", "Copy", None, Kind::Quiet, cx.listener(|s, _, _, cx| {
                    if s.look_at_files(cx) {
                        s.note = Some(("Nothing was copied.".into(), None));
                    } else if let Some(r) = s.record() {
                        cx.write_to_clipboard(ClipboardItem::new_string(r));
                        s.note = Some(("Copied.".into(), None));
                    }
                    cx.notify();
                })))
                .child(button(t, "save-result", "Save result…", None, Kind::Quiet, cx.listener(|s, _, _, cx| s.save(cx)))))
            .when_some(s.chart.clone(), |d, f| d
                .child(div().flex_none().p(px(scale::S2)).rounded(px(12.)).bg(crate::palette::paper()).max_w(px(860.)).child(img(f).w_full().object_fit(ObjectFit::Contain)))
                .child(div().flex().child(button(t, "save-chart", "Save the chart…", None, Kind::Quiet, cx.listener(|s, _, _, cx| s.save_chart(cx))))))
            .child(div().flex().flex_col().flex_none().p(px(scale::S2)).rounded(px(12.)).bg(c(t.surface_sunken)).font_family(t.font_mono).text_size(px(scale::LABEL))
                .children(lines.iter().take(DRAWN).enumerate().map(|(i, l)| self.line(i, l)))
                .when(lines.len() > DRAWN, |d| d.child(div().px(px(scale::S2)).pt(px(scale::S2)).child(format!("{} more lines. Save the result to read them.", lines.len() - DRAWN))))
                .when(lines.is_empty(), |d| d.child("It printed nothing.")))
            .child(div().flex().flex_none().items_start().gap(px(scale::S2)).text_size(px(scale::LABEL)).text_color(c(t.ink_2))
                .child(div().flex_1().min_w_0().child(format!("The same on the command line: {command}")))
                .child(button(t, "copy-command", "Copy the command", None, Kind::Quiet, move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))))))
    }

    fn sheet(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let Some((job, s)) = self.on.and_then(|n| Some((&self.jobs[n], self.sheets[n].as_ref()?))) else {
            return div().flex().flex_col().flex_1().min_w_0().p(px(scale::S5)).gap(px(scale::S2)).child(page_title(t, "Jobs")).child(div().text_color(c(t.ink_2)).child("Choose a job at the left. Each has an example with made-up numbers that you can run at once."));
        };
        let going = self.going.as_ref().is_some_and(|g| Some(g.0) == self.on);
        // One job runs at a time. The page of any other says which one, and can stop it.
        let other = self.going.as_ref().filter(|g| Some(g.0) != self.on).map(|g| self.jobs[g.0].title);
        let form = job.fields.iter().enumerate().map(|(i, f)| {
            div().flex().flex_none().items_start().gap(px(scale::S3))
                .child(div().flex_none().w(px(190.)).pt(px(6.)).child(f.label).when(!f.must && !matches!(f.ask, Ask::Switch | Ask::Chart), |d| d.child(div().text_size(px(scale::NOTE)).text_color(c(t.ink_3)).child("if you have one"))))
                .child(div().flex().flex_1().min_w_0().min_h(px(32.)).items_center().child(self.answer_box(i, f, s, cx)))
        });
        let inside = div().flex().flex_col().flex_none().max_w(px(960.)).p(px(scale::S5)).gap(px(scale::S3))
            .child(page_title(t, job.title))
            .child(div().text_color(c(t.ink_2)).child(job.about))
            .children(form)
            .when_some(other, |d, title| d.child(div().flex().flex_none().flex_wrap().items_center().gap(px(scale::S2)).pt(px(scale::S2))
                .child(div().text_color(c(t.ink_2)).child(format!("\"{title}\" is still running. Stop it, or wait for it to end, and then run this one.")))
                .child(div().debug_selector(|| "stop-other".into()).child(button(t, "stop-other", "Stop it", None, Kind::Danger, cx.listener(|s, _, _, cx| s.stop(cx)))))))
            .when(other.is_none(), |d| d.child(div().flex().flex_none().gap(px(scale::S2)).pt(px(scale::S2))
                .child(if going { button(t, "stop", "Stop", None, Kind::Danger, cx.listener(|s, _, _, cx| s.stop(cx))) } else { button(t, "run", "Run", None, Kind::Primary, cx.listener(|s, _, _, cx| s.start(cx))) })
                .when(!going, |d| d.child(button(t, "example", "Run the example", None, Kind::Quiet, cx.listener(|s, _, _, cx| s.try_example(cx)))))))
            .when_some(made_up(job.fields, s), |d, m| d.child(div().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(m.0)))
            .when(going, |d| d.child(div().text_color(c(t.ink_2)).child("Working…")))
            .when_some(s.wrong.clone(), |d, w| d.child(div().id("wrong").role(Role::Alert).aria_label(SharedString::from(w.clone())).flex().items_start().gap(px(scale::S2)).p(px(scale::S3)).rounded(px(12.)).bg(c(t.changed_bg)).child(icon("alert", 16., c(t.changed_ink))).child(div().flex_1().min_w_0().child(w))))
            .when_some(self.note.clone(), |d, (w, file)| d.child(div().id("note").role(Role::Alert).aria_label(SharedString::from(w.clone())).flex().items_center().gap(px(scale::S2)).child(div().flex_1().min_w_0().child(w)).when_some(file, |d, f| d.child(button(t, "open-saved", "Open", None, Kind::Quiet, move |_, _, cx| cx.open_with_system(&f))))))
            .children(self.result(s, cx));
        // A column around the page that scrolls, or it would grow as high as its text.
        div().flex().flex_col().flex_1().min_w_0().min_h_0().child(div().id("sheet").debug_selector(|| "sheet".into()).flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().child(inside))
    }
}

impl Render for Jobs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let line = c(self.theme.line);
        div().flex().size_full().min_h_0().child(self.list(cx)).child(div().flex_none().w(px(scale::LINE)).bg(line)).child(self.sheet(cx))
    }
}

/// Runs the example of every job through `run`, and gives a line for each that does not say what it should. For the tests of
/// the apps: a job whose box, option or example is wrong does not get in.
pub fn examples_that_fail(jobs: &[Job], run: impl Fn(&[String]) -> Said) -> Vec<String> {
    let mut bad = vec![];
    let mut ids = std::collections::BTreeSet::new();
    for j in jobs {
        if !ids.insert(j.id) {
            bad.push(format!("{}: the id stands twice", j.id));
        }
        if j.fields.len() != j.example.values.len() {
            bad.push(format!("{}: {} boxes and {} values", j.id, j.fields.len(), j.example.values.len()));
            continue;
        }
        let got = lay_out(j).and_then(|(dir, mut answers)| {
            for (f, a) in j.fields.iter().zip(&mut answers) {
                if f.ask == Ask::Chart {
                    *a = dir.join("chart.svg").display().to_string();
                }
                if let Ask::One(all) = f.ask {
                    if !a.is_empty() && !all.contains(&a.as_str()) {
                        return Err(format!("\"{a}\" is none of the words of {}", f.label));
                    }
                }
            }
            let said = run(&words(j, &answers)?);
            for (f, a) in j.fields.iter().zip(&answers) {
                if matches!(f.ask, Ask::New(_) | Ask::Chart) && !a.is_empty() && !Path::new(a).is_file() {
                    return Err(format!("{} was not written; {}{}", f.label, said.err, said.out));
                }
            }
            let _ = std::fs::remove_dir_all(&dir);
            Ok(said)
        });
        let (code, phrase) = j.example.gives;
        match got {
            Ok(s) if s.code == Some(code) && !phrase.is_empty() && format!("{}{}", s.out, s.err).contains(phrase) => {}
            Ok(s) => bad.push(format!("{}: exit {:?}, wanted {code} with \"{phrase}\"\n{}{}", j.id, s.code, s.err, s.out)),
            Err(e) => bad.push(format!("{}: {e}", j.id)),
        }
    }
    bad
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    const JOBS: &[Job] = &[
        Job {
            id: "loss",
            group: "Antennas",
            title: "Return loss over a band",
            about: "Holds a measured file against a limit.",
            command: &["antenna"],
            fields: &[
                Field::must("Measured file", Ask::File, Goes::Place, "a .s1p file"),
                Field::must("Least return loss", Ask::Text, Goes::Cell("return loss >= {}"), "10 dB"),
                Field::may("Other limits", Ask::Text, Goes::Cell("{}"), "vswr <= 2, band 1 .. 2 GHz"),
                Field::may("As numbers", Ask::Switch, Goes::After("--json"), "for another program"),
            ],
            example: Example { files: &[("a.s1p", "x\n")], values: &["@a.s1p", "10 dB", "", ""], gives: (3, "FAIL") },
        },
        Job {
            id: "stack",
            group: "Tables",
            title: "Stack tables",
            about: "One below the other.",
            command: &["stack"],
            fields: &[
                Field::must("Tables", Ask::Files, Goes::Place, ""),
                Field::must("Columns", Ask::Columns, Goes::After("--by"), ""),
                Field::may("Renamed", Ask::Text, Goes::Each("--rename"), "A=B; C=D"),
                Field::must("New table", Ask::New("csv"), Goes::After("--to"), ""),
            ],
            example: Example { files: &[("a.csv", "x,y\n1,2\n"), ("b.csv", "x,y\n3,4\n")], values: &["@a.csv;@b.csv", "x", "", "@new.csv"], gives: (0, "ok") },
        },
    ];

    fn given(a: &[&str]) -> Vec<String> {
        a.iter().map(|w| w.to_string()).collect()
    }

    #[test]
    fn the_answers_become_the_words_of_the_command() {
        assert_eq!(words(&JOBS[0], &given(&["/d/my file.s1p", " 10 dB ", "vswr <= 2, band 1 .. 2 GHz", "on"])).unwrap(), given(&["antenna", "/d/my file.s1p", "--json", "return loss >= 10 dB, vswr <= 2, band 1 .. 2 GHz"]));
        assert_eq!(words(&JOBS[1], &given(&["/a.csv\n/b.csv", "x, y", "A=B; C=D", "/n.csv"])).unwrap(), given(&["stack", "/a.csv", "/b.csv", "--by", "x, y", "--rename", "A=B", "--rename", "C=D", "--to", "/n.csv"]));
        assert_eq!(typed("wave", &given(&["antenna", "/d/my file.s1p"])), "wave antenna \"/d/my file.s1p\"");
    }

    /// Nothing is guessed: what is missing is named, a decimal comma would cut the number, and an answer is never an option.
    #[test]
    fn an_answer_that_cannot_be_used_is_said_and_nothing_runs() {
        assert!(words(&JOBS[0], &given(&["", "10 dB", "", ""])).unwrap_err().contains("Measured file is needed"));
        assert!(words(&JOBS[0], &given(&["/a", "10,5 dB", "", ""])).unwrap_err().contains("a point and not a comma"));
        assert!(words(&JOBS[0], &given(&["--help", "10 dB", "", ""])).unwrap_err().contains("two dashes"));
    }

    #[test]
    fn a_line_has_the_colour_of_the_word_it_begins_with() {
        for (l, want) in [("PASS gain: 9", Tone::Good), ("  FAIL: x", Tone::Bad), ("Not checked: y", Tone::Open), ("[not checked] z", Tone::Open), ("[fail] z", Tone::Bad), ("PASSIVE part", Tone::Plain), ("no FAIL here", Tone::Plain), ("", Tone::Plain)] {
            assert_eq!(tone(l), want, "{l}");
        }
        assert!(!code_words(Some(0)).contains("PASS") && code_words(None).contains("no result") && code_words(Some(101)).contains("Do not use"));
    }

    type Asked = Arc<Mutex<Vec<Vec<String>>>>;

    fn page(said: Said, wait: bool, cx: &mut gpui::TestAppContext) -> (Entity<Jobs>, Asked, &mut gpui::VisualTestContext) {
        let asked: Asked = Arc::default();
        let kept = asked.clone();
        cx.update(|cx| crate::settings::init("Jobs", &[], cx));
        let (j, cx) = cx.add_window_view(|window, cx| {
            let run: Run = Arc::new(move |w, stop| {
                kept.lock().unwrap().push(w.to_vec());
                if wait && !stop.load(Ordering::Relaxed) {
                    return Ok(Said { code: None, ..Said::default() });
                }
                Ok(said.clone())
            });
            let names: Columns = |p| std::fs::read_to_string(p).map(|t| t.lines().next().unwrap_or_default().split(',').map(str::to_string).collect()).map_err(|e| e.to_string());
            Jobs::new("wave", "1.0", JOBS, run, Some(names), crate::theme_for(window, cx), cx)
        });
        (j, asked, cx)
    }

    fn press(what: &'static str, cx: &mut gpui::VisualTestContext) {
        let b = cx.debug_bounds(what).unwrap_or_else(|| panic!("{what} is not drawn"));
        cx.simulate_click(b.center(), gpui::Modifiers::default());
        cx.run_until_parked();
    }

    /// A person chooses a job by a click and runs its example: the command gets the file and the limit, and the answer stands
    /// there with its exit code. One changed answer takes the result away.
    #[gpui::test]
    fn a_job_is_chosen_run_and_its_result_goes_when_an_answer_changes(cx: &mut gpui::TestAppContext) {
        let (j, asked, cx) = page(Said { out: "FAIL return loss: 8 dB\n".into(), err: String::new(), code: Some(3) }, false, cx);
        press("job loss", cx);
        j.update(cx, |j, cx| j.try_example(cx));
        cx.run_until_parked();
        let got = asked.lock().unwrap()[0].clone();
        assert!(got[0] == "antenna" && got[1].ends_with("a.s1p") && Path::new(&got[1]).is_file() && got[2] == "return loss >= 10 dB", "{got:?}");
        let record = j.read_with(cx, |j, _| j.record()).expect("a result");
        assert!(record.contains("Exit code 3") && record.contains("FAIL return loss: 8 dB") && record.contains("made up") && record.starts_with("wave antenna"), "{record}");
        press("switch 3", cx);
        assert!(j.read_with(cx, |j, _| j.record()).is_none(), "the result was of other answers");
    }

    /// The files of the example are still read after a number was changed, so the record still says that they are made up.
    #[gpui::test]
    fn a_changed_number_does_not_hide_that_the_files_are_made_up(cx: &mut gpui::TestAppContext) {
        let (j, _, cx) = page(Said { out: "PASS return loss: 12 dB\n".into(), err: String::new(), code: Some(0) }, false, cx);
        press("job loss", cx);
        j.update(cx, |j, cx| j.try_example(cx));
        cx.run_until_parked();
        let run = |j: &Entity<Jobs>, i: usize, to: &str, cx: &mut gpui::VisualTestContext| {
            j.update(cx, |j, cx| {
                j.set(i, to, cx);
                j.start(cx);
            });
            cx.run_until_parked();
            j.read_with(cx, |j, _| j.record()).expect("a result")
        };
        let record = run(&j, 1, "12 dB", cx);
        assert!(record.contains("made up"), "{record}");
        // A file of one's own, and the limit that was typed: nothing of the example is left.
        let record = run(&j, 0, "/nowhere/mine.s1p", cx);
        assert!(!record.contains("made up"), "{record}");
        // The example again, then one's own file under the limit of the example.
        j.update(cx, |j, cx| j.try_example(cx));
        cx.run_until_parked();
        let record = run(&j, 0, "/nowhere/mine.s1p", cx);
        assert!(record.contains("Some numbers are still those of the example"), "{record}");
    }

    /// What is missing is said on the page and the program is not started.
    #[gpui::test]
    fn a_job_without_its_file_does_not_start(cx: &mut gpui::TestAppContext) {
        let (j, asked, cx) = page(Said::default(), false, cx);
        press("job loss", cx);
        j.update(cx, |j, cx| j.start(cx));
        cx.run_until_parked();
        assert!(asked.lock().unwrap().is_empty());
        assert_eq!(j.read_with(cx, |j, _| j.sheets[0].as_ref().unwrap().wrong.clone()).as_deref(), Some("Measured file is needed."));
    }

    /// The file dialog answers with two files, their columns are offered, and a click on a name puts it in the box.
    #[gpui::test]
    fn the_columns_of_the_chosen_file_are_offered(cx: &mut gpui::TestAppContext) {
        let (j, _, cx) = page(Said::default(), false, cx);
        press("job stack", cx);
        let (dir, _) = lay_out(&JOBS[1]).unwrap();
        j.update(cx, |j, cx| j.choose(0, cx));
        assert!(cx.did_prompt_for_paths());
        let files = vec![dir.join("a.csv"), dir.join("b.csv")];
        cx.simulate_path_prompt_response(move |_| Some(files));
        cx.run_until_parked();
        assert_eq!(j.read_with(cx, |j, _| j.sheets[1].as_ref().unwrap().columns.clone()), ["x", "y"]);
        j.update(cx, |j, cx| {
            j.pick_column(1, "y", true, cx);
            j.pick_column(1, "x", true, cx);
        });
        assert_eq!(j.read_with(cx, |j, _| j.sheets[1].as_ref().unwrap().answers[1].clone()), "y,x");
        j.update(cx, |j, cx| j.pick_column(1, "y", true, cx));
        assert_eq!(j.read_with(cx, |j, _| j.sheets[1].as_ref().unwrap().answers[1].clone()), "x");
    }

    /// The dialog for a new file starts in the folder of the first of several chosen files in one box, and not where the last file was used.
    #[gpui::test]
    fn a_new_file_starts_beside_the_first_of_several_files(cx: &mut gpui::TestAppContext) {
        let (j, _, cx) = page(Said::default(), false, cx);
        let ((first, _), (second, _)) = (lay_out(&JOBS[1]).unwrap(), lay_out(&JOBS[1]).unwrap());
        let two = format!("{}\n{}", first.join("a.csv").display(), second.join("b.csv").display());
        j.update(cx, |j, cx| {
            j.open("stack", cx);
            j.set(0, &two, cx);
            j.choose(3, cx);
        });
        let mut at = None;
        cx.simulate_new_path_selection(|folder| {
            at = Some(folder.to_path_buf());
            None
        });
        cx.run_until_parked();
        assert_eq!(at, Some(first.clone()));
        [first, second].iter().for_each(|d| std::fs::remove_dir_all(d).unwrap());
    }

    /// One job runs at a time. Another job's page says which one, has its Stop button, and leaves its own boxes alone.
    #[gpui::test]
    fn another_job_says_which_one_is_running_and_can_stop_it(cx: &mut gpui::TestAppContext) {
        let (j, asked, cx) = page(Said::default(), false, cx);
        let stop = Arc::new(AtomicBool::new(false));
        j.update(cx, |j, cx| {
            j.open("loss", cx);
            // It runs for as long as the test wants.
            j.going = Some((0, stop.clone()));
            j.open("stack", cx);
            j.set(2, "A=B", cx);
            j.try_example(cx);
        });
        cx.run_until_parked();
        assert_eq!(j.read_with(cx, |j, _| j.sheets[1].as_ref().unwrap().answers.clone()), ["", "", "A=B", ""], "the typed answers stay");
        assert!(asked.lock().unwrap().is_empty());
        press("stop-other", cx);
        assert!(stop.load(Ordering::Relaxed), "the running job was not told to stop");
    }

    /// The page of a long answer is no higher than the window, so its end can be reached (Pilot had a page that could not scroll).
    #[gpui::test]
    fn a_long_answer_scrolls_inside_the_window(cx: &mut gpui::TestAppContext) {
        let (j, _, cx) = page(Said { out: "a line\n".repeat(2000), err: String::new(), code: Some(0) }, false, cx);
        press("job loss", cx);
        j.update(cx, |j, cx| j.try_example(cx));
        cx.run_until_parked();
        let window = cx.update(|w, _| w.viewport_size().height);
        let sheet = cx.debug_bounds("sheet").expect("the page");
        assert!(sheet.size.height <= window, "{:?} in {window:?}", sheet.size.height);
    }

    /// The next look of the clock.
    fn tick(cx: &mut gpui::VisualTestContext) {
        cx.executor().advance_clock(inputs::EVERY);
        cx.run_until_parked();
    }

    /// The loss job's example, run, with its PASS on the page, and the file that it read.
    fn a_pass(cx: &mut gpui::TestAppContext) -> (Entity<Jobs>, PathBuf, &mut gpui::VisualTestContext) {
        let (j, _, cx) = page(Said { out: "PASS return loss: 12 dB\n".into(), err: String::new(), code: Some(0) }, false, cx);
        press("job loss", cx);
        j.update(cx, |j, cx| j.try_example(cx));
        cx.run_until_parked();
        let file = j.read_with(cx, |j, _| PathBuf::from(&j.sheets[0].as_ref().unwrap().answers[0]));
        assert!(j.read_with(cx, |j, _| j.record()).is_some_and(|r| r.contains("PASS")));
        (j, file, cx)
    }

    fn why(j: &Entity<Jobs>, cx: &mut gpui::VisualTestContext) -> String {
        j.read_with(cx, |j, _| j.sheets[0].as_ref().and_then(|s| s.wrong.clone())).unwrap_or_default()
    }

    /// Another program saves the measured file: the PASS of the file of before does not stay on the page.
    #[gpui::test]
    fn a_result_goes_when_a_file_of_it_changes(cx: &mut gpui::TestAppContext) {
        let (j, file, cx) = a_pass(cx);
        tick(cx);
        assert!(j.read_with(cx, |j, _| j.record()).is_some(), "nothing changed");
        std::fs::write(&file, "another curve\n").unwrap();
        tick(cx);
        assert!(j.read_with(cx, |j, _| j.record()).is_none());
        assert_eq!(why(&j, cx), format!("a.s1p changed on disk. {RUN_AGAIN}"));
    }

    /// The file is saved again while the job runs: what the job says is of the file of before and is not shown.
    #[gpui::test]
    fn an_answer_that_comes_after_its_file_changed_is_not_shown(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| crate::settings::init("Jobs", &[], cx));
        let (j, cx) = cx.add_window_view(|window, cx| {
            let run: Run = Arc::new(|w, _| {
                std::fs::write(&w[1], "saved again while it ran\n").unwrap();
                Ok(Said { out: "PASS return loss: 12 dB\n".into(), err: String::new(), code: Some(0) })
            });
            Jobs::new("wave", "1.0", JOBS, run, None, crate::theme_for(window, cx), cx)
        });
        press("job loss", cx);
        j.update(cx, |j, cx| j.try_example(cx));
        cx.run_until_parked();
        assert!(j.read_with(cx, |j, _| j.record()).is_none());
        assert_eq!(why(&j, cx), format!("a.s1p changed on disk. {RUN_AGAIN}"));
    }

    /// The record is saved when the files are as they were, and not when one changed while the save dialog stood open.
    #[gpui::test]
    fn no_record_is_saved_of_files_that_changed_while_the_dialog_stood_open(cx: &mut gpui::TestAppContext) {
        let (j, file, cx) = a_pass(cx);
        let (good, late) = (file.with_file_name("good.txt"), file.with_file_name("late.txt"));
        let save = |to: PathBuf, change: bool, cx: &mut gpui::VisualTestContext| {
            j.update(cx, |j, cx| j.save(cx));
            if change {
                std::fs::write(&file, "another curve\n").unwrap();
            }
            cx.simulate_new_path_selection(move |_| Some(to));
            cx.run_until_parked();
        };
        save(good.clone(), false, cx);
        assert!(std::fs::read_to_string(&good).unwrap().contains("PASS"));
        save(late.clone(), true, cx);
        assert!(!late.exists());
        let note = j.read_with(cx, |j, _| j.note.clone()).map(|n| n.0).unwrap_or_default();
        assert_eq!(note, "Not saved. a.s1p changed on disk.");
        assert!(j.read_with(cx, |j, _| j.record()).is_none());
    }

    /// The files of a folder, a file that another one names and what goes or comes are told. What the job writes, and what a
    /// system puts into a folder, are not.
    #[test]
    fn what_a_result_rests_on_is_told_when_it_changes() {
        const FIELDS: &[Field] = &[
            Field::must("Plan", Ask::File, Goes::Place, ""),
            Field::may("Pictures", Ask::Folder, Goes::Place, ""),
            Field::may("Page", Ask::New("html"), Goes::After("--to"), ""),
        ];
        let dir = std::env::temp_dir().join(format!("quarter-behind-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let lot = dir.join("lot");
        std::fs::create_dir_all(&lot).unwrap();
        let put = |to: &str, text: &str| std::fs::write(dir.join(to), text).unwrap();
        put("plan.txt", "section Requirements: check my spec.csv\nmtf, >= 0.35, 1.5e3, missing.csv\n");
        put("spec.csv", "one");
        put("lot/1.png", "one");
        let answers: Vec<String> = [dir.join("plan.txt"), lot.clone(), lot.join("page.html")].iter().map(|p| p.display().to_string()).collect();
        let of = || Behind::of(FIELDS, &answers);
        let b = of();
        put("lot/page.html", "the page of the job");
        put("lot/.DS_Store", "x");
        assert_eq!(b.since(), None);
        put("spec.csv", "one and two");
        assert_eq!(b.since().as_deref(), Some("spec.csv changed on disk."));
        let b = of();
        put("lot/2.png", "two");
        assert_eq!(b.since().as_deref(), Some("2.png changed on disk."));
        let b = of();
        std::fs::remove_file(lot.join("1.png")).unwrap();
        assert_eq!(b.since().as_deref(), Some("1.png is no longer there."));
        // A result that the page saves into the folder is its own, also over a file that was there.
        let mut b = of();
        put("lot/record.txt", "the record");
        b.wrote(&lot.join("record.txt"));
        put("lot/2.png", "two, written over by the page");
        b.wrote(&lot.join("2.png"));
        assert_eq!(b.since(), None);
        let b = of();
        ["3.png", "4.png", "5.png", "6.png"].iter().for_each(|n| std::fs::write(lot.join(n), "x").unwrap());
        assert_eq!(b.since().as_deref(), Some("4 files of this job changed on disk."));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The plan of a report names a folder of pictures, and an inspection that names a curve: both are read by the job.
    #[test]
    fn a_folder_in_a_plan_and_a_file_in_a_named_file_count_too() {
        const FIELDS: &[Field] = &[Field::must("Plan", Ask::File, Goes::Place, "")];
        let dir = std::env::temp_dir().join(format!("quarter-behind-two-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        ["pictures", "12", "others"].iter().for_each(|d| std::fs::create_dir_all(dir.join(d)).unwrap());
        let put = |to: &str, text: &str| std::fs::write(dir.join(to), text).unwrap();
        put("plan.txt", "# mtf / field, ../ and ..\nsection Sharpness: edge pictures, regions r.csv\nsection Second: edge 12\nsection Drawing: iso drawing.txt inspection.csv\n");
        put("inspection.csv", "item,what,value\ncoating,curve,curve.csv\n");
        put("curve.csv", "one\nplan.txt,deep.csv\n");
        put("deep.csv", "one");
        ["pictures/1.png", "12/1.png", "others/1.png"].iter().for_each(|f| put(f, "one"));
        let answers = [dir.join("plan.txt").display().to_string()];
        for (file, says) in [("pictures/1.png", Some("1.png changed on disk.")), ("pictures/2.png", Some("2.png changed on disk.")), ("12/1.png", Some("1.png changed on disk.")), ("others/1.png", None), ("deep.csv", None), ("curve.csv", Some("curve.csv changed on disk."))] {
            let b = Behind::of(FIELDS, &answers);
            assert_eq!(b.since(), None);
            put(file, "one and two");
            assert_eq!(b.since().as_deref(), says, "{file}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// A stopped job has no result that could be read as one.
    #[gpui::test]
    fn a_stopped_job_says_that_there_is_no_result(cx: &mut gpui::TestAppContext) {
        let (j, _, cx) = page(Said { out: "PASS".into(), err: String::new(), code: Some(0) }, true, cx);
        press("job loss", cx);
        j.update(cx, |j, cx| j.try_example(cx));
        cx.run_until_parked();
        let r = j.read_with(cx, |j, _| j.record()).unwrap();
        assert!(r.contains("There is no result") && !r.contains("PASS"), "{r}");
    }

    /// The real runner: words, output, second output and exit code of a process, and Stop ends one that would go on.
    #[cfg(unix)]
    #[test]
    fn a_process_gives_its_words_and_its_code_and_can_be_stopped() {
        let sh = Path::new("/bin/sh");
        let s = program(sh, &["-c"], &given(&["echo out; echo err >&2; exit 5"]), &AtomicBool::new(false)).unwrap();
        assert_eq!(s, Said { out: "out\n".into(), err: "err\n".into(), code: Some(5) });
        let stop = Arc::new(AtomicBool::new(false));
        let later = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            later.store(true, Ordering::Relaxed);
        });
        let begun = std::time::Instant::now();
        let s = program(Path::new("/bin/sleep"), &[], &given(&["20"]), &stop).unwrap();
        assert!(s.code.is_none() && begun.elapsed() < Duration::from_secs(10));
        assert!(program(Path::new("/nowhere/at-all"), &[], &[], &AtomicBool::new(false)).is_err());
    }

    /// The check that every app runs over its own list finds a wrong exit code, a missing word and a file that was not written.
    #[test]
    fn an_example_that_does_not_say_what_it_should_is_found() {
        let said = |code, out: &str| Said { out: out.into(), err: String::new(), code: Some(code) };
        let bad = examples_that_fail(JOBS, |w| if w[0] == "antenna" { said(0, "FAIL") } else { said(0, "ok") });
        assert!(bad.len() == 2 && bad[0].starts_with("loss: exit Some(0)") && bad[1].contains("New table was not written"), "{bad:?}");
        let bad = examples_that_fail(&JOBS[..1], |_| said(3, "FAIL"));
        assert!(bad.is_empty(), "{bad:?}");
    }
}
