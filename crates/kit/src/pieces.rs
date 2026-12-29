//! The pieces of the calm look: floating pills, grey cards that lift, icon tiles, the icon-only rail at the left, the
//! side panel at the right with its segmented track and its lists by day. Sizes, radii and colours come from
//! `tokens.json`. No borders, ever: spacing, a soft fill or a soft shadow separates things.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Local, NaiveDate};
use gpui::{AnimationExt, AnyElement, App, ClickEvent, Div, ElementId, FontWeight, Role, SharedString, Stateful, Window, div, prelude::*, px};
use quarter_shell::theme::Theme;

use crate::FollowsFocus;
use crate::look::{c, float_shadow, icon, reach, tip, track_moves};
use crate::scale;
use crate::tokens::{colour, tokens};

/// A white pill that floats on a soft wide shadow: an icon and a word, for the actions at the top of a view.
pub fn pill(t: &Theme, id: impl Into<ElementId>, label: impl Into<SharedString>, icon_name: &str, on: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    let label = label.into();
    let (bg, fill, hover) = (c(colour(t, "pill")), c(colour(t, "fill")), c(t.surface_hover));
    reach(t, div().id(id))
        .role(Role::Button)
        .aria_label(label.clone())
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .h(px(tokens().pill))
        .pl(px(12.))
        .pr(px(14.))
        .rounded_full()
        .bg(bg)
        .shadow(float_shadow(t))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(fill))
        .text_color(c(t.ink))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .child(icon(icon_name, 16., c(t.ink_2)))
        .child(label)
        .on_click(on)
}

/// A card of the light grey fill. With `lift`, it turns to the pill colour and rises on its shadow under the pointer.
pub fn fill_card(t: &Theme, id: impl Into<ElementId>, lift: bool) -> Stateful<Div> {
    let k = tokens();
    let (up, shadow) = (c(colour(t, "pill")), float_shadow(t));
    div().id(id).flex().flex_col().bg(c(colour(t, "fill"))).rounded(px(k.radius_card)).overflow_hidden().when(lift, move |d| d.cursor_pointer().hover(move |s| s.bg(up).shadow(shadow.clone())))
}

/// A 40 px tile of the grey fill with a line icon in it, at the head of a row.
pub fn icon_tile(t: &Theme, name: &str) -> Div {
    let k = tokens();
    div().flex().flex_none().items_center().justify_center().size(px(k.tile)).rounded(px(k.radius_tile)).bg(c(colour(t, "fill"))).child(icon(name, 20., c(t.ink)))
}

/// One place of the rail: an 18 px icon in a 30 px round, as Kernel's strip has it. The place that is open sits in a
/// soft grey circle. Every app's rail is made of these, so no app's rail is wider or its icons bigger.
pub fn rail_item(t: &Theme, id: impl Into<ElementId>, name: &str, words: impl Into<SharedString>, on: bool, click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    let (words, theme) = (words.into(), t.clone());
    let (fill, hover) = (c(colour(t, "fill")), c(t.surface_hover));
    reach(t, div().id(id))
        .role(Role::Tab)
        .aria_label(words.clone())
        .aria_selected(on)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(tokens().rail_item))
        .rounded_full()
        .cursor_pointer()
        .when(on, |d| d.bg(fill))
        .when(!on, |d| d.hover(move |s| s.bg(hover)))
        .active(move |s| s.bg(fill))
        .child(icon(name, RAIL_ICON, if on { c(t.ink) } else { c(colour(t, "icon")) }))
        .tooltip(move |_, cx| tip(words.clone(), &theme, cx))
        .on_click(click)
}

/// The size of an icon on the rail and on every icon button: Kernel's.
pub const RAIL_ICON: f32 = 18.;

/// The icon-only rail at the left, slim as Kernel's strip: the places of the app, and at the foot what is always there.
/// It lies on the window's own grey, with no line beside it. The app's mark is not here: it is in the title bar, once
/// per screen.
pub fn rail(t: &Theme, top: impl IntoIterator<Item = AnyElement>, foot: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .items_center()
        .w(px(tokens().rail))
        .h_full()
        .py(px(scale::S1))
        .gap(px(scale::S1))
        .bg(c(t.app_bg))
        .children(top)
        .child(div().flex_1())
        .children(foot)
}

/// A track of icons, one of them on a white pill: the tabs of a side panel. `at` is where the pill is, in places from
/// the left; give it a [`crate::Glide`]'s value and it slides.
pub fn segments(t: &Theme, id: impl Into<ElementId>, items: &[(&'static str, &'static str)], on: usize, at: f32, pick: impl Fn(usize, &mut Window, &mut App) + Clone + 'static) -> Stateful<Div> {
    const W: f32 = 44.;
    const H: f32 = 30.;
    let (theme, n) = (t.clone(), items.len());
    div()
        .id(id)
        .role(Role::TabList)
        .relative()
        .flex()
        .flex_none()
        .p(px(3.))
        .rounded_full()
        .bg(c(colour(t, "fill")))
        .child(div().absolute().top(px(3.)).left(px(3. + at * W)).w(px(W)).h(px(H)).rounded_full().bg(c(colour(t, "pill"))).shadow(float_shadow(t)))
        .children(items.iter().enumerate().map(move |(i, (name, words))| {
            let (pick, keys, theme, words) = (pick.clone(), pick.clone(), theme.clone(), SharedString::from(*words));
            reach(&theme, div().id(SharedString::from(format!("segment {words}"))))
                .role(Role::Tab)
                .aria_label(words.clone())
                .aria_selected(i == on)
                .flex()
                .items_center()
                .justify_center()
                .w(px(W))
                .h(px(H))
                .rounded_full()
                .cursor_pointer()
                .child(icon(name, 17., c(if i == on { theme.ink } else { theme.ink_3 })))
                .tooltip(move |_, cx| tip(words.clone(), &theme, cx))
                .on_key_down(move |e, w, cx| track_moves(e, i, on, n, w, cx, |to, w, cx| keys(to, w, cx)))
                .on_click(move |_, w, cx| pick(i, w, cx))
        }))
}

/// The side panel at the right: a title, a segmented track, and what is in it. It slides in when it is shown.
pub fn side_panel(t: &Theme, id: impl Into<ElementId>, title: impl Into<SharedString>, track: impl IntoElement, body: impl IntoElement) -> AnyElement {
    let panel = div()
        .flex()
        .flex_col()
        .flex_none()
        .overflow_hidden()
        .h_full()
        .min_h_0()
        .bg(c(t.surface))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(scale::S3))
                .px(px(scale::S5))
                .pt(px(scale::S5))
                .pb(px(scale::S4))
                .child(div().flex_1().min_w_0().text_size(px(scale::HEAD)).font_weight(FontWeight::SEMIBOLD).child(title.into())),
        )
        .child(div().flex().flex_none().px(px(scale::S5)).pb(px(scale::S4)).child(track))
        .child(body);
    crate::motion::slide_in(panel, id, tokens().side)
}

/// The bold head of a day that folds its rows away.
pub fn day_head(t: &Theme, id: impl Into<ElementId>, day: impl Into<SharedString>, open: bool, fold: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    let day = day.into();
    reach(t, div().id(id))
        .role(Role::Button)
        .aria_label(day.clone())
        .aria_expanded(open)
        .flex()
        .flex_none()
        .items_center()
        .gap_1p5()
        .h(px(30.))
        .cursor_pointer()
        .text_size(px(scale::LABEL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(c(t.ink_2))
        .child(day)
        .child(icon(if open { "chevron-down" } else { "chevron-right" }, 12., c(t.ink_3)))
        .on_click(fold)
}

/// A row of a list: an icon tile, a bold title over a grey line, and a small time at the right.
pub fn list_row(t: &Theme, id: impl Into<ElementId>, icon_name: &str, title: impl Into<SharedString>, line: impl Into<SharedString>, time: impl Into<SharedString>) -> Stateful<Div> {
    let title = title.into();
    let hover = c(t.surface_hover);
    reach(t, div().id(id))
        .role(Role::ListItem)
        .aria_label(title.clone())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(scale::S3))
        .p(px(8.))
        .mx(px(-8.))
        .rounded(px(14.))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(icon_tile(t, icon_name))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(div().truncate().font_weight(FontWeight::MEDIUM).child(title))
                .child(div().truncate().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(line.into())),
        )
        .child(div().flex_none().self_start().pt(px(2.)).text_size(px(scale::NOTE)).text_color(c(t.ink_3)).child(time.into()))
}

/// A soft rounded card of a calm grid: an icon tile, a bold title over a grey line, and a small time at the top right.
/// The grey fill; it turns white and lifts under the pointer. Two fit the start page's column side by side.
pub fn info_card(t: &Theme, id: impl Into<ElementId>, icon_name: &str, title: impl Into<SharedString>, line: impl Into<SharedString>, time: impl Into<SharedString>) -> Stateful<Div> {
    let title = title.into();
    reach(t, fill_card(t, id, true))
        .role(Role::Button)
        .aria_label(title.clone())
        .flex_row()
        .flex_none()
        .items_center()
        .gap(px(scale::S3))
        .flex_1()
        .min_w(px(280.))
        .max_w(px(420.))
        .p(px(scale::S3))
        .child(icon_tile(t, icon_name).bg(c(colour(t, "pill"))))
        .child(div().flex().flex_col().flex_1().min_w_0().child(div().truncate().font_weight(FontWeight::SEMIBOLD).child(title)).child(div().truncate().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(line.into())))
        .child(div().flex_none().self_start().text_size(px(scale::NOTE)).text_color(c(t.ink_3)).child(time.into()))
}

/// A history by day as a calm timeline: a day head, then each event as a dot in its colour, a bold title, a grey line and
/// a small time. No line joins the dots: room does (no borders, ever). `days` are newest first.
pub fn timeline(t: &Theme, days: Vec<(String, Vec<Event>)>) -> Div {
    div().flex().flex_col().gap(px(scale::S4)).children(days.into_iter().map(|(day, events)| {
        let day_id = day.clone();
        div().flex().flex_col()
            .child(div().pb(px(scale::S2)).text_size(px(scale::LABEL)).font_weight(FontWeight::MEDIUM).text_color(c(t.ink_2)).child(day))
            .children(events.into_iter().enumerate().map(|(i, e)| {
                let (hover, fill) = (c(t.surface_hover), c(colour(t, "fill")));
                let (pick, sel) = (e.pick.clone(), e.selected);
                div().id(e.id.clone().unwrap_or_else(|| SharedString::from(format!("event {day_id} {i}")))).role(Role::ListItem).aria_label(e.title.clone()).aria_selected(sel).flex().items_start().gap(px(scale::S3)).py(px(6.)).px(px(scale::S2)).mx(px(-scale::S2)).rounded(px(10.))
                    .when(sel, move |d| d.bg(fill))
                    .when_some(pick, move |d, pick| reach(t, d).cursor_pointer().when(!sel, move |d| d.hover(move |h| h.bg(hover))).on_click(move |_, w, cx| pick(w, cx)))
                    .child(div().flex_none().mt(px(5.)).size(px(8.)).rounded_full().bg(c(e.ink.unwrap_or(t.ink_3))))
                    .child(div().flex().flex_col().flex_1().min_w_0().child(div().font_weight(FontWeight::MEDIUM).child(e.title)).when(!e.line.is_empty(), |d| d.child(div().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(e.line))))
                    .child(div().flex_none().text_size(px(scale::NOTE)).text_color(c(t.ink_3)).child(e.time))
                    .into_any_element()
            }))
            .into_any_element()
    }))
}

/// One event of a [`timeline`]. `ink` is the dot's colour, or the quiet grey. With `pick`, the row can be pressed; the
/// `selected` one sits on the grey fill.
pub struct Event {
    pub title: SharedString,
    pub line: SharedString,
    pub time: SharedString,
    pub ink: Option<&'static str>,
    pub id: Option<SharedString>,
    pub selected: bool,
    pub pick: Option<std::rc::Rc<dyn Fn(&mut Window, &mut App)>>,
}

impl Event {
    pub fn new(title: impl Into<SharedString>, line: impl Into<SharedString>, time: impl Into<SharedString>) -> Event {
        Event { title: title.into(), line: line.into(), time: time.into(), ink: None, id: None, selected: false, pick: None }
    }
}

/// A search box as one very round white pill on the soft shadow, a search icon at its left. `input` is the app's text box.
pub fn search_pill(t: &Theme, input: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(scale::S2))
        .h(px(40.))
        .px(px(scale::S4))
        .rounded_full()
        .bg(c(colour(t, "pill")))
        .shadow(float_shadow(t))
        .child(icon("search", 17., c(t.ink_3)))
        .child(div().flex_1().min_w_0().child(input))
}

/// What a day is called in a list: Today, Yesterday, a weekday in the last week, else its date.
pub fn day_name(day: NaiveDate, today: NaiveDate) -> String {
    let back = (today - day).num_days();
    match back {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=6 => day.format("%A").to_string(),
        _ if day.year() == today.year() => day.format("%-d %B").to_string(),
        _ => day.format("%-d %B %Y").to_string(),
    }
}

/// Things by the day they belong to, newest day first, and newest first in a day.
pub fn by_day<T>(mut items: Vec<(T, DateTime<Local>)>) -> Vec<(NaiveDate, Vec<(T, DateTime<Local>)>)> {
    items.sort_by(|a, b| b.1.cmp(&a.1));
    let mut out: Vec<(NaiveDate, Vec<(T, DateTime<Local>)>)> = vec![];
    for (x, when) in items {
        let d = when.date_naive();
        match out.last_mut() {
            Some((day, list)) if *day == d => list.push((x, when)),
            _ => out.push((d, vec![(x, when)])),
        }
    }
    out
}

/// "14:05" for today, the short date otherwise, for the right end of a row.
pub fn short_time(when: DateTime<Local>, today: NaiveDate) -> String {
    if when.date_naive() == today { when.format("%H:%M").to_string() } else { when.format("%-d %b").to_string() }
}

thread_local! {
    /// The windows whose start page shows the examples, and the days folded away in a list of recent files.
    static EXAMPLES: RefCell<HashSet<gpui::WindowId>> = Default::default();
    static FOLDED: RefCell<HashSet<String>> = Default::default();
}

/// Does this window's start page show the examples, behind their place on the rail?
pub fn examples_shown(window: &Window) -> bool {
    EXAMPLES.with(|e| e.borrow().contains(&window.window_handle().window_id()))
}

/// Shows the examples on this window's start page, or the start again.
pub fn show_examples(window: &mut Window, on: bool) {
    let id = window.window_handle().window_id();
    EXAMPLES.with(|e| if on { e.borrow_mut().insert(id) } else { e.borrow_mut().remove(&id) });
    window.refresh();
}

/// A card for an example or a tool: an icon tile, a bold title and a grey line, on the grey fill, lifting under the pointer.
pub fn tile_card(t: &Theme, id: impl Into<ElementId>, title: impl Into<SharedString>, about: impl Into<SharedString>, icon_name: &str) -> Stateful<Div> {
    let title = title.into();
    reach(t, fill_card(t, id, true))
        .role(Role::Button)
        .aria_label(title.clone())
        .flex_row()
        .flex_none()
        .items_start()
        .gap(px(scale::S3))
        .flex_1()
        .min_w(px(280.))
        .max_w(px(420.))
        .p(px(scale::S4))
        .child(icon_tile(t, icon_name).bg(c(colour(t, "pill"))))
        .child(div().flex_1().min_w_0().child(div().truncate().font_weight(FontWeight::SEMIBOLD).child(title)).child(div().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(about.into())))
}

/// A track of words on the grey fill, the open one on a white pill that slides: Curves, Rows, Spectrum. Each place is
/// `width` wide; `at` is where the pill is, in places from the left (a [`crate::Glide`]'s value makes it slide).
pub fn text_segments(t: &Theme, id: impl Into<ElementId>, items: &[&'static str], on: usize, at: f32, width: f32, pick: impl Fn(usize, &mut Window, &mut App) + Clone + 'static) -> Stateful<Div> {
    text_segments_sized(t, id, items, &vec![width; items.len()], scale::LABEL, on, at, pick)
}

/// The same track with a width of its own for each word, for a strip whose words would not all fit at one width.
#[allow(clippy::too_many_arguments)]
pub fn text_segments_sized(t: &Theme, id: impl Into<ElementId>, items: &[&'static str], widths: &[f32], text: f32, on: usize, at: f32, pick: impl Fn(usize, &mut Window, &mut App) + Clone + 'static) -> Stateful<Div> {
    // The pill slides: between two words it is between their places and their widths.
    let (lo, part) = (at.max(0.).floor() as usize, at.max(0.).fract());
    let of = |i: usize| widths.get(i.min(widths.len().saturating_sub(1))).copied().unwrap_or(0.);
    let left = widths.iter().take(lo).sum::<f32>() + part * of(lo);
    let wide = of(lo) + part * (of(lo + 1) - of(lo));
    const H: f32 = 28.;
    let n = items.len();
    div()
        .id(id)
        .role(Role::TabList)
        .relative()
        .flex()
        .flex_none()
        .self_start()
        .p(px(3.))
        .rounded_full()
        .bg(c(colour(t, "fill")))
        // With `on` past the end, nothing is chosen and there is no pill.
        .when(on < items.len(), |d| d.child(div().absolute().top(px(3.)).left(px(3. + left)).w(px(wide)).h(px(H)).rounded_full().bg(c(colour(t, "pill"))).shadow(float_shadow(t))))
        .children(items.iter().enumerate().map(|(i, words)| {
            let (pick, keys) = (pick.clone(), pick.clone());
            reach(t, div().id(SharedString::from(format!("segment {words}"))))
                .debug_selector(move || format!("segment {words}"))
                .role(Role::Tab)
                .aria_label(*words)
                .aria_selected(i == on)
                .flex()
                .items_center()
                .justify_center()
                .w(px(of(i)))
                .h(px(H))
                .rounded_full()
                .cursor_pointer()
                .text_size(px(text))
                .text_color(c(if i == on { t.ink } else { t.ink_2 }))
                .when(i == on, |d| d.font_weight(FontWeight::MEDIUM))
                .child(*words)
                .on_key_down(move |e, w, cx| track_moves(e, i, on, n, w, cx, |to, w, cx| keys(to, w, cx)))
                .on_click(move |_, w, cx| pick(i, w, cx))
        }))
}

/// A note that floats up from the bottom: a white pill on the soft shadow, an icon, the words, maybe an action ("Undo",
/// "Open"), and a close. Put it in a `relative` parent; the id must be new each time, so it rises in once.
pub fn toast(t: &Theme, id: impl Into<ElementId>, icon_name: &str, words: impl Into<SharedString>, action: Option<(&'static str, Box<dyn Fn(&mut Window, &mut App)>)>, close: Option<Box<dyn Fn(&mut Window, &mut App)>>) -> AnyElement {
    let pill = note_pill(t, icon_name, words.into(), action, close, crate::look::Kind::Quiet);
    let place = div().absolute().left_0().right_0().bottom(px(scale::S5)).flex().justify_center().child(pill);
    if crate::motion::less() {
        return place.into_any_element();
    }
    place.with_animation(id, gpui::Animation::new(tokens().slow).with_easing(crate::tokens::ease), |d, x| d.opacity(x).bottom(px(scale::S5 - (1. - x) * 16.))).into_any_element()
}

/// The same note in a row of its own: it takes its room in the layout and lies over nothing. For a window where what a
/// floating note would hide is being read or typed, as in a code editor. Put it in a column, under what it must not cover.
pub fn toast_row(t: &Theme, id: impl Into<ElementId>, icon_name: &str, words: impl Into<SharedString>, action: Option<(&'static str, Box<dyn Fn(&mut Window, &mut App)>)>, close: Option<Box<dyn Fn(&mut Window, &mut App)>>) -> AnyElement {
    let pill = note_pill(t, icon_name, words.into(), action, close, crate::look::Kind::Quiet);
    let row = div().flex().flex_none().justify_center().px(px(scale::S2)).pb(px(scale::S2)).child(pill.min_w_0());
    if crate::motion::less() {
        return row.into_any_element();
    }
    row.with_animation(id, gpui::Animation::new(tokens().slow).with_easing(crate::tokens::ease), |d, x| d.opacity(x)).into_any_element()
}

/// The white pill of a note.
fn note_pill(t: &Theme, icon_name: &str, words: SharedString, action: Option<(&'static str, Box<dyn Fn(&mut Window, &mut App)>)>, close: Option<Box<dyn Fn(&mut Window, &mut App)>>, kind: crate::look::Kind) -> gpui::Div {
    let words: SharedString = crate::hands::plain_words(&words).into();
    let copy = (icon_name == "alert").then(|| crate::hands::copy_button(t, &words));
    div()
        .debug_selector(|| "toast".into())
        .flex()
        .items_center()
        .gap(px(scale::S3))
        .max_w(px(640.))
        .min_h(px(44.))
        .py(px(scale::S2))
        .pl(px(scale::S4))
        .pr(px(scale::S2))
        .rounded(px(22.))
        .bg(c(colour(t, "pill")))
        .shadow(float_shadow(t))
        .child(icon(icon_name, 17., c(t.ink_2)))
        // The whole sentence, on as many lines as it needs: the end of an error says what to do about it.
        .child(div().flex_1().min_w_0().line_height(gpui::relative(1.4)).child(words))
        .children(copy)
        .when_some(action, |d, (label, act)| d.child(crate::look::button(t, "toast-action", label, None, kind, move |_, w, cx| act(w, cx))))
        .when_some(close, |d, close| d.child(crate::look::icon_button(t, "toast-close", "x", "Close", false, move |_, w, cx| close(w, cx))))
}

/// The same note in a row of its own, for one that stays until it is answered: it covers nothing. `insist` gives it a
/// tinted ground and a filled button, for a press that is waiting for the answer. A new id makes it come in again.
pub fn toast_bar(t: &Theme, id: impl Into<ElementId>, icon_name: &str, words: impl Into<SharedString>, action: (&'static str, Box<dyn Fn(&mut Window, &mut App)>), close: Box<dyn Fn(&mut Window, &mut App)>, insist: bool) -> AnyElement {
    let kind = if insist { crate::look::Kind::Primary } else { crate::look::Kind::Quiet };
    let pill = note_pill(t, icon_name, words.into(), Some(action), Some(close), kind).when(insist, |d| d.bg(c(t.action_soft)));
    let place = div().flex().flex_none().justify_center().py(px(scale::S2)).child(pill);
    if crate::motion::less() {
        return place.into_any_element();
    }
    place.with_animation(id, gpui::Animation::new(tokens().slow).with_easing(crate::tokens::ease), |d, x| d.opacity(x)).into_any_element()
}

/// One button of a [`tool_pill`]: a 32 px round with an 18 px icon; the tool in use sits in a grey circle.
pub fn tool(t: &Theme, id: impl Into<ElementId>, name: &str, words: impl Into<SharedString>, on: bool, click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    crate::look::icon_button(t, id, name, words, on, click).size(px(32.))
}

/// A floating pill of tools over a canvas: bottom centre, 16 px up, 44 high, white on the soft shadow. `groups` are
/// separated by 10 px of room, never a line. Put it in a `relative` parent.
pub fn tool_pill(t: &Theme, groups: Vec<Vec<AnyElement>>) -> Div {
    let pill = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.))
        .h(px(44.))
        .px(px(6.))
        .rounded_full()
        .bg(c(colour(t, "pill")))
        .shadow(float_shadow(t))
        .children(groups.into_iter().map(|g| div().flex().items_center().gap(px(2.)).children(g).into_any_element()));
    div().absolute().left_0().right_0().bottom(px(scale::S4)).flex().justify_center().child(pill)
}

/// A text field: 32 high, radius 10, the grey fill, a unit in grey at the right. With the caret in it, it turns white on
/// the soft shadow. No ring for the mouse. `focused` says whether the caret is in it.
pub fn field(t: &Theme, input: impl IntoElement, unit: &str, focused: bool) -> Div {
    div()
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .h(px(32.))
        .px(px(10.))
        .rounded(px(10.))
        .when(!focused, |d| d.bg(c(colour(t, "fill"))))
        .when(focused, |d| d.bg(c(colour(t, "pill"))).shadow(float_shadow(t)))
        .child(div().flex_1().min_w_0().child(input))
        .when(!unit.is_empty(), |d| d.child(div().flex_none().pl_1().text_color(c(t.ink_3)).child(unit.to_string())))
}

/// How long good news stays before it leaves by itself. Problems stay until they are closed.
pub const TOAST_STAYS: std::time::Duration = std::time::Duration::from_secs(6);

/// Lets a toast leave by itself after [`TOAST_STAYS`]: `still` says whether the same toast is still shown (another may have
/// taken its place), and `clear` takes it away. Call it when good news is shown; not for an error.
pub fn leave_after<T: 'static>(cx: &mut gpui::Context<T>, still: impl Fn(&T) -> bool + 'static, clear: impl FnOnce(&mut T, &mut gpui::Context<T>) + 'static) {
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(TOAST_STAYS).await;
        this.update(cx, |s, cx| {
            if still(s) {
                clear(s, cx);
                cx.notify();
            }
        })
        .ok();
    })
    .detach();
}

/// A choice chip: grey fill, the accent's soft tint when it is on. No border.
pub fn chip(t: &Theme, id: impl Into<ElementId>, words: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    let words = words.into();
    let (fill, soft, hover) = (c(colour(t, "fill")), c(t.accent_soft), c(colour(t, "fill_hover")));
    reach(t, div().id(id))
        .role(Role::CheckBox)
        .aria_label(words.clone())
        .aria_selected(on)
        .flex()
        .flex_none()
        .items_center()
        .h(px(28.))
        .px(px(scale::S3))
        .rounded_full()
        .cursor_pointer()
        .text_color(c(if on { t.accent_ink } else { t.ink }))
        .bg(if on { soft } else { fill })
        .when(!on, move |d| d.hover(move |h| h.bg(hover)))
        .child(words)
}

/// A round check: a grey circle, filled with the accent and a white tick when it is on. No border.
pub fn check(t: &Theme, on: bool) -> Div {
    div().flex().flex_none().items_center().justify_center().size(px(18.)).rounded_full().bg(c(if on { t.accent } else { colour(t, "fill_hover") })).when(on, |d| d.child(icon("check", 12., gpui::white())))
}

/// A round radio: a grey circle, with an accent dot on a white ring when it is chosen. No border.
pub fn radio(t: &Theme, on: bool) -> Div {
    div().flex().flex_none().items_center().justify_center().size(px(18.)).rounded_full().bg(c(if on { t.accent } else { colour(t, "fill_hover") })).when(on, |d| d.child(div().size(px(7.)).rounded_full().bg(gpui::white())))
}

/// The head of a table: a grey fill, small grey words, round ends. Cells are `(width, element)`; a width of 0 takes the rest.
pub fn table_head(t: &Theme, cells: impl IntoIterator<Item = (f32, AnyElement)>) -> Div {
    div().flex().flex_none().items_center().h(px(30.)).rounded(px(8.)).bg(c(colour(t, "fill"))).text_size(px(scale::LABEL)).text_color(c(t.ink_2)).font_weight(FontWeight::MEDIUM).children(cells.into_iter().map(|(w, e)| cell(w).child(e).into_any_element()))
}

/// A row of a table: every second row on a faint fill, no line between them.
pub fn table_row(t: &Theme, i: usize, cells: impl IntoIterator<Item = (f32, AnyElement)>) -> Div {
    let zebra = c(t.surface_sunken);
    div().flex().flex_none().items_center().min_h(px(30.)).rounded(px(8.)).when(i % 2 == 1, move |d| d.bg(zebra)).children(cells.into_iter().map(|(w, e)| cell(w).child(e).into_any_element()))
}

fn cell(w: f32) -> Div {
    let d = div().px(px(scale::S3)).min_w_0().truncate();
    if w > 0. { d.flex_none().w(px(w)) } else { d.flex_1() }
}

/// The mark of the column a table is sorted by.
pub fn sorted(t: &Theme, rising: bool) -> gpui::Svg {
    icon(if rising { "chevron-up" } else { "chevron-down" }, 12., c(t.ink_2))
}

/// A grey placeholder that breathes while what goes there is loading. Still for a person who asked for less motion.
pub fn shimmer(t: &Theme, id: impl Into<ElementId>, w: f32, h: f32) -> AnyElement {
    let block = div().w(px(w)).h(px(h)).rounded(px(tokens().radius_tile)).bg(c(colour(t, "fill")));
    if crate::motion::less() {
        return block.into_any_element();
    }
    block
        .with_animation(id, gpui::Animation::new(std::time::Duration::from_millis(1100)).repeat().with_easing(gpui::pulsating_between(0.45, 1.)), |d, x| d.opacity(x))
        .into_any_element()
}

/// A heading of a page, and one of a group of cards.
pub fn page_title(t: &Theme, text: impl Into<SharedString>) -> Div {
    let _ = t;
    div().text_size(px(scale::HEAD)).font_weight(FontWeight::SEMIBOLD).child(text.into())
}

pub fn group_title(t: &Theme, text: impl Into<SharedString>) -> Div {
    let _ = t;
    div().pt(px(32.)).pb(px(12.)).text_size(px(scale::TITLE)).font_weight(FontWeight::SEMIBOLD).child(text.into())
}

/// The recent files, by day, each day folding away. `kind` gives a file's icon and what it is; `open` opens it.
pub fn recent_by_day(t: &Theme, files: &[PathBuf], kind: impl Fn(&Path) -> (&'static str, String), open: impl Fn(PathBuf, &mut Window, &mut App) + Clone + 'static) -> AnyElement {
    let today = Local::now().date_naive();
    let found: Vec<(PathBuf, DateTime<Local>)> = files.iter().filter_map(|f| Some((f.clone(), std::fs::metadata(f).ok()?.modified().ok()?.into()))).take(24).collect();
    if found.is_empty() {
        return div().pt(px(8.)).text_color(c(t.ink_2)).child("Files you open or save are listed here, by day.").into_any_element();
    }
    let mut rows: Vec<AnyElement> = vec![];
    for (n, (day, list)) in by_day(found).into_iter().enumerate() {
        let name = day_name(day, today);
        let folded = FOLDED.with(|f| f.borrow().contains(&name));
        let key = name.clone();
        rows.push(day_head(t, ("recent-day", n), name, !folded, move |_, w, _| {
            FOLDED.with(|f| {
                let mut f = f.borrow_mut();
                if !f.remove(&key) {
                    f.insert(key.clone());
                }
            });
            w.refresh();
        }).into_any_element());
        if folded {
            continue;
        }
        let mut group: Vec<AnyElement> = vec![];
        for (i, (f, when)) in list.into_iter().enumerate() {
            let (mark, what) = kind(&f);
            let title = f.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
            let (open, theme, full) = (open.clone(), t.clone(), SharedString::from(f.display().to_string()));
            group.push(
                info_card(t, SharedString::from(format!("recent {n} {i}")), mark, title, format!("{what} in {}", short_place(&f)), short_time(when, today))
                    .tooltip(move |_, cx| tip(full.clone(), &theme, cx))
                    .on_click(move |_, w, cx| open(f.clone(), w, cx))
                    .into_any_element(),
            );
        }
        rows.push(crate::motion::open_in(div().flex().flex_wrap().gap(px(scale::S3)).children(group), SharedString::from(format!("recent-open {}", day))));
        rows.push(div().h(px(12.)).into_any_element());
    }
    div().flex().flex_col().children(rows).into_any_element()
}

/// Where a file is, short: its last two folders, as "rocket/board", or "rocket\board" on Windows. The whole path is in the
/// tooltip.
pub fn short_place(f: &Path) -> String {
    let folders: Vec<String> = f.parent().into_iter().flat_map(|p| p.components()).filter_map(|c| match c {
        std::path::Component::Normal(n) => Some(n.to_string_lossy().into_owned()),
        _ => None,
    }).collect();
    folders[folders.len().saturating_sub(2)..].join(std::path::MAIN_SEPARATOR_STR)
}

/// The calm middle of a start page: a title, the New and Open actions, and the recent files.
pub fn welcome(t: &Theme, actions: impl IntoIterator<Item = AnyElement>, recent: AnyElement) -> crate::follow::Follow {
    welcome_with(t, "", actions, recent)
}

/// [`welcome`] with one grey line under the title.
pub fn welcome_with(t: &Theme, line: &str, actions: impl IntoIterator<Item = AnyElement>, recent: AnyElement) -> crate::follow::Follow {
    div().id("start").flex().flex_col().flex_1().min_w_0().min_h_0().overflow_y_scroll().follows_focus().items_center().px(px(40.)).pt(px(64.)).pb(px(40.)).child(
        div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(640.))
            .child(div().pb(px(scale::S5)).child(crate::brand::lockup(t, crate::brand::HEAD)))
            .child(div().text_size(px(scale::DISPLAY)).font_weight(FontWeight::SEMIBOLD).child("Start"))
            .when(!line.is_empty(), |d| d.child(div().pt(px(6.)).text_color(c(t.ink_2)).child(line.to_string())))
            .child(div().pt(px(scale::S5)).flex().flex_wrap().gap(px(10.)).children(actions))
            .children(crate::start_menu::line(t))
            .child(div().pt(px(48.)).pb(px(8.)).text_size(px(scale::LABEL)).font_weight(FontWeight::MEDIUM).text_color(c(t.ink_2)).child("Recent"))
            .child(recent),
    )
}

/// A page of examples behind the rail: a title, a line, and what the app puts under it.
pub fn examples_page(t: &Theme, line: impl Into<SharedString>, body: impl IntoElement) -> crate::follow::Follow {
    examples_page_titled(t, "Examples", line, body)
}

/// [`examples_page`] with a title of the app's own, as Kernel's Learn.
pub fn examples_page_titled(t: &Theme, title: &str, line: impl Into<SharedString>, body: impl IntoElement) -> crate::follow::Follow {
    div().id("examples").flex().flex_col().flex_1().min_w_0().min_h_0().overflow_y_scroll().follows_focus().px(px(40.)).pt(px(32.)).pb(px(40.))
        .child(page_title(t, title.to_string()))
        .child(div().pt(px(4.)).pb(px(8.)).text_color(c(t.ink_2)).child(line.into()))
        .child(body)
}

/// The one rail of every screen of an app, as Kernel has it: Start and Examples, the app's own `tools`, what is open now
/// (its sign and its name) when that is not the start, and Settings at the foot. `home` is whether the start page is
/// shown; `to` goes there, with the examples when its flag is true, and asks first about work that is not saved.
#[allow(clippy::too_many_arguments)]
pub fn app_rail(
    t: &Theme,
    window: &Window,
    home: bool,
    tools: Vec<AnyElement>,
    open: Option<(&str, SharedString)>,
    to: impl Fn(bool, &mut Window, &mut App) + Clone + 'static,
    settings: impl Fn(&mut Window, &mut App) + 'static,
) -> Div {
    let shown = examples_shown(window);
    let (to_start, to_examples) = (to.clone(), to);
    let mut top = vec![
        rail_item(t, "rail-start", "house", "Start", home && !shown, move |_, w, cx| {
            show_examples(w, false);
            to_start(false, w, cx);
        })
        .into_any_element(),
        rail_item(t, "rail-examples", "layout-grid", "Examples", home && shown, move |_, w, cx| {
            show_examples(w, true);
            to_examples(true, w, cx);
        })
        .into_any_element(),
    ];
    if !tools.is_empty() {
        // Places above, tools below, with room between.
        top.push(div().h(px(scale::S3)).into_any_element());
        top.extend(tools);
    }
    if let Some((name, words)) = open.filter(|_| !home) {
        top.push(div().h(px(scale::S3)).into_any_element());
        top.push(rail_item(t, "rail-open", name, words, true, |_, _, _| {}).into_any_element());
    }
    let foot = rail_item(t, "rail-settings", "settings", "Settings", false, move |_, w, cx| settings(w, cx)).into_any_element();
    rail(t, top, [foot])
}

/// A whole start page: the rail of [`app_rail`] with the app's own `tools`, and either the calm start or the examples.
pub fn start_page(t: &Theme, window: &Window, tools: Vec<AnyElement>, settings: impl Fn(&mut Window, &mut App) + 'static, start: impl IntoElement, examples: impl IntoElement) -> Div {
    let main = if examples_shown(window) { examples.into_any_element() } else { start.into_any_element() };
    div().flex().flex_1().min_h_0().w_full().bg(c(t.bg)).child(app_rail(t, window, true, tools, None, |_, w, _| w.refresh(), settings)).child(main)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn days_are_named_as_a_person_says_them() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 16).unwrap();
        assert_eq!(day_name(today, today), "Today");
        assert_eq!(day_name(today.pred_opt().unwrap(), today), "Yesterday");
        assert_eq!(day_name(NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(), today), "Saturday");
        assert_eq!(day_name(NaiveDate::from_ymd_opt(2026, 11, 2).unwrap(), today), "2 November");
        assert_eq!(day_name(NaiveDate::from_ymd_opt(2025, 11, 2).unwrap(), today), "2 November 2025");
    }

    struct Note(Option<&'static str>);

    /// Good news leaves by itself after six seconds, and not before; a newer note is not taken away by an older timer.
    #[gpui::test]
    fn a_toast_leaves_after_six_seconds(cx: &mut gpui::TestAppContext) {
        let n = cx.new(|_| Note(Some("Saved")));
        n.update(cx, |_, cx| leave_after(cx, |s: &Note| s.0 == Some("Saved"), |s, _| s.0 = None));
        cx.executor().advance_clock(TOAST_STAYS - std::time::Duration::from_millis(100));
        cx.run_until_parked();
        assert_eq!(n.read_with(cx, |s, _| s.0), Some("Saved"), "not before six seconds");
        cx.executor().advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();
        assert_eq!(n.read_with(cx, |s, _| s.0), None);
        n.update(cx, |s, cx| {
            s.0 = Some("Copied");
            leave_after(cx, |s: &Note| s.0 == Some("Saved"), |s, _| s.0 = None);
        });
        cx.executor().advance_clock(TOAST_STAYS * 2);
        cx.run_until_parked();
        assert_eq!(n.read_with(cx, |s, _| s.0), Some("Copied"), "an old timer leaves a new note alone");
    }

    #[test]
    fn a_place_is_its_last_two_folders() {
        let sep = std::path::MAIN_SEPARATOR_STR;
        assert_eq!(short_place(Path::new("/home/worker/kernel/w/apps/hub/start/rocket/board/battery.asc")), format!("rocket{sep}board"));
        assert_eq!(short_place(Path::new("/board/battery.asc")), "board");
        assert_eq!(short_place(Path::new("battery.asc")), "");
        assert_eq!(short_place(Path::new("C:/Users/m/Docs/quad/hw/fc.kicad_sch")), format!("quad{sep}hw"));
    }

    #[test]
    fn things_are_grouped_by_day_newest_first() {
        let at = |d: u32, h: u32| Local.with_ymd_and_hms(2026, 12, d, h, 0, 0).unwrap();
        let g = by_day(vec![("a", at(14, 9)), ("b", at(16, 8)), ("c", at(16, 15)), ("d", at(14, 20))]);
        let names: Vec<Vec<&str>> = g.iter().map(|(_, l)| l.iter().map(|x| x.0).collect()).collect();
        assert_eq!(names, vec![vec!["c", "b"], vec!["d", "a"]]);
        assert_eq!(short_time(at(16, 15), at(16, 15).date_naive()), "15:00");
    }
}
