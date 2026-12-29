//! The files that a job of the page Jobs opened. The page itself looks at the files in the boxes and at what those name. A job can
//! read more: a file of limits that was typed in a box, a file that is named further on, a folder inside a folder. So the job says
//! what it opened, and its result goes when one of those is not as it was right before the job read it.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gpui::{App, AppContext as _, Context, Entity};
use quarter_kit::inputs::{self, Moved};
use quarter_kit::jobs::{Jobs, Run, program, typed};
use quarter_shell::theme::Theme;
use wavefront::opened::{self, Opened};

use crate::jobs::JOBS;
use crate::state::Wavefront;

/// As the page says it behind the name of a file that changed.
const RUN_AGAIN: &str = "Press Run for the answer of the files as they are now.";

/// A command that ran, and what it opened.
struct Ran {
    words: Vec<String>,
    opened: Opened,
    /// How many looks in a row found no job of the page with its result.
    missed: u8,
}

#[derive(Default)]
struct Held {
    ran: Vec<Ran>,
    /// Why the result of the job that starts next was taken away. That job does not run: it gives this reason.
    gone: Option<String>,
    /// The job in front at the last look.
    front: Option<usize>,
    /// Why the last job was closed.
    closed: Option<String>,
}

#[derive(Clone, Default)]
pub struct Behind(Arc<Mutex<Held>>);

/// This program as its command line. It says first what it opened.
pub fn own_program() -> Run {
    Arc::new(|words: &[String], stop: &AtomicBool| {
        let me = std::env::current_exe().map_err(|e| format!("The program was not found: {e}."))?;
        program(&me, &["--cli", opened::SAY], words, stop)
    })
}

/// What to say when the files are not as they were. None while they are.
fn moved(opened: &Opened) -> Option<String> {
    let mut all: Vec<(PathBuf, Moved)> = vec![];
    for (path, was) in opened {
        let path = PathBuf::from(path);
        let now = opened::stamp(&path);
        if now != *was {
            all.push((path, if now.is_none() { Moved::Gone } else { Moved::Changed }));
        }
    }
    match all.len() {
        0 => None,
        1..=3 => Some(inputs::say(&all)),
        n => Some(format!("{n} files of this job changed on disk.")),
    }
}

impl Behind {
    fn hold(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The page Jobs. When a person opens a job there, its files are looked at before it is drawn.
    pub fn page(&self, run: Run, theme: Theme, cx: &mut Context<Wavefront>) -> Entity<Jobs> {
        let run = self.watch(run);
        let jobs = cx.new(|cx| Jobs::new("wave", env!("CARGO_PKG_VERSION"), JOBS, run, None, theme, cx));
        cx.observe(&jobs, |s, jobs, cx| {
            let on = jobs.read(cx).on;
            if s.behind.hold().front != on {
                s.behind.look(&jobs, cx);
            }
        })
        .detach();
        jobs
    }

    /// Why the page shows no job, when [`Behind::look`] closed the one in front.
    pub fn closed(&self, on: Option<usize>) -> Option<String> {
        if on.is_some() {
            return None;
        }
        self.hold().closed.clone()
    }

    /// Runs the job with `run`, which says first what it opened, and keeps that.
    pub fn watch(&self, run: Run) -> Run {
        let mine = self.clone();
        Arc::new(move |words: &[String], stop: &AtomicBool| {
            let gone = mine.hold().gone.take();
            if let Some(why) = gone {
                return Err(why);
            }
            let mut said = run(words, stop)?;
            // A job that was stopped may have said nothing.
            let Some((first, rest)) = said.err.split_once('\n') else { return Ok(said) };
            let Ok(opened) = serde_json::from_str::<Opened>(first) else { return Ok(said) };
            said.err = rest.to_string();
            // A new revision is written into the history that was read.
            let writes = words.len() > 1 && words[0] == "history" && words[1] == "add";
            if opened.is_empty() || writes {
                return Ok(said);
            }
            if let Some(why) = moved(&opened) {
                return Err(format!("{why} {RUN_AGAIN}"));
            }
            let mut all = mine.hold();
            all.ran.retain(|r| r.words != words);
            all.ran.push(Ran { words: words.to_vec(), opened, missed: 0 });
            Ok(said)
        })
    }

    /// Takes a result away when something that its job opened is not as it was. The page has no way to say so from outside, so the job
    /// is started again and gives the reason in place of an answer. It does not start while another job runs. Until it can, it is not
    /// shown: the page closes it when it is in front.
    pub fn look(&self, jobs: &Entity<Jobs>, cx: &mut App) {
        let mut all = self.hold();
        if all.ran.is_empty() {
            return;
        }
        let mut ran = std::mem::take(&mut all.ran);
        jobs.update(cx, |j, cx| {
            let was = j.on;
            let mut front = was;
            let head_of = |r: &Ran| format!("{}\n", typed("wave", &r.words));
            // The job in front goes first: its answer is the one that is read and copied.
            let here = j.record().unwrap_or_default();
            ran.sort_by_key(|r| !here.starts_with(&head_of(r)));
            ran.retain_mut(|r| {
                let head = head_of(&*r);
                let shown = (0..JOBS.len()).any(|n| {
                    j.on = Some(n);
                    j.record().is_some_and(|t| t.starts_with(&head))
                });
                if !shown {
                    // The answer may still be on its way to the page. After ten looks it is gone.
                    r.missed += 1;
                    return r.missed < 10;
                }
                r.missed = 0;
                let Some(why) = moved(&r.opened) else { return true };
                // One at a time: the next one goes at the next look.
                if all.gone.is_none() {
                    all.gone = Some(format!("{why} {RUN_AGAIN}"));
                    j.start(cx);
                    if j.record().is_some() {
                        all.gone = None;
                    }
                }
                j.on = front;
                if j.record().is_some_and(|t| t.starts_with(&head)) {
                    let title = front.map_or("", |n| JOBS[n].title);
                    all.closed = Some(format!("{why} \"{title}\" is closed while another job runs, because its result is of the older files. Open it again when the other job has ended."));
                    front = None;
                }
                true
            });
            j.on = front;
            all.front = front;
            if front != was {
                cx.notify();
            }
        });
        all.ran = ran;
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use quarter_kit::jobs::{Ask, Job, Said, examples_that_fail, lay_out};

    use super::*;
    use crate::state::Page;

    /// The command line in this process. A test program has no `--cli`.
    fn here() -> Run {
        Arc::new(|words: &[String], _: &AtomicBool| {
            let o = opened::run_and_say(words);
            Ok(Said { out: o.stdout, err: o.stderr, code: Some(o.code.into()) })
        })
    }

    fn job(id: &str) -> &'static Job {
        JOBS.iter().find(|j| j.id == id).expect("the job")
    }

    /// Opens a job, fills its boxes and presses Run. It has not run yet when this comes back.
    fn start(j: &Entity<Jobs>, id: &str, answers: &[String], cx: &mut gpui::VisualTestContext) {
        j.update(cx, |j, cx| {
            j.open(id, cx);
            for (i, a) in answers.iter().enumerate() {
                j.set(i, a, cx);
            }
            j.start(cx);
        });
    }

    /// The window on its page Jobs, with a job that has these answers and has run.
    fn ran<'a>(id: &str, answers: &[String], cx: &'a mut gpui::TestAppContext) -> (Entity<Jobs>, &'a mut gpui::VisualTestContext) {
        cx.update(|cx| quarter_kit::settings::init("Wavefront", &[], cx));
        let (w, cx) = cx.add_window_view(|window, cx| Wavefront::new(vec![], window, cx));
        let j = w.update_in(cx, |w, _, cx| {
            w.jobs = w.behind.page(here(), w.theme.clone(), cx);
            w.page = Page::Jobs;
            w.jobs.clone()
        });
        start(&j, id, answers, cx);
        cx.run_until_parked();
        (j, cx)
    }

    /// The next look of the clock.
    fn tick(cx: &mut gpui::VisualTestContext) {
        cx.executor().advance_clock(inputs::EVERY);
        cx.run_until_parked();
    }

    fn record(j: &Entity<Jobs>, cx: &mut gpui::VisualTestContext) -> String {
        j.read_with(cx, |j, _| j.record()).unwrap_or_default()
    }

    /// The words of the page, from the tree that it offers to screen readers.
    fn page(cx: &mut gpui::VisualTestContext) -> String {
        cx.simulate_accessibility_activation();
        cx.run_until_parked();
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        cx.update(|w, _| w.debug_a11y_tree_json()).expect("an accessibility tree").to_string()
    }

    /// The limits stand in a text file that was typed in the box for limits, and another job is in front when they change. The PASS of
    /// the old limits goes, the page says why, and Run gives the new answer. By hand: the beam of the example is 120 deg wide.
    #[gpui::test]
    fn a_pass_goes_when_the_file_of_limits_changes(cx: &mut gpui::TestAppContext) {
        let (dir, mut answers) = lay_out(job("photometry")).unwrap();
        let limits = dir.join("limits.txt");
        std::fs::write(&limits, "beam angle >= 100 deg\n").unwrap();
        answers[1] = limits.display().to_string();
        let (j, cx) = ran("photometry", &answers, cx);
        for _ in 0..3 {
            tick(cx);
            assert!(record(&j, cx).contains("PASS beam angle"), "nothing changed");
        }
        j.update(cx, |j, cx| j.open("nyquist", cx));
        let front = j.read_with(cx, |j, _| j.on);
        std::fs::write(&limits, "beam angle >= 130.5 deg\n").unwrap();
        tick(cx);
        assert_eq!(j.read_with(cx, |j, _| j.on), front, "the person stays at the job in front");
        j.update(cx, |j, cx| j.open("photometry", cx));
        assert_eq!(record(&j, cx), "");
        let said = page(cx);
        assert!(said.contains(&format!("limits.txt changed on disk. {RUN_AGAIN}")), "{said}");
        j.update(cx, |j, cx| j.start(cx));
        cx.run_until_parked();
        assert!(record(&j, cx).contains("FAIL beam angle"), "{}", record(&j, cx));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Another job runs for long when the limits change, so the result cannot be taken away. The old PASS is not shown for all that time:
    /// its job is closed at once when it is opened, and the page says why. When the other job has ended the result goes.
    #[gpui::test]
    fn an_old_pass_is_not_shown_while_another_job_runs(cx: &mut gpui::TestAppContext) {
        let (dir, mut answers) = lay_out(job("photometry")).unwrap();
        let limits = dir.join("limits.txt");
        std::fs::write(&limits, "beam angle >= 100 deg\n").unwrap();
        answers[1] = limits.display().to_string();
        let (j, cx) = ran("photometry", &answers, cx);
        assert!(record(&j, cx).contains("PASS beam angle"));
        let (other, curve) = lay_out(job("nyquist")).unwrap();
        // Nothing runs in a test before it is parked: until then this job is going.
        start(&j, "nyquist", &curve, cx);
        std::fs::write(&limits, "beam angle >= 130.5 deg\n").unwrap();
        j.update(cx, |j, cx| j.open("photometry", cx));
        assert_eq!((j.read_with(cx, |j, _| j.on), record(&j, cx)), (None, String::new()));
        let said = page(cx);
        assert!(said.contains("limits.txt changed on disk.") && said.contains("is closed while another job runs"), "{said}");
        tick(cx);
        j.update(cx, |j, cx| j.open("photometry", cx));
        assert_eq!(record(&j, cx), "");
        j.update(cx, |j, cx| j.start(cx));
        cx.run_until_parked();
        assert!(record(&j, cx).contains("FAIL beam angle"), "{}", record(&j, cx));
        for d in [dir, other] {
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    /// The files of two results change. A press on the page, as on Copy, takes away the one in front before the press does anything, and
    /// does not wait for the clock.
    #[gpui::test]
    fn a_press_on_the_page_looks_at_the_files_first_and_the_job_in_front_goes_first(cx: &mut gpui::TestAppContext) {
        let (dir, mut answers) = lay_out(job("photometry")).unwrap();
        let limits = dir.join("limits.txt");
        std::fs::write(&limits, "beam angle >= 100 deg\n").unwrap();
        answers[1] = limits.display().to_string();
        let (j, cx) = ran("photometry", &answers, cx);
        let (other, pattern) = lay_out(job("pattern")).unwrap();
        start(&j, "pattern", &pattern, cx);
        cx.run_until_parked();
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        assert!(record(&j, cx).contains("PASS"));
        let front = j.read_with(cx, |j, _| j.on);
        std::fs::write(&limits, "beam angle >= 130.5 deg\n").unwrap();
        std::fs::write(&pattern[0], "angle_deg,gain_dbi\n0,1\n").unwrap();
        let at = cx.debug_bounds("sheet").expect("the page of the job is drawn").center();
        cx.simulate_mouse_down(at, gpui::MouseButton::Left, gpui::Modifiers::none());
        assert_eq!((j.read_with(cx, |j, _| j.on), record(&j, cx)), (front, String::new()));
        for d in [dir, other] {
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    /// A picture comes into a folder inside the folder of a lot. Until then every unit there had its line.
    #[gpui::test]
    fn the_result_of_a_lot_goes_when_a_picture_comes_into_a_folder_inside(cx: &mut gpui::TestAppContext) {
        let lot = job("sharpness-lot");
        let (dir, answers) = lay_out(lot).unwrap();
        let more = dir.join("more");
        std::fs::create_dir(&more).unwrap();
        let (j, cx) = ran(lot.id, &answers, cx);
        assert!(record(&j, cx).contains("unit SN0001"), "{}", record(&j, cx));
        // A text that is saved there is no picture.
        std::fs::write(more.join("notes.txt"), "bench 3\n").unwrap();
        tick(cx);
        assert!(record(&j, cx).contains("unit SN0001"));
        std::fs::write(more.join("SN0003.tif"), lot.example.files[0].1).unwrap();
        tick(cx);
        assert_eq!(record(&j, cx), "");
        assert!(page(cx).contains("more changed on disk."));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A job that writes a file, or reads a folder that it writes into, keeps its answer: what it wrote is no change of what it read.
    #[test]
    fn a_job_that_writes_a_file_keeps_its_answer() {
        let writes: Vec<Job> = JOBS.iter().filter(|j| j.fields.iter().any(|f| matches!(f.ask, Ask::New(_) | Ask::Chart))).copied().collect();
        let mine = Behind::default();
        let run = mine.watch(here());
        let bad = examples_that_fail(&writes, |words| run(words, &AtomicBool::new(false)).unwrap_or_else(|e| Said { err: e, ..Said::default() }));
        assert!(bad.is_empty(), "{}", bad.join("\n---\n"));
        let held = mine.hold();
        assert!(held.gone.is_none() && held.ran.iter().any(|r| r.words[0] == "pack") && !held.ran.iter().any(|r| r.words[1] == "add"));
        // A page that is saved among the pictures of a lot.
        let (dir, mut answers) = lay_out(job("sharpness-lot")).unwrap();
        let to = job("sharpness-lot").fields.iter().position(|f| f.ask == Ask::New("html")).expect("a page");
        answers[to] = dir.join("lot.html").display().to_string();
        let words = quarter_kit::jobs::words(job("sharpness-lot"), &answers).unwrap();
        drop(held);
        let said = run(&words, &AtomicBool::new(false)).unwrap();
        assert!(said.out.contains("unit SN0002") && Path::new(&answers[to]).is_file(), "{}{}", said.out, said.err);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
