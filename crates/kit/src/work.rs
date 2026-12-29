//! Long work away from the window's thread, the same in every app. A page keeps one place for its job. A new job in that
//! place stops the one before it, and the answer of a job that was stopped or replaced is never shown. After a moment the
//! page says what is done and how far it is, and after two seconds it can be stopped.
//!
//! What was stopped is Not checked: the page that asked says so. It is never a pass and never half a table.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::time::Duration;

use gpui::{App, ClickEvent, Context, Div, SharedString, Window, div, prelude::*, px};
use quarter_shell::theme::Theme;

use crate::alive::busy_mark;
use crate::look::{Kind, button, c};

/// The page says what it does from here on.
pub const SAYS: Duration = Duration::from_millis(300);
/// It can be stopped from here on.
pub const STOPS: Duration = Duration::from_secs(2);
/// So often the page is drawn again while a job runs.
const TICK: Duration = Duration::from_millis(250);

const RUNS: u8 = 0;
const STOPPED: u8 = 1;
const WRITES: u8 = 2;

/// Between a job and the window: whether it has to stop, and how far it is.
#[derive(Default)]
pub struct Signal {
    stop: AtomicBool,
    phase: AtomicU8,
    done: AtomicU64,
    total: AtomicU64,
}

impl Signal {
    /// The flag that the readers look at.
    pub fn flag(&self) -> &AtomicBool {
        &self.stop
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }

    pub fn far(&self, done: u64, total: u64) {
        self.done.store(done, Ordering::Relaxed);
        self.total.store(total, Ordering::Relaxed);
    }

    /// Asked right before a file is written. False when the job was stopped: then nothing may be written, because the page
    /// has said so. After a true it cannot be stopped any more.
    pub fn may_write(&self) -> bool {
        match self.phase.compare_exchange(RUNS, WRITES, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => true,
            Err(now) => now == WRITES,
        }
    }

    fn end(&self) -> bool {
        match self.phase.compare_exchange(RUNS, STOPPED, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => {
                self.stop.store(true, Ordering::Release);
                true
            }
            Err(now) => now == STOPPED,
        }
    }
}

/// A job that runs. Letting it go stops it.
pub struct Job {
    name: SharedString,
    signal: Arc<Signal>,
    age: Duration,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.signal.end();
    }
}

impl Job {
    /// Stops it. False when it is already writing its file: then its answer still comes.
    pub fn stop(&self) -> bool {
        self.signal.end()
    }

    /// What the page says of it, once it takes long enough to say so.
    pub fn words(&self) -> Option<String> {
        if self.age < SAYS {
            return None;
        }
        let (done, total) = (self.signal.done.load(Ordering::Relaxed), self.signal.total.load(Ordering::Relaxed));
        Some(if total == 0 { format!("{}…", self.name) } else { format!("{}, {} %", self.name, (done as f64 / total as f64 * 100.).min(100.).floor()) })
    }

    pub fn may_stop(&self) -> bool {
        self.age >= STOPS && self.signal.phase.load(Ordering::Acquire) == RUNS
    }

    /// The line of it: the moving mark of the app, the words and, when it takes long, Stop.
    pub fn line(&self, t: &Theme, app: &str, id: &'static str, cx: &App, stop: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Option<Div> {
        let words = self.words()?;
        Some(div().flex().flex_none().items_center().gap_2().min_h(px(crate::scale::FORM_ROW)).text_color(c(t.ink_2)).text_size(px(crate::scale::LABEL))
            .child(busy_mark(app, 15., c(t.action), cx))
            .child(div().min_w_0().child(words))
            .when(self.may_stop(), |d| d.child(button(t, id, "Stop", None, Kind::Quiet, stop))))
    }
}

/// Where a page keeps its job.
pub type Place<T> = fn(&mut T) -> &mut Option<Job>;

/// Does `work` away from the window and then `done` in it. The job that is in `place` is stopped first. `done` is not called
/// for a job that was stopped, let go or replaced; `place` is empty when it is called.
pub fn run<T: 'static, R: Send + 'static>(
    me: &mut T,
    place: Place<T>,
    name: impl Into<SharedString>,
    cx: &mut Context<T>,
    work: impl FnOnce(&Signal) -> R + Send + 'static,
    done: impl FnOnce(&mut T, R, &mut Context<T>) + 'static,
) {
    let signal = Arc::new(Signal::default());
    *place(me) = Some(Job { name: name.into(), signal: signal.clone(), age: Duration::ZERO });
    let theirs = signal.clone();
    let task = cx.background_spawn(async move { work(&theirs) });
    let mine = signal.clone();
    cx.spawn(async move |this, cx| {
        let out = task.await;
        this.update(cx, |t, cx| {
            if !holds(place(t), &mine) {
                return;
            }
            // Asked before the job is let go, which ends it.
            let stopped = mine.stopped();
            *place(t) = None;
            if !stopped {
                done(t, out, cx);
            }
            cx.notify();
        })
        .ok();
    })
    .detach();
    cx.spawn(async move |this, cx| {
        let mut age = SAYS;
        cx.background_executor().timer(SAYS).await;
        loop {
            let runs = this.update(cx, |t, cx| {
                let there = place(t);
                if !holds(there, &signal) {
                    return false;
                }
                if let Some(j) = there {
                    j.age = age;
                }
                cx.notify();
                true
            });
            if !runs.unwrap_or(false) {
                return;
            }
            cx.background_executor().timer(TICK).await;
            age += TICK;
        }
    })
    .detach();
    cx.notify();
}

fn holds(place: &Option<Job>, signal: &Arc<Signal>) -> bool {
    place.as_ref().is_some_and(|j| Arc::ptr_eq(&j.signal, signal))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[derive(Default)]
    struct Page {
        job: Option<Job>,
        said: Vec<&'static str>,
    }

    fn ask(p: &mut Page, answer: &'static str, cx: &mut Context<Page>) {
        run(p, |p| &mut p.job, "Reading", cx, move |_| answer, |p, a, _| {
            assert!(p.job.is_none(), "the place is free for the next one");
            p.said.push(a);
        });
    }

    #[gpui::test]
    fn an_answer_comes_once_and_a_new_job_stops_the_old_one(cx: &mut TestAppContext) {
        let page = cx.new(|_| Page::default());
        page.update(cx, |p, cx| {
            ask(p, "first", cx);
            let old = p.job.as_ref().unwrap().signal.clone();
            ask(p, "second", cx);
            assert!(old.stopped(), "the reader of the first one hears it");
        });
        cx.run_until_parked();
        assert_eq!(page.read_with(cx, |p, _| p.said.clone()), ["second"]);
    }

    #[gpui::test]
    fn a_stopped_job_gives_no_answer(cx: &mut TestAppContext) {
        let page = cx.new(|_| Page::default());
        page.update(cx, |p, cx| {
            ask(p, "never", cx);
            assert!(p.job.as_ref().unwrap().stop());
        });
        cx.run_until_parked();
        assert!(page.read_with(cx, |p, _| p.said.is_empty() && p.job.is_none()));
    }

    /// Either it was stopped and nothing is written, or it writes and says so. Never "stopped" with a file on the disk.
    #[test]
    fn stop_and_write_exclude_each_other() {
        let (a, b) = (Signal::default(), Signal::default());
        assert!(a.end() && a.stopped() && !a.may_write());
        assert!(b.may_write() && !b.end() && !b.stopped() && b.may_write());
    }

    #[test]
    fn it_speaks_after_a_moment_and_can_be_stopped_after_two_seconds() {
        let mut j = Job { name: "Reading".into(), signal: Arc::default(), age: Duration::ZERO };
        assert!(j.words().is_none() && !j.may_stop());
        j.age = SAYS;
        assert_eq!(j.words().as_deref(), Some("Reading…"));
        assert!(!j.may_stop());
        j.signal.far(1, 3);
        assert_eq!(j.words().as_deref(), Some("Reading, 33 %"));
        j.age = STOPS;
        assert!(j.may_stop());
        assert!(j.signal.may_write() && !j.may_stop(), "a file that is being written is not stopped");
    }
}
