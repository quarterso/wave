//! A question inside the window: a title, a few words, and pill buttons, over the dimmed app. For every Save, Discard and
//! Cancel of the apps, instead of "do it again to throw it away". The frame draws it; nothing else in the window takes a
//! press or a key while it is there. A press on the dim, or Escape, is the cancel. Tab and the arrows go over the buttons.
//!
//! There are two questions, and an app picks one of them: [`unsaved`], where Enter saves, and [`risky`], where Enter is the
//! cancel. A button that runs what a folder brings, writes over something, deletes it or stops it belongs in [`risky`].

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{AnyElement, App, FocusHandle, FontWeight, KeyDownEvent, SharedString, Window, WindowId, div, prelude::*, px};
use quarter_shell::theme::Theme;

use crate::look::{Kind, button, c, float_shadow, stay_within};
use crate::scale;

type Answer = Rc<RefCell<Option<Box<dyn FnOnce(usize, &mut Window, &mut App)>>>>;

struct Question {
    title: SharedString,
    text: SharedString,
    buttons: Vec<(SharedString, Kind)>,
    cancel: usize,
    answer: Answer,
    n: u64,
    /// The question's own hold of the keyboard, from its first picture on, and what had the keyboard before.
    focus: Option<FocusHandle>,
    before: Option<FocusHandle>,
}

thread_local! {
    static OPEN: RefCell<HashMap<WindowId, Question>> = Default::default();
    static COUNT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Asks in this window. `buttons` from the left: `Kind::Primary` is the one that Enter means, and without one Enter is the
/// cancel. `cancel` is the one that a press on the dim or Escape means. `answer` gets the index of the button. Not for the
/// apps: they ask with [`unsaved`] or [`risky`], so that no window can put Enter on a button that does harm.
fn ask(window: &mut Window, title: impl Into<SharedString>, text: impl Into<SharedString>, buttons: &[(&str, Kind)], cancel: usize, answer: impl FnOnce(usize, &mut Window, &mut App) + 'static) {
    let n = COUNT.with(|c| {
        c.set(c.get() + 1);
        c.get()
    });
    let q = Question {
        title: title.into(),
        text: text.into(),
        buttons: buttons.iter().map(|(l, k)| (SharedString::from(l.to_string()), *k)).collect(),
        cancel: cancel.min(buttons.len().saturating_sub(1)),
        answer: Rc::new(RefCell::new(Some(Box::new(answer)))),
        n,
        focus: None,
        before: None,
    };
    OPEN.with(|o| o.borrow_mut().insert(window.window_handle().window_id(), q));
    window.refresh();
}

/// The usual question before work is lost: Save, Don't save, Cancel. `then` gets 0 for Save, 1 for Don't save, 2 for Cancel.
pub fn unsaved(window: &mut Window, what: &str, then: impl FnOnce(usize, &mut Window, &mut App) + 'static) {
    ask(window, format!("Save {what}?"), "What is not saved is lost.", &[("Cancel", Kind::Quiet), ("Don't save", Kind::Quiet), ("Save", Kind::Primary)], 0, move |i, w, cx| {
        then([2, 1, 0][i], w, cx)
    });
}

/// The question before something that cannot be taken back: the code of a folder runs, a file is written over, or work is
/// deleted, dropped or stopped. Cancel is on the left and `go` on the right. Enter, Escape and a press on the dim are the
/// cancel, so only Tab to `go`, or a press on it, says yes. `then` runs after the yes.
pub fn risky(window: &mut Window, title: impl Into<SharedString>, text: impl Into<SharedString>, go: &str, then: impl FnOnce(&mut Window, &mut App) + 'static) {
    ask(window, title, text, &[("Cancel", Kind::Quiet), (go, Kind::Danger)], 0, move |i, w, cx| {
        if i == 1 {
            then(w, cx)
        }
    });
}

/// Is a question open in this window?
pub fn is_open(window: &Window) -> bool {
    OPEN.with(|o| o.borrow().contains_key(&window.window_handle().window_id()))
}

/// Answers the open question of this window with button `i`, as a press would.
pub fn answer(i: usize, window: &mut Window, cx: &mut App) {
    let q = OPEN.with(|o| o.borrow_mut().remove(&window.window_handle().window_id()));
    window.refresh();
    // Before the answer is told: what it does may need the keyboard where it was, or ask again.
    if let Some(before) = q.as_ref().and_then(|q| q.before.clone()) {
        window.focus(&before, cx);
    }
    if let Some(q) = q
        && let Some(f) = q.answer.borrow_mut().take()
    {
        f(i.min(q.buttons.len().saturating_sub(1)), window, cx);
    }
}

/// Escape on a window with a question is its cancel. True when it was.
pub fn escape(e: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
    if e.keystroke.key != "escape" {
        return false;
    }
    let Some(cancel) = OPEN.with(|o| o.borrow().get(&window.window_handle().window_id()).map(|q| q.cancel)) else { return false };
    answer(cancel, window, cx);
    true
}

/// Gives the keyboard to the question that has just been drawn. `ask` itself is often called where the app is not at hand.
fn take_keys(window: &mut Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    if !OPEN.with(|o| o.borrow().get(&id).is_some_and(|q| q.focus.is_none())) {
        return;
    }
    let (focus, before) = (cx.focus_handle(), window.focused(cx));
    window.focus(&focus, cx);
    OPEN.with(|o| if let Some(q) = o.borrow_mut().get_mut(&id) {
        (q.focus, q.before) = (Some(focus), before);
    });
    window.refresh();
}

/// A key while the question is there. None goes on to the app behind it.
fn key(home: &FocusHandle, main: usize, e: &KeyDownEvent, window: &mut Window, cx: &mut App) {
    match e.keystroke.key.as_str() {
        "escape" => _ = escape(e, window, cx),
        // On a button Enter presses that one. A key still held from before is no answer.
        "enter" if home.is_focused(window) && !e.is_held && !e.keystroke.modifiers.modified() => answer(main, window, cx),
        _ => _ = stay_within(home, e, window, cx),
    }
    cx.stop_propagation();
}

/// The question over this window, if there is one. The frame draws it.
pub fn over(t: &Theme, window: &Window) -> Option<AnyElement> {
    let (title, text, buttons, cancel, n, focus) = OPEN.with(|o| o.borrow().get(&window.window_handle().window_id()).map(|q| (q.title.clone(), q.text.clone(), q.buttons.clone(), q.cancel, q.n, q.focus.clone())))?;
    // Enter means the main button. A risky question has none, and Enter leaves it.
    let main = buttons.iter().position(|(_, k)| *k == Kind::Primary).unwrap_or(cancel);
    let card = div()
        .id("ask")
        .occlude()
        .w(px(420.))
        .p(px(scale::S5))
        .rounded(px(crate::tokens::tokens().radius_dialog))
        .bg(c(t.surface))
        .shadow(float_shadow(t))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(div().text_size(px(scale::TITLE)).font_weight(FontWeight::SEMIBOLD).child(title))
        .child(div().pt(px(scale::S2)).text_color(c(t.ink_2)).child(text))
        .child(div().pt(px(scale::S5)).flex().justify_end().gap(px(scale::S2)).children(buttons.into_iter().enumerate().map(|(i, (label, kind))| {
            button(t, ("ask-button", i), label, None, kind, move |_, w, cx| answer(i, w, cx)).into_any_element()
        })));
    let scrim = div()
        .id("ask-scrim")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(c(crate::tokens::colour(t, "scrim")))
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, move |_, w, cx| answer(cancel, w, cx))
        .map(|d| match focus {
            Some(f) => d.track_focus(&f).on_key_down(move |e, w, cx| key(&f, main, e, w, cx)),
            None => d.child(gpui::canvas(|_, w, cx| w.defer(cx, take_keys), |_, _, _, _| {}).absolute().size_0()),
        })
        .child(crate::motion::dialog_in(card, SharedString::from(format!("ask-in-{n}"))));
    Some(crate::motion::fade_in(scrim, SharedString::from(format!("ask-dim-{n}"))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Context;

    /// A window with a button behind the question.
    struct Page {
        focus: FocusHandle,
        heard: Vec<String>,
    }

    impl Render for Page {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let t = Theme::new(Default::default(), None);
            div().id("page").size_full().track_focus(&self.focus)
                .on_key_down(cx.listener(|p, e: &KeyDownEvent, _, _| p.heard.push(e.keystroke.key.clone())))
                .child(button(&t, "behind", "Behind", None, Kind::Quiet, |_, _, _| {}))
                .children(over(&t, window))
        }
    }

    /// Enter is the main button, Escape the cancel, Tab stays with the buttons, no key reaches the app behind, and
    /// afterwards the keyboard is where it was.
    #[gpui::test]
    fn a_question_is_answered_with_the_keyboard(cx: &mut gpui::TestAppContext) {
        let (page, cx) = cx.add_window_view(|window, cx| {
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            Page { focus, heard: vec![] }
        });
        cx.run_until_parked();
        let said = Rc::new(std::cell::Cell::new(9));
        let put = |cx: &mut gpui::VisualTestContext| {
            said.set(9);
            let s = said.clone();
            cx.update(|w, _| unsaved(w, "this part", move |i, _, _| s.set(i)));
            cx.run_until_parked();
        };
        put(cx);
        cx.simulate_keystrokes("a enter");
        cx.run_until_parked();
        assert_eq!(said.get(), 0, "Enter saves");
        assert!(cx.update(|w, cx| page.read(cx).focus.is_focused(w)), "the window has the keyboard again");
        put(cx);
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert_eq!(said.get(), 2, "Escape is Cancel");
        put(cx);
        // Cancel, Don't save, Save, and round to Cancel and Don't save.
        for _ in 0..5 {
            cx.simulate_keystrokes("tab");
            cx.run_until_parked();
        }
        cx.simulate_keystrokes("enter");
        cx.simulate_event(gpui::KeyUpEvent { keystroke: gpui::Keystroke::parse("enter").unwrap() });
        cx.run_until_parked();
        assert_eq!(said.get(), 1, "Enter on a button presses that one");
        assert_eq!(page.read_with(cx, |p, _| p.heard.clone()), Vec::<String>::new(), "no key reached the app behind");
    }

    /// Enter ran the code of a new folder, and wrote over a kept result: both stood on the main button.
    #[gpui::test]
    fn enter_leaves_a_risky_question_and_only_its_own_button_says_yes(cx: &mut gpui::TestAppContext) {
        let (page, cx) = cx.add_window_view(|window, cx| {
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            Page { focus, heard: vec![] }
        });
        cx.run_until_parked();
        let ran = Rc::new(std::cell::Cell::new(false));
        let put = |cx: &mut gpui::VisualTestContext| {
            let r = ran.clone();
            cx.update(|w, _| risky(w, "Run the testbench of this folder?", "A testbench is a program.", "Trust and run", move |_, _| r.set(true)));
            cx.run_until_parked();
        };
        let press = |cx: &mut gpui::VisualTestContext, tabs: usize| {
            for _ in 0..tabs {
                cx.simulate_keystrokes("tab");
                cx.run_until_parked();
            }
            cx.simulate_keystrokes("enter");
            cx.simulate_event(gpui::KeyUpEvent { keystroke: gpui::Keystroke::parse("enter").unwrap() });
            cx.run_until_parked();
        };
        // Enter at once, and Enter on Cancel, which is the first that Tab reaches.
        for tabs in [0, 1] {
            put(cx);
            press(cx, tabs);
            assert!(!cx.update(|w, _| is_open(w)), "{tabs} tabs: Enter answers");
            assert!(!ran.get(), "{tabs} tabs: Enter is Cancel");
        }
        put(cx);
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(!cx.update(|w, _| is_open(w)) && !ran.get(), "Escape is Cancel");
        put(cx);
        press(cx, 2);
        assert!(ran.get(), "the button itself, reached with Tab");
        assert_eq!(page.read_with(cx, |p, _| p.heard.clone()), Vec::<String>::new(), "no key reached the app behind");
    }
}
