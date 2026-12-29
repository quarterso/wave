//! How long the app took, measured on this computer and shown in Settings, About. Kept in memory only: nothing is
//! written or sent. An app calls [`start`] first thing in `main`; the title bar marks the first frame; an action
//! calls [`until_drawn`] and the next frame closes it, so the time counts the work and the drawing of its result.

use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use gpui::{App, FontWeight, div, prelude::*, px};

use crate::c;
use crate::settings::Extra;

static START: OnceLock<Instant> = OnceLock::new();
static FIRST: OnceLock<Duration> = OnceLock::new();
static TIMES: Mutex<Times> = Mutex::new(Times::new());

/// The actions of one app. A value of its own, so that a test does not share it with the frames that other tests draw.
struct Times {
    /// Waiting for their result to be drawn.
    open: Vec<(&'static str, Instant)>,
    /// The last time of each action, newest first, at most eight.
    done: Vec<(&'static str, Duration)>,
}

impl Times {
    const fn new() -> Times {
        Times { open: Vec::new(), done: Vec::new() }
    }

    fn until_drawn(&mut self, what: &'static str) {
        self.open.retain(|(w, _)| *w != what);
        self.open.push((what, Instant::now()));
    }

    fn drawn(&mut self) {
        for (what, at) in self.open.drain(..) {
            self.done.retain(|(w, _)| *w != what);
            self.done.insert(0, (what, at.elapsed()));
        }
        self.done.truncate(8);
    }
}

/// Call first thing in `main`.
pub fn start() {
    let _ = START.set(Instant::now());
}

/// Starts timing an action; the next frame drawn ends it.
pub fn until_drawn(what: &'static str) {
    TIMES.lock().unwrap_or_else(PoisonError::into_inner).until_drawn(what);
}

/// Called by the title bar on every frame. Cheap when nothing is waiting.
pub fn drawn() {
    if let Some(s) = START.get() {
        let _ = FIRST.get_or_init(|| s.elapsed());
    }
    TIMES.lock().unwrap_or_else(PoisonError::into_inner).drawn();
}

/// The window's first frame after start, if the app called [`start`].
pub fn first_frame() -> Option<Duration> {
    FIRST.get().copied()
}

/// The last times, newest first.
pub fn last() -> Vec<(&'static str, Duration)> {
    TIMES.lock().unwrap_or_else(PoisonError::into_inner).done.clone()
}

/// "0.84 s" or "120 ms".
pub fn say(d: Duration) -> String {
    let ms = d.as_millis();
    if ms >= 1000 { format!("{:.2} s", d.as_secs_f64()) } else { format!("{ms} ms") }
}

/// The part of the page About.
pub fn extra() -> Option<Extra> {
    START.get()?;
    let draw = std::rc::Rc::new(|t: &quarter_shell::theme::Theme, _: &mut gpui::Window, _: &mut App| {
        let mut rows: Vec<(String, String)> = first_frame().map(|d| ("Start to first window".to_string(), say(d))).into_iter().collect();
        rows.extend(last().into_iter().map(|(w, d)| (w.to_string(), say(d))));
        div().flex().flex_col().gap_1().px_4().py_3()
            .child(div().text_size(px(12.)).text_color(c(t.ink_3)).child("Measured on this computer since the app started. Kept in memory only."))
            .children(rows.into_iter().map(|(w, d)| div().flex().justify_between().child(w).child(div().font_weight(FontWeight::MEDIUM).font_family(t.font_mono.clone()).child(d))))
            .into_any_element()
    });
    Some(Extra { page: "about", title: "Speed", about: "speed time start slow fast performance", draw })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_action_is_timed_until_the_next_frame_and_the_newest_comes_first() {
        let mut t = Times::new();
        t.until_drawn("Open a project");
        std::thread::sleep(Duration::from_millis(5));
        t.drawn();
        t.until_drawn("Search everywhere");
        t.drawn();
        assert_eq!(t.done[0].0, "Search everywhere");
        assert_eq!(t.done[1].0, "Open a project");
        assert!(t.done[1].1 >= Duration::from_millis(5));
        t.drawn();
        assert_eq!(t.done.len(), 2, "a frame with nothing waiting adds nothing");
    }

    #[test]
    fn the_first_frame_after_start_is_kept_and_the_app_reaches_its_own_times() {
        start();
        until_drawn("Only this test");
        drawn();
        let first = first_frame().expect("a frame was drawn");
        drawn();
        assert_eq!(first_frame(), Some(first));
        assert!(last().iter().any(|(w, _)| *w == "Only this test"));
    }

    #[test]
    fn times_are_said_plainly() {
        assert_eq!(say(Duration::from_millis(120)), "120 ms");
        assert_eq!(say(Duration::from_millis(1840)), "1.84 s");
    }
}
