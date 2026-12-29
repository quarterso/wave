//! The small parts every view is made of: colours from the theme, icons, buttons, cards, tips.

use gpui::{
    AnyElement, App, Background, ClickEvent, Context, Div, ElementId, FontWeight, Hsla, Render, Role, SharedString, Stateful, Svg,
    Window, div, prelude::*, px, rgb, svg,
};
use quarter_shell::theme::Theme;

/// An app's name beside the quarter slice: the face of the words in SemiBold, as one run. The wordmark
/// "Quarter" itself is drawn, not set text: see [`crate::brand::lockup`].
pub fn wordmark(t: &Theme, name: &str, size: f32) -> Div {
    div().flex_none().text_size(px(size)).font_family(t.font_ui).font_weight(FontWeight::SEMIBOLD).text_color(c(t.ink)).child(name.to_string())
}

/// A theme hex ("#0e63f1") as a colour.
pub fn c(hex: &str) -> Hsla {
    let h = hex.trim_start_matches('#');
    let n = u32::from_str_radix(h, 16).unwrap_or(0xff00ff);
    if h.len() == 8 { gpui::rgba(n).into() } else { rgb(n).into() }
}

/// The soft wide shadow under what floats: a pill, a lifted card, a dialog.
pub fn float_shadow(t: &Theme) -> Vec<gpui::BoxShadow> {
    let k = crate::tokens::tokens();
    vec![gpui::BoxShadow { color: c(crate::tokens::colour(t, "shadow")), offset: gpui::point(px(0.), px(k.shadow_y)), blur_radius: px(k.shadow_blur), spread_radius: px(0.), inset: false }]
}

pub fn icon(name: &str, size: f32, color: Hsla) -> Svg {
    svg().path(SharedString::from(format!("icons/{name}.svg"))).size(px(size)).flex_none().text_color(color)
}

pub struct Tip {
    pub text: SharedString,
    pub theme: Theme,
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().p_2().child(
            div()
                .px(px(10.))
                .py(px(6.))
                .rounded(px(10.))
                .bg(c(crate::tokens::colour(&self.theme, "pill")))
                .shadow(float_shadow(&self.theme))
                .text_color(c(self.theme.ink))
                .font_family(self.theme.font_ui)
                .text_size(px(crate::scale::LABEL))
                .child(self.text.clone()),
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The one main action of a view.
    Primary,
    Quiet,
    /// Writes over files, deletes or stops something, or runs what a folder brings.
    Danger,
}

/// The colour of the ring around what the keyboard is on: Quarter's blue. The grey of the `focus` token was 1.7 to 1 on
/// white, and WCAG 2.1 asks 3 to 1 of it (1.4.11).
pub fn ring(t: &Theme) -> &'static str {
    t.action
}

/// Makes a control reachable with Tab, with a blue ring around it while the keyboard is in use. Enter and Space press it. A
/// press with the mouse does not take the keyboard away from what has it. The window moves with [`tab_moves`].
/// A scrolled box that follows the keyboard ([`crate::FollowsFocus`]) brings the control into view.
pub fn reach<E: StatefulInteractiveElement + gpui::Styled + gpui::ParentElement>(t: &Theme, e: E) -> E {
    let shadows = halo(t);
    e.tab_index(0)
        .focus_visible(move |s| s.shadow(shadows))
        .on_mouse_down(gpui::MouseButton::Left, |_, window, _| window.prevent_default())
        .child(crate::follow::Spot)
}

/// The ring itself, for a part that draws where the keyboard is by its own account, as the titles of the menus do.
pub(crate) fn halo(t: &Theme) -> Vec<gpui::BoxShadow> {
    // Two fills under the control, the later one on top: the ring, and inside it a hair of the surface. The hair keeps the
    // ring apart from a blue button, and keeps a row that has no ground of its own from being filled with blue.
    let round = |hex: &str, wide: f32| gpui::BoxShadow { color: c(hex), offset: gpui::point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: px(wide), inset: false };
    vec![round(ring(t), 3.), round(t.surface, 1.)]
}

/// Which value a key picks in a row of choices: Space or Enter the focused one, the arrows the one beside the chosen,
/// Home and End the first and the last.
pub fn choice_key(key: &str, focused: usize, now: Option<usize>, n: usize) -> Option<usize> {
    if n == 0 {
        return None;
    }
    let from = now.unwrap_or(focused);
    match key {
        "space" | "enter" => Some(focused),
        "left" | "up" => Some(from.saturating_sub(1)),
        "right" | "down" => Some((from + 1).min(n - 1)),
        "home" => Some(0),
        "end" => Some(n - 1),
        _ => None,
    }
}

/// The place that Left, Right, Home or End opens in a track of `n` tabs, when the keyboard is on place `i` and `on` is
/// open. `on` past the end means that none is. Up and Down are not of the track: they go on to the next control.
pub fn track_key(e: &gpui::KeyDownEvent, i: usize, on: usize, n: usize) -> Option<usize> {
    let key = e.keystroke.key.as_str();
    if e.keystroke.modifiers.modified() || !matches!(key, "left" | "right" | "home" | "end") {
        return None;
    }
    choice_key(key, i, (on < n).then_some(on), n)
}

/// Opens a place of a track by the keyboard, and takes the ring along when it was on the open place.
pub(crate) fn track_moves(e: &gpui::KeyDownEvent, i: usize, on: usize, n: usize, window: &mut Window, cx: &mut App, pick: impl FnOnce(usize, &mut Window, &mut App)) {
    let Some(to) = track_key(e, i, on, n) else { return };
    if i == on && to == on + 1 {
        window.focus_next(cx);
    } else if i == on && to + 1 == on {
        window.focus_prev(cx);
    }
    pick(to, window, cx);
    cx.stop_propagation();
}

/// A row of choices, one of which holds, as a radio group: each one is reached with Tab and picked with Space or Enter,
/// the arrows move the choice, and a screen reader hears each as a radio button that is on or off. `pick` gets the value.
pub fn choice(t: &Theme, id: impl Into<ElementId>, all: &'static [(&'static str, &'static str)], now: &str, pick: impl Fn(&'static str, &mut Window, &mut App) + Clone + 'static) -> Stateful<Div> {
    let on_at = all.iter().position(|(v, _)| *v == now);
    div().id(id).role(Role::RadioGroup).flex().flex_none().p(px(3.)).gap(px(2.)).rounded_full().bg(c(crate::tokens::colour(t, "fill")))
        .children(all.iter().enumerate().map(|(i, (v, label))| {
            let on = Some(i) == on_at;
            let (click, keys) = (pick.clone(), pick.clone());
            reach(t, div().id(*v)).role(Role::RadioButton).aria_label(*label).aria_selected(on).aria_toggled(if on { gpui::Toggled::True } else { gpui::Toggled::False }).aria_position_in_set(i + 1).aria_size_of_set(all.len())
                .flex().items_center().h(px(26.)).px_3().rounded_full().cursor_pointer().text_size(px(crate::scale::LABEL)).text_color(c(if on { t.ink } else { t.ink_2 }))
                .when(on, |d| d.bg(c(crate::tokens::colour(t, "pill"))).shadow(float_shadow(t)).font_weight(FontWeight::MEDIUM))
                .when(!on, |d| d.hover(|h| h.text_color(c(t.ink))))
                .child(*label)
                .on_click(move |_, w, cx| click(all[i].0, w, cx))
                // Done on the key's way down, so it does not wait for the key to come up, and is not done twice.
                .on_key_down(move |e: &gpui::KeyDownEvent, w, cx| {
                    if e.keystroke.modifiers.modified() {
                        return;
                    }
                    if let Some(k) = choice_key(&e.keystroke.key, i, on_at, all.len()) {
                        keys(all[k].0, w, cx);
                        w.prevent_default();
                        cx.stop_propagation();
                    }
                })
        }))
}

/// Whether a key goes on to the next control (true) or back to the one before (false). The arrows do it only with
/// `arrows`: on a canvas or in a text they mean something else.
fn way(e: &gpui::KeyDownEvent, arrows: bool) -> Option<bool> {
    let (key, m) = (e.keystroke.key.as_str(), e.keystroke.modifiers);
    if m.control || m.alt || m.platform {
        return None;
    }
    match key {
        "tab" => Some(!m.shift),
        "down" | "right" if arrows && !m.shift => Some(true),
        "up" | "left" if arrows && !m.shift => Some(false),
        _ => None,
    }
}

/// Is the keyboard on a control that Tab reaches, and not on the window itself?
fn on_control(window: &Window, cx: &App) -> bool {
    window.focused(cx).is_some_and(|f| f.tab_stop)
}

/// Tab goes to the next control and Shift+Tab to the one before. With the keyboard on a control, the arrows do the same,
/// so a list is walked with Up and Down and its row pressed with Enter. True when the key was one of these. Call it in the
/// window's own `on_key_down`, so a text box or an editor that wants the key for itself has it first.
pub fn tab_moves(e: &gpui::KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
    let Some(on) = way(e, on_control(window, cx)) else { return false };
    if on { window.focus_next(cx) } else { window.focus_prev(cx) }
    cx.stop_propagation();
    true
}

/// [`tab_moves`] for a dialog: it goes round among the controls inside `home`, the handle that the dialog tracks, and never
/// to what lies behind it.
pub fn stay_within(home: &gpui::FocusHandle, e: &gpui::KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
    let arrows = home.is_focused(window) || on_control(window, cx);
    let Some(on) = way(e, arrows) else { return false };
    let from = window.focused(cx);
    let mut first = None;
    loop {
        if on { window.focus_next(cx) } else { window.focus_prev(cx) }
        let now = window.focused(cx);
        if !home.is_focused(window) && home.contains_focused(window, cx) {
            break;
        }
        // Once round the window, and nothing in the dialog can be reached.
        if now.is_none() || now == first || now == from {
            if let Some(f) = &from {
                window.focus(f, cx);
            }
            break;
        }
        if first.is_none() {
            first = now;
        }
    }
    cx.stop_propagation();
    true
}

/// Gives the keyboard back to `home`, the window's own handle, when what had it is gone: a pressed part that went away
/// with its page. Without it no key reaches the window, so neither Tab nor a shortcut works. Call it once, in `new`.
pub fn keep_focus<T: 'static>(home: &gpui::FocusHandle, window: &mut Window, cx: &mut Context<T>) {
    let home = home.clone();
    cx.on_focus_lost(window, move |_, window, cx| window.focus(&home, cx)).detach();
}

pub fn button(
    t: &Theme,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon_name: Option<&str>,
    kind: Kind,
    on: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let label = label.into();
    let k = crate::tokens::tokens();
    let fill = c(crate::tokens::colour(t, "fill"));
    // One filled pill is the main action of a view. The others are a soft grey fill. No borders.
    let solid = |name: &str| Background::from(c(crate::tokens::colour(t, name)));
    let (bg, hover, press, ink): (Background, Background, Background, Hsla) = match kind {
        Kind::Primary => (crate::brand::primary_fill(t), solid("primary_hover"), solid("primary_press"), c(t.ink_on_brand)),
        Kind::Danger => (c(t.removed_bg).into(), c(t.removed_bg).into(), c(t.removed_bg).into(), c(t.removed_ink)),
        Kind::Quiet => (fill.into(), solid("fill_hover"), solid("fill_hover"), c(t.ink)),
    };
    reach(t, div().id(id))
        .role(Role::Button)
        .aria_label(label.clone())
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .h(px(k.pill))
        .px(px(14.))
        .rounded_full()
        .bg(bg)
        .hover(move |s| s.bg(hover))
        // Pressed: a darker fill and the label a pixel lower. GPUI scales only pictures, so not a scale to 0.97.
        .active(move |s| s.bg(press).pt(px(2.)))
        .cursor_pointer()
        .text_color(ink)
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(crate::scale::BODY))
        .whitespace_nowrap()
        .when_some(icon_name, |d, n| d.child(icon(n, 16., ink)))
        .child(label)
        .on_click(on)
}

pub fn icon_button(
    t: &Theme,
    id: impl Into<ElementId>,
    name: &str,
    tip: impl Into<SharedString>,
    on_now: bool,
    on: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let tip = tip.into();
    let (theme, hover, fill) = (t.clone(), c(t.surface_hover), c(crate::tokens::colour(t, "fill")));
    reach(t, div().id(id))
        .role(Role::Button)
        .aria_label(tip.clone())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(30.))
        .rounded_full()
        .cursor_pointer()
        .when(on_now, |d| d.bg(fill))
        .when(!on_now, |d| d.hover(move |s| s.bg(hover)))
        .active(move |s| s.bg(fill))
        .child(icon(name, 18., if on_now { c(t.ink) } else { c(crate::tokens::colour(t, "icon")) }))
        .tooltip(move |_, cx| cx.new(|_| Tip { text: tip.clone(), theme: theme.clone() }).into())
        .on_click(on)
}

/// The words that come up when the pointer rests on something that has only a sign.
pub fn tip(text: impl Into<SharedString>, t: &Theme, cx: &mut App) -> gpui::AnyView {
    let (text, theme) = (text.into(), t.clone());
    cx.new(|_| Tip { text, theme }).into()
}

/// A light grey rounded fill, the suite's card. Spacing and the fill separate it, not a line.
pub fn card(t: &Theme) -> Div {
    div().bg(c(crate::tokens::colour(t, "fill"))).rounded(px(crate::tokens::tokens().radius_card)).overflow_hidden()
}

pub fn small_title(t: &Theme, text: impl Into<SharedString>) -> Div {
    div().text_size(px(crate::scale::LABEL)).font_weight(FontWeight::SEMIBOLD).text_color(c(t.ink_2)).child(text.into())
}

/// A quiet centred message with an icon, for an empty or stopped view.
pub fn message(t: &Theme, icon_name: &str, title: &str, lines: &[String], action: Option<AnyElement>) -> Div {
    div().flex().flex_col().flex_1().size_full().items_center().justify_center().p_6().child(
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .max_w(px(440.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(48.))
                    .mb_1()
                    .rounded(px(crate::tokens::tokens().radius_tile))
                    .bg(c(crate::tokens::colour(t, "fill")))
                    .child(icon(icon_name, 24., c(t.ink))),
            )
            .child(div().text_size(px(crate::scale::TITLE)).font_weight(FontWeight::SEMIBOLD).text_center().child(title.to_string()))
            .children(lines.iter().map(|l| div().text_center().text_color(c(t.ink_2)).child(l.clone())))
            .when_some(action, |d, a| d.child(div().pt_2().child(a))),
    )
}

/// Whether "ctrl-" in this app's keys means the main key, which is Cmd on a Mac. In every app but Kernel it does: they
/// count Cmd as Ctrl. Kernel names both keys apart.
static CTRL_IS_MAIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn set_ctrl_is_main(yes: bool) {
    CTRL_IS_MAIN.store(yes, std::sync::atomic::Ordering::Relaxed);
}

/// "ctrl-shift-k" as it is printed on a keyboard: "Ctrl+Shift+K", or the Mac signs, where the main key is Cmd.
pub fn key_text(keys: &str) -> String {
    let mac = cfg!(target_os = "macos");
    let one = |k: &str| {
        let (mut mods, key) = match k.strip_suffix("--") {
            Some(m) => (m.split('-').filter(|x| !x.is_empty()).collect::<Vec<_>>(), "-"),
            None => {
                let mut p: Vec<&str> = k.split('-').collect();
                let key = p.pop().unwrap_or_default();
                (p, key)
            }
        };
        if mac && CTRL_IS_MAIN.load(std::sync::atomic::Ordering::Relaxed) {
            mods.iter_mut().filter(|m| **m == "ctrl").for_each(|m| *m = "cmd");
        }
        mods.sort_by_key(|m| ["ctrl", "alt", "shift", "cmd"].iter().position(|x| x == m));
        let name = |m: &str| match (m, mac) {
            ("ctrl", true) => "⌃".to_string(),
            ("alt", true) => "⌥".into(),
            ("shift", true) => "⇧".into(),
            ("cmd", true) => "⌘".into(),
            (m, _) => format!("{}+", title(m)),
        };
        mods.iter().map(|m| name(m)).collect::<String>() + &title(key)
    };
    keys.split(' ').map(one).collect::<Vec<_>>().join(" ")
}

fn title(k: &str) -> String {
    let mut ch = k.chars();
    ch.next().map(|f| f.to_uppercase().chain(ch).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_pick_in_a_row_of_choices() {
        assert_eq!(choice_key("space", 2, Some(0), 3), Some(2));
        assert_eq!(choice_key("enter", 1, None, 3), Some(1));
        assert_eq!((choice_key("right", 0, Some(1), 3), choice_key("right", 0, Some(2), 3)), (Some(2), Some(2)));
        assert_eq!((choice_key("left", 0, Some(1), 3), choice_key("left", 0, Some(0), 3)), (Some(0), Some(0)));
        assert_eq!((choice_key("home", 1, Some(1), 3), choice_key("end", 1, Some(1), 3)), (Some(0), Some(2)));
        assert_eq!((choice_key("a", 0, Some(0), 3), choice_key("space", 0, None, 0)), (None, None));
    }

    #[test]
    fn keys_open_the_places_of_a_track() {
        let key = |k: &'static str| gpui::KeyDownEvent { keystroke: gpui::Keystroke::parse(k).unwrap(), is_held: false, prefer_character_input: false };
        assert_eq!((track_key(&key("right"), 0, 0, 3), track_key(&key("left"), 0, 0, 3), track_key(&key("end"), 0, 0, 3)), (Some(1), Some(0), Some(2)));
        assert_eq!(track_key(&key("right"), 1, 9, 3), Some(2), "none is open: beside the one with the keyboard");
        assert_eq!((track_key(&key("down"), 0, 0, 3), track_key(&key("enter"), 0, 0, 3), track_key(&key("ctrl-right"), 0, 0, 3)), (None, None, None));
    }

    /// Three rows of a list, and a dialog with two buttons that can lie over them.
    struct Rows {
        focus: gpui::FocusHandle,
        over: gpui::FocusHandle,
        dialog: bool,
        heard: Vec<&'static str>,
    }

    impl Render for Rows {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let t = Theme::new(Default::default(), None);
            let over = self.over.clone();
            let part = |name: &'static str, cx: &mut Context<Self>| button(&t, name, name, None, Kind::Quiet, cx.listener(move |r, _, _, _| r.heard.push(name)));
            div().id("rows").size_full().track_focus(&self.focus)
                .on_key_down(cx.listener(|r, e: &gpui::KeyDownEvent, w, cx| if !tab_moves(e, w, cx) && e.keystroke.key == "down" { r.heard.push("window") }))
                .child(part("one", cx)).child(part("two", cx)).child(part("three", cx))
                .when(self.dialog, |d| d.child(div().id("over").track_focus(&self.over).on_key_down(move |e, w, cx| _ = stay_within(&over, e, w, cx)).child(part("yes", cx)).child(part("no", cx))))
        }
    }

    fn enter(cx: &mut gpui::VisualTestContext) {
        cx.simulate_keystrokes("enter");
        cx.simulate_event(gpui::KeyUpEvent { keystroke: gpui::Keystroke::parse("enter").unwrap() });
        cx.run_until_parked();
    }

    /// Up and Down walk a list once the keyboard is in it, and Enter presses the row. On the window itself an arrow stays
    /// the window's, and in a dialog neither Tab nor an arrow gets out.
    #[gpui::test]
    fn arrows_walk_a_list_and_stay_in_a_dialog(cx: &mut gpui::TestAppContext) {
        let (rows, cx) = cx.add_window_view(|window, cx| {
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            Rows { focus, over: cx.focus_handle(), dialog: false, heard: vec![] }
        });
        cx.run_until_parked();
        let heard = |cx: &mut gpui::VisualTestContext| rows.update(cx, |r, _| std::mem::take(&mut r.heard));
        let press = |cx: &mut gpui::VisualTestContext, keys: &str| for k in keys.split(' ') {
            cx.simulate_keystrokes(k);
            cx.run_until_parked();
        };
        press(cx, "down");
        assert_eq!(heard(cx), ["window"], "nothing of the list has the keyboard yet");
        press(cx, "tab down down");
        enter(cx);
        press(cx, "up");
        enter(cx);
        assert_eq!(heard(cx), ["three", "two"]);

        rows.update_in(cx, |r, w, cx| {
            r.dialog = true;
            w.focus(&r.over, cx);
            cx.notify();
        });
        cx.run_until_parked();
        press(cx, "tab");
        enter(cx);
        press(cx, "tab");
        enter(cx);
        press(cx, "tab");
        enter(cx);
        press(cx, "left");
        enter(cx);
        assert_eq!(heard(cx), ["yes", "no", "yes", "no"], "round, and never to the list behind");
    }

    const LOOKS: &[(&str, &str)] = &[("light", "Light"), ("dark", "Dark"), ("system", "Like this computer")];

    struct Row(std::rc::Rc<std::cell::RefCell<&'static str>>);

    impl Render for Row {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (now, set) = (*self.0.borrow(), self.0.clone());
            let t = Theme::new(Default::default(), None);
            div().size_full().child(choice(&t, "look", LOOKS, now, move |v, _, _| *set.borrow_mut() = v))
        }
    }

    /// The light and dark switch of Settings answers the keyboard, not only the mouse: Tab reaches a choice, Space and
    /// Enter pick it, the arrows move the choice.
    #[gpui::test]
    fn a_choice_is_picked_with_the_keyboard(cx: &mut gpui::TestAppContext) {
        let now = std::rc::Rc::new(std::cell::RefCell::new("light"));
        let (_, cx) = cx.add_window_view(|_, _| Row(now.clone()));
        cx.run_until_parked();
        // Tab, as tab_moves does: to the first choice, then the second.
        cx.update(|w, cx| w.focus_next(cx));
        cx.update(|w, cx| w.focus_next(cx));
        cx.run_until_parked();
        cx.simulate_keystrokes("space");
        assert_eq!(*now.borrow(), "dark", "Space picks the choice that has the focus");
        // Drawn again, as an app does after a setting changed.
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        cx.simulate_keystrokes("right");
        assert_eq!(*now.borrow(), "system", "an arrow moves the choice");
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        cx.simulate_keystrokes("left");
        assert_eq!(*now.borrow(), "dark");
    }

    /// A window as the apps have it: a button, a text box, a code box and a button that can go away.
    struct Page {
        focus: gpui::FocusHandle,
        line: gpui::Entity<crate::input::Input>,
        code: gpui::Entity<crate::area::Area>,
        last: bool,
        heard: Vec<String>,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let t = Theme::new(Default::default(), None);
            div().id("page").size_full().track_focus(&self.focus)
                .on_key_down(cx.listener(|p, e: &gpui::KeyDownEvent, w, cx| if !tab_moves(e, w, cx) { p.heard.push(e.keystroke.key.clone()) }))
                .child(button(&t, "first", "First", None, Kind::Quiet, cx.listener(|p, _, _, _| p.heard.push("first".into()))))
                .child(self.line.clone())
                .child(self.code.clone())
                .when(self.last, |d| d.child(icon_button(&t, "last", "x", "Last", false, |_, _, _| {})))
        }
    }

    /// Tab goes on and Shift+Tab goes back, round at the ends. In a code box Tab still types. When the part that has the
    /// keyboard goes away, the window has it again.
    #[gpui::test]
    fn tab_moves_through_the_window_and_types_in_a_code_box(cx: &mut gpui::TestAppContext) {
        let (page, cx) = cx.add_window_view(|window, cx| {
            let t = Theme::new(Default::default(), None);
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            keep_focus(&focus, window, cx);
            let line = cx.new(|cx| crate::input::Input::new("a value", t.clone(), cx));
            let code = cx.new(|cx| crate::area::Area::new("", "", crate::area::Tongue::Python, t, cx));
            Page { focus, line, code, last: true, heard: vec![] }
        });
        cx.run_until_parked();
        let press = |cx: &mut gpui::VisualTestContext, keys: &str| {
            cx.simulate_keystrokes(keys);
            cx.run_until_parked();
        };
        let in_line = |cx: &mut gpui::VisualTestContext| cx.update(|w, cx| gpui::Focusable::focus_handle(page.read(cx).line.read(cx), cx).is_focused(w));
        let at_home = |cx: &mut gpui::VisualTestContext| cx.update(|w, cx| page.read(cx).focus.is_focused(w));

        // The first button, which Enter presses when it comes up.
        press(cx, "tab");
        assert!(!at_home(cx) && !in_line(cx), "Tab reaches the button");
        press(cx, "enter");
        cx.simulate_event(gpui::KeyUpEvent { keystroke: gpui::Keystroke::parse("enter").unwrap() });
        assert!(page.read_with(cx, |p, _| p.heard.iter().any(|h| h == "first")), "Enter presses it");
        press(cx, "tab");
        assert!(in_line(cx), "then the text box");
        press(cx, "shift-tab");
        assert!(!in_line(cx), "and back to the button");
        press(cx, "tab tab");
        assert!(!in_line(cx), "on to the last button, past the code box");
        press(cx, "tab tab");
        assert!(in_line(cx), "round, and to the text box again");

        // In the code box Tab is typed, and Shift+Tab takes it out.
        let code = page.read_with(cx, |p, _| p.code.clone());
        let in_code = |cx: &mut gpui::VisualTestContext| cx.update(|w, cx| gpui::Focusable::focus_handle(code.read(cx), cx).is_focused(w));
        cx.update(|w, cx| gpui::Focusable::focus_handle(code.read(cx), cx).focus(w, cx));
        cx.run_until_parked();
        press(cx, "tab");
        assert_eq!(code.read_with(cx, |a, _| a.text().to_string()), "    ");
        assert!(in_code(cx), "Tab stays in the code box");
        press(cx, "shift-tab");
        assert_eq!(code.read_with(cx, |a, _| a.text().to_string()), "");
        assert!(in_code(cx));

        // The last button has the keyboard and goes away: the window hears the next key.
        cx.update(|w, cx| w.focus_next(cx));
        cx.run_until_parked();
        assert!(!in_code(cx) && !at_home(cx));
        page.update(cx, |p, cx| {
            p.last = false;
            cx.notify();
        });
        cx.run_until_parked();
        assert!(at_home(cx), "the window has the keyboard again");
        press(cx, "f5");
        assert_eq!(page.read_with(cx, |p, _| p.heard.last().cloned()).as_deref(), Some("f5"));
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn keys_read_like_a_keyboard() {
        assert_eq!(key_text("ctrl-shift-k"), "Ctrl+Shift+K");
        assert_eq!(key_text("shift-alt-down"), "Alt+Shift+Down");
        assert_eq!(key_text("ctrl-k ctrl-s"), "Ctrl+K Ctrl+S");
        assert_eq!(key_text("f5"), "F5");
    }
}

/// The icon and its colour for a file name, so a tree can be read at a glance.
pub fn file_icon(t: &Theme, name: &str) -> (&'static str, Hsla) {
    let light = t.mode == quarter_shell::theme::Mode::Light;
    let pick = |l: &str, d: &str| c(if light { l } else { d });
    let lower = name.to_lowercase();
    let ext = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    match (lower.as_str(), ext) {
        ("makefile" | "justfile" | "cmakelists.txt", _) | (_, "mk" | "cmake" | "gradle") => ("hammer", pick("#a64b00", "#f0b272")),
        (".gitignore" | ".gitattributes" | ".gitmodules", _) => ("git-branch", pick("#c2410c", "#f5a27a")),
        ("cargo.lock" | "package-lock.json" | "pnpm-lock.yaml" | "uv.lock" | "yarn.lock", _) => ("lock", c(t.ink_3)),
        ("cargo.toml" | "package.json" | "pyproject.toml" | "go.mod", _) => ("package", pick("#a64b00", "#f0b272")),
        (_, "rs") => ("file-code", pick("#b4532a", "#f0a07a")),
        (_, "c" | "cpp" | "cc") => ("file-code", pick("#0d5bde", "#6ea2f7")),
        (_, "h" | "hpp") => ("file-code", pick("#6b3fa0", "#c9a7ff")),
        (_, "py") => ("file-code", pick("#2f6f3e", "#8fd19e")),
        (_, "js" | "jsx" | "mjs" | "ts" | "tsx") => ("file-code", pick("#8a6100", "#f3c969")),
        (_, "v" | "sv" | "vhd" | "vhdl" | "s" | "asm" | "kicad_sch" | "kicad_pcb") => ("cpu", pick("#0b6e74", "#6fd0c8")),
        (_, "go" | "java" | "kt" | "swift" | "rb" | "php" | "sh" | "bash" | "html" | "css" | "scss" | "sql") => ("file-code", pick("#0b6e74", "#6fd0c8")),
        (_, "json" | "toml" | "yaml" | "yml" | "xml" | "ini" | "cfg") => ("braces", c(t.ink_3)),
        (_, "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "ico") => ("image", pick("#8a3a8f", "#dba0e0")),
        (_, "db" | "sqlite" | "csv" | "parquet") => ("database", pick("#0b6e74", "#6fd0c8")),
        (_, "md" | "txt" | "pdf" | "rst") => ("file-text", c(t.ink_3)),
        _ => ("file", c(t.ink_3)),
    }
}
