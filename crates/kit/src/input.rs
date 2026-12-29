//! One line of text: the box in Find anything, Search and Find. It takes typed text through the system's
//! input method, so accents and other scripts work.

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Element, ElementId, ElementInputHandler, Entity, EntityInputHandler,
    EventEmitter, FocusHandle, Focusable, GlobalElementId, InspectorElementId, KeyDownEvent, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, Pixels, Point, ShapedLine, SharedString, Style, TextRun, UTF16Selection, Window, div,
    fill, point, prelude::*, px, relative, size,
};

use crate::area::sideways;
use crate::hands::{Do, Turn, asked, menu_asked, menu_key, word_at};
use crate::look::c;
use quarter_shell::theme::Theme;

pub enum InputEvent {
    Changed,
    Enter { shift: bool },
    Escape,
    Up,
    Down,
}

pub struct Input {
    pub focus: FocusHandle,
    text: String,
    hint: SharedString,
    sel: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    line: Option<ShapedLine>,
    bounds: Option<Bounds<Pixels>>,
    dragging: bool,
    /// How far a text that is longer than the box is moved to the left, so that the cursor is in sight.
    moved: Pixels,
    /// The texts before, each with the place of the cursor and whether letters were typed one after the other from there.
    undo: Vec<(String, usize, bool)>,
    redo: Vec<(String, usize, bool)>,
    /// Where the letter that was typed last ended.
    ended: usize,
    /// The menu under the right mouse button is open here, with the keyboard at this row.
    menu: Option<(Point<Pixels>, Option<usize>)>,
    pub theme: Theme,
}

impl EventEmitter<InputEvent> for Input {}

impl Focusable for Input {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

pub(crate) fn before(s: &str, at: usize) -> usize {
    s[..at].char_indices().next_back().map(|(i, _)| i).unwrap_or(0)
}

pub(crate) fn after(s: &str, at: usize) -> usize {
    s[at..].chars().next().map(|ch| at + ch.len_utf8()).unwrap_or(s.len())
}

pub(crate) fn word_before(s: &str, at: usize) -> usize {
    let t = s[..at].trim_end();
    let word = t.chars().rev().take_while(|ch| ch.is_alphanumeric() || *ch == '_').map(char::len_utf8).sum::<usize>();
    // A sign such as a bracket is a step of its own.
    if word > 0 { t.len() - word } else { before(t, t.len()) }
}

pub(crate) fn word_after(s: &str, at: usize) -> usize {
    let skip = s[at..].len() - s[at..].trim_start().len();
    let from = at + skip;
    s[from..].char_indices().find(|(_, ch)| !ch.is_alphanumeric() && *ch != '_').map(|(i, _)| if i == 0 { after(s, from) } else { from + i }).unwrap_or(s.len())
}

impl Input {
    pub fn new(hint: &str, theme: Theme, cx: &mut Context<Self>) -> Self {
        Input { focus: cx.focus_handle().tab_stop(true), text: String::new(), hint: hint.to_string().into(), sel: 0..0, reversed: false, marked: None, line: None, bounds: None, dragging: false, moved: px(0.), undo: vec![], redo: vec![], ended: usize::MAX, menu: None, theme }
    }

    /// The menu of the right mouse button is open, and has the arrow keys.
    pub fn menu_open(&self) -> bool {
        self.menu.is_some()
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Puts text in and selects it, so typing replaces it.
    /// What a screen reader or UI automation sets: the text, as if it was typed, and the app hears it changed.
    pub fn set_by_automation(&mut self, text: &str, cx: &mut Context<Self>) {
        self.set(text, cx);
        self.sel = self.text.len()..self.text.len();
        cx.emit(InputEvent::Changed);
    }

    pub fn set(&mut self, text: &str, cx: &mut Context<Self>) {
        self.text = text.lines().next().unwrap_or_default().to_string();
        self.sel = 0..self.text.len();
        self.reversed = false;
        self.marked = None;
        // It is another text now, and what was typed into the one before is no step of it.
        (self.undo, self.redo, self.ended) = (vec![], vec![], usize::MAX);
        cx.notify();
    }

    pub fn to_end(&mut self, cx: &mut Context<Self>) {
        self.go(self.text.len(), false, cx);
    }

    fn head(&self) -> usize {
        if self.reversed { self.sel.start } else { self.sel.end }
    }

    fn go(&mut self, to: usize, extend: bool, cx: &mut Context<Self>) {
        if extend {
            let anchor = if self.reversed { self.sel.end } else { self.sel.start };
            self.reversed = to < anchor;
            self.sel = anchor.min(to)..anchor.max(to);
        } else {
            self.sel = to..to;
            self.reversed = false;
        }
        cx.notify();
    }

    fn put(&mut self, range: Range<usize>, new: &str, cx: &mut Context<Self>) {
        let new: String = new.chars().filter(|ch| !ch.is_control()).collect();
        // Letters one after the other are one step back. Letters that are still being composed are none of their own.
        let letter = self.marked.is_some() || (new.chars().count() == 1 && range.is_empty());
        if !(letter && (self.marked.is_some() || self.ended == range.start) && self.undo.last().is_some_and(|u| u.2)) {
            self.undo.push((self.text.clone(), self.sel.end, letter));
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
        }
        self.ended = if letter { range.start + new.len() } else { usize::MAX };
        self.redo.clear();
        self.text.replace_range(range.clone(), &new);
        let at = range.start + new.len();
        self.sel = at..at;
        self.reversed = false;
        self.marked = None;
        cx.emit(InputEvent::Changed);
        cx.notify();
    }

    /// One step back, or forward again.
    fn back(&mut self, again: bool, cx: &mut Context<Self>) {
        let (from, to) = if again { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let Some((text, at, _)) = from.pop() else { return };
        to.push((std::mem::replace(&mut self.text, text), self.sel.end, false));
        let at = (0..=at.min(self.text.len())).rev().find(|i| self.text.is_char_boundary(*i)).unwrap_or(0);
        (self.sel, self.reversed, self.marked, self.ended) = (at..at, false, None, usize::MAX);
        cx.emit(InputEvent::Changed);
        cx.notify();
    }

    /// Does it, or says that there is nothing here to do it with: then the key is the app's.
    fn run(&mut self, what: Do, cx: &mut Context<Self>) -> bool {
        match what {
            // Whoever took back the last step of this field does not mean the drawing with the next press.
            Do::Undo if self.undo.is_empty() => return !self.redo.is_empty(),
            Do::Redo if self.redo.is_empty() => return !self.undo.is_empty(),
            Do::Undo | Do::Redo => self.back(what == Do::Redo, cx),
            Do::All => {
                (self.sel, self.reversed) = (0..self.text.len(), false);
                cx.notify();
            }
            // A field keeps the key also with nothing picked: the app would copy or cut something else.
            Do::Copy | Do::Cut if self.sel.is_empty() => {}
            Do::Copy | Do::Cut => {
                cx.write_to_clipboard(ClipboardItem::new_string(self.text[self.sel.clone()].to_string()));
                if what == Do::Cut {
                    self.put(self.sel.clone(), "", cx);
                }
            }
            Do::Paste => {
                if let Some(x) = cx.read_from_clipboard().and_then(|i| i.text()) {
                    // A line copied from a table or a terminal often begins with an empty one.
                    self.put(self.sel.clone(), x.lines().find(|l| !l.trim().is_empty()).unwrap_or_default(), cx);
                }
            }
        }
        true
    }

    /// The rows of the menu, and whether each can be done now.
    fn can(&self) -> [(Do, bool); 5] {
        let some = !self.sel.is_empty();
        [(Do::Undo, !self.undo.is_empty()), (Do::Cut, some), (Do::Copy, some), (Do::Paste, true), (Do::All, !self.text.is_empty())]
    }

    /// The place under the cursor, for a menu that no pointer opened.
    fn under_cursor(&self) -> Option<Point<Pixels>> {
        let (b, l) = (self.bounds?, self.line.as_ref()?);
        Some(point(b.left() + l.x_for_index(self.head()) - self.moved, b.bottom()))
    }

    fn key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some((at, on)) = self.menu.take() {
            cx.notify();
            match menu_key(&e.keystroke, &self.can(), on) {
                Some(Turn::To(i)) => {
                    self.menu = Some((at, Some(i)));
                    return cx.stop_propagation();
                }
                Some(Turn::Pick(what)) => {
                    self.run(what, cx);
                    return cx.stop_propagation();
                }
                Some(Turn::Shut) => return cx.stop_propagation(),
                None => {}
            }
        }
        if menu_asked(&e.keystroke)
            && let Some(at) = self.under_cursor()
        {
            self.menu = Some((at, self.can().iter().position(|r| r.1)));
            cx.notify();
            return cx.stop_propagation();
        }
        if let Some(what) = asked(&e.keystroke) {
            if self.run(what, cx) {
                cx.stop_propagation();
            }
            return;
        }
        let m = e.keystroke.modifiers;
        let line = cfg!(target_os = "macos") && m.platform;
        let word = if cfg!(target_os = "macos") { m.alt } else { m.control };
        let (t, head) = (self.text.clone(), self.head());
        match e.keystroke.key.as_str() {
            "enter" => cx.emit(InputEvent::Enter { shift: m.shift }),
            "escape" => cx.emit(InputEvent::Escape),
            "up" => cx.emit(InputEvent::Up),
            "down" => cx.emit(InputEvent::Down),
            "left" if line => self.go(0, m.shift, cx),
            "right" if line => self.go(t.len(), m.shift, cx),
            "left" if !m.shift && !self.sel.is_empty() => self.go(self.sel.start, false, cx),
            "right" if !m.shift && !self.sel.is_empty() => self.go(self.sel.end, false, cx),
            "left" => self.go(if word { word_before(&t, head) } else { before(&t, head) }, m.shift, cx),
            "right" => self.go(if word { word_after(&t, head) } else { after(&t, head) }, m.shift, cx),
            "home" => self.go(0, m.shift, cx),
            "end" => self.go(t.len(), m.shift, cx),
            "backspace" => {
                let r = if self.sel.is_empty() { (if word { word_before(&t, head) } else { before(&t, head) })..head } else { self.sel.clone() };
                self.put(r, "", cx);
            }
            "delete" => {
                let r = if self.sel.is_empty() { head..(if word { word_after(&t, head) } else { after(&t, head) }) } else { self.sel.clone() };
                self.put(r, "", cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn at(&self, p: Point<Pixels>) -> usize {
        match (&self.bounds, &self.line) {
            (Some(b), Some(l)) if !self.text.is_empty() => l.closest_index_for_x(p.x - b.left() + self.moved),
            _ => 0,
        }
    }

    fn u16_to(&self, at: usize) -> usize {
        let mut n = 0;
        for (i, ch) in self.text.char_indices() {
            if n >= at {
                return i;
            }
            n += ch.len_utf16();
        }
        self.text.len()
    }

    fn to_u16(&self, at: usize) -> usize {
        self.text[..at].encode_utf16().count()
    }
}

impl EntityInputHandler for Input {
    fn text_for_range(&mut self, r: Range<usize>, actual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let r = self.u16_to(r.start)..self.u16_to(r.end);
        actual.replace(self.to_u16(r.start)..self.to_u16(r.end));
        Some(self.text[r].to_string())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.to_u16(self.sel.start)..self.to_u16(self.sel.end), reversed: self.reversed })
    }

    fn set_selected_text_range(&mut self, r: Range<usize>, _: &mut Window, cx: &mut Context<Self>) {
        self.sel = self.u16_to(r.start)..self.u16_to(r.end);
        self.reversed = false;
        cx.notify();
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.to_u16(self.text.len()))
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|r| self.to_u16(r.start)..self.to_u16(r.end))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked = None;
    }

    fn replace_text_in_range(&mut self, r: Option<Range<usize>>, new: &str, _: &mut Window, cx: &mut Context<Self>) {
        let r = r.map(|r| self.u16_to(r.start)..self.u16_to(r.end)).or(self.marked.clone()).unwrap_or(self.sel.clone());
        self.put(r, new, cx);
    }

    fn replace_and_mark_text_in_range(&mut self, r: Option<Range<usize>>, new: &str, sel: Option<Range<usize>>, w: &mut Window, cx: &mut Context<Self>) {
        let r = r.map(|r| self.u16_to(r.start)..self.u16_to(r.end)).or(self.marked.clone()).unwrap_or(self.sel.clone());
        let start = r.start;
        self.replace_text_in_range(Some(self.to_u16(r.start)..self.to_u16(r.end)), new, w, cx);
        self.marked = (!new.is_empty()).then(|| start..start + new.len());
        if let Some(s) = sel {
            let base = self.to_u16(start);
            self.sel = self.u16_to(base + s.start)..self.u16_to(base + s.end);
        }
    }

    fn bounds_for_range(&mut self, r: Range<usize>, b: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let l = self.line.as_ref()?;
        let (a, z) = (self.u16_to(r.start), self.u16_to(r.end));
        let left = b.left() - self.moved;
        Some(Bounds::from_corners(point(left + l.x_for_index(a), b.top()), point(left + l.x_for_index(z), b.bottom())))
    }

    fn selection_bounds_for_range(&mut self, r: Range<usize>, b: Bounds<Pixels>, w: &mut Window, cx: &mut Context<Self>) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(r, b, w, cx).into_iter().collect()
    }

    fn character_index_for_point(&mut self, p: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.to_u16(self.at(p)))
    }
}

struct Line(Entity<Input>);

impl Element for Line {
    type RequestLayoutState = ();
    type PrepaintState = Option<ShapedLine>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) -> Self::PrepaintState {
        let i = self.0.read(cx);
        let style = window.text_style();
        let (text, color) = if i.text.is_empty() { (i.hint.clone(), c(i.theme.ink_3)) } else { (i.text.clone().into(), style.color) };
        let run = TextRun { len: text.len(), font: style.font(), color, background_color: None, underline: None, strikethrough: None };
        Some(window.text_system().shape_line(text, style.font_size.to_pixels(window.rem_size()), &[run], None))
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, b: Bounds<Pixels>, _: &mut (), line: &mut Self::PrepaintState, window: &mut Window, cx: &mut App) {
        let Some(line) = line.take() else { return };
        let i = self.0.read(cx);
        let (focus, sel, head, empty) = (i.focus.clone(), i.sel.clone(), i.head(), i.text.is_empty());
        let (blue, soft) = (c(i.theme.action), c(i.theme.action).opacity(0.22));
        window.handle_input(&focus, ElementInputHandler::new(b, self.0.clone()), cx);
        // A text that is longer than the box moves with the cursor. While another box has the keys, its beginning is seen.
        let moved = if empty || !focus.is_focused(window) { px(0.) } else { sideways(line.x_for_index(head), i.moved.min((line.width + px(2.) - b.size.width).max(px(0.))), b.size.width) };
        let left = b.left() - moved;
        let x = |at: usize| if empty { b.left() } else { left + line.x_for_index(at) };
        // The pointer is heard outside the box too, until its button is let go.
        let me = self.0.clone();
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
            if phase.capture() && me.read(cx).dragging {
                me.update(cx, |i, cx| if e.pressed_button == Some(MouseButton::Left) { i.go(i.at(e.position), true, cx) } else { i.dragging = false });
            }
        });
        // Another box has the keys: what is picked here is of no use now.
        if !sel.is_empty() && focus.is_focused(window) {
            window.paint_quad(fill(Bounds::from_corners(point(x(sel.start), b.top()), point(x(sel.end), b.bottom())), soft));
        }
        line.paint(point(left, b.top()), window.line_height(), gpui::TextAlign::Left, None, window, cx).ok();
        if focus.is_focused(window) {
            window.paint_quad(fill(Bounds::new(point(x(head), b.top() + px(1.)), size(px(1.5), b.size.height - px(2.))), blue));
        }
        self.0.update(cx, |i, _| {
            i.line = Some(line);
            i.moved = moved;
            i.bounds = Some(b);
        });
    }
}

impl Render for Input {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A text field for screen readers and UI automation: named by its hint, with its text as the value. Windows UI
        // Automation and macOS accessibility find it by that name, and can set it as if somebody typed.
        let me = cx.entity().downgrade();
        let menu = self.menu.map(|(at, on)| {
            let me = me.clone();
            crate::hands::menu(&self.theme, at, &self.can(), on, move |what, _, cx| {
                me.update(cx, |i, cx| {
                    i.menu = None;
                    if let Some(w) = what { i.run(w, cx); }
                    cx.notify();
                }).ok();
            })
        });
        div()
            .id(("input", cx.entity_id()))
            .role(gpui::Role::TextInput)
            .aria_label(self.hint.clone())
            .aria_placeholder(self.hint.clone())
            .aria_value(SharedString::from(self.text.clone()))
            .on_a11y_action(gpui::AccessibleAction::SetValue, move |data, _, cx| {
                if let Some(gpui::accesskit::ActionData::Value(v)) = data {
                    let v = v.to_string();
                    me.update(cx, |i, cx| i.set_by_automation(&v, cx)).ok();
                }
            })
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .key_context("Input")
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(MouseButton::Left, cx.listener(|i, e: &MouseDownEvent, window, cx| {
                window.focus(&i.focus, cx);
                i.menu = None;
                i.dragging = e.click_count == 1;
                match e.click_count {
                    1 => i.go(i.at(e.position), e.modifiers.shift, cx),
                    n => {
                        let (from, to) = if n == 2 { word_at(&i.text, i.at(e.position)) } else { (0, i.text.len()) };
                        (i.sel, i.reversed) = (from..to, false);
                        cx.notify();
                    }
                }
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(|i, e: &MouseDownEvent, window, cx| {
                window.focus(&i.focus, cx);
                let at = i.at(e.position);
                // What is picked stays picked under the pointer.
                if !(i.sel.start <= at && at <= i.sel.end) {
                    i.go(at, false, cx);
                }
                i.menu = Some((e.position, None));
                cx.stop_propagation();
                cx.notify();
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|i, _, _, _| i.dragging = false))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|i, _, _, _| i.dragging = false))
            .child(crate::follow::Spot)
            .child(Line(cx.entity()))
            .children(menu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A form as the apps make them: a field and a button.
    struct Form {
        serial: Entity<Input>,
        heard: std::rc::Rc<std::cell::Cell<usize>>,
    }

    impl Render for Form {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let t = Theme::new(Default::default(), None);
            div().size_full().flex().flex_col().child(self.serial.clone()).child(crate::look::button(&t, "hand-over", "Hand over", None, crate::look::Kind::Quiet, |_, _, _| {}))
        }
    }

    fn nodes(json: &str) -> Vec<serde_json::Value> {
        let v: serde_json::Value = serde_json::from_str(json).unwrap();
        let all = v.get("nodes").and_then(|n| n.as_object()).cloned().unwrap_or_default();
        all.values().filter_map(|n| n.get("aria").cloned()).collect()
    }

    /// Everything of the kit that can be pressed has a role and so a node for screen readers and UI automation, and
    /// every text field has its role and name: the same promise, for the parts that no window test draws.
    #[test]
    fn every_pressed_part_and_field_of_the_kit_is_named() {
        let sources: [(&str, &str); 26] = [
            ("account.rs", include_str!("account.rs")),
            ("alive.rs", include_str!("alive.rs")),
            ("area.rs", include_str!("area.rs")),
            ("assets.rs", include_str!("assets.rs")),
            ("chart.rs", include_str!("chart.rs")),
            ("crash.rs", include_str!("crash.rs")),
            ("disk.rs", include_str!("disk.rs")),
            ("dock.rs", include_str!("dock.rs")),
            ("everywhere.rs", include_str!("everywhere.rs")),
            ("input.rs", include_str!("input.rs")),
            ("look.rs", include_str!("look.rs")),
            ("menu.rs", include_str!("menu.rs")),
            ("motion.rs", include_str!("motion.rs")),
            ("part.rs", include_str!("part.rs")),
            ("plan.rs", include_str!("plan.rs")),
            ("report.rs", include_str!("report.rs")),
            ("scale.rs", include_str!("scale.rs")),
            ("scroll.rs", include_str!("scroll.rs")),
            ("settings.rs", include_str!("settings.rs")),
            ("solid.rs", include_str!("solid.rs")),
            ("status.rs", include_str!("status.rs")),
            ("tabs.rs", include_str!("tabs.rs")),
            ("titlebar.rs", include_str!("titlebar.rs")),
            ("versions.rs", include_str!("versions.rs")),
            ("waves.rs", include_str!("waves.rs")),
            ("work.rs", include_str!("work.rs")),
        ];
        for (name, src) in sources {
            let src = src.split("#[cfg(test)]").next().unwrap();
            for part in src.split("div().id(").skip(1) {
                if let Some(at) = part.find(".on_click(") {
                    let head: String = part.chars().take(120).collect();
                    assert!(part[..at].contains(".role("), "{name}: pressed with no role: div().id({head}");
                }
            }
        }
        assert!(include_str!("input.rs").contains(".role(gpui::Role::TextInput)") && include_str!("area.rs").contains(".role(Role::MultilineTextInput)"));
    }

    /// Screen readers and UI automation (Windows UI Automation, macOS accessibility) find a field by its name and role,
    /// read its text, and can set it; a button by its name. Before, the field was a plain box with no node at all.
    #[gpui::test]
    fn a_field_and_a_button_can_be_found_and_set_by_automation(cx: &mut gpui::TestAppContext) {
        let heard = std::rc::Rc::new(std::cell::Cell::new(0));
        let h = heard.clone();
        let (form, cx) = cx.add_window_view(move |_, cx| {
            let serial = cx.new(|cx| Input::new("Serial, such as SN-0003", Theme::new(Default::default(), None), cx));
            let h2 = h.clone();
            cx.subscribe(&serial, move |_: &mut Form, _, e, _| if matches!(e, InputEvent::Changed) { h2.set(h2.get() + 1) }).detach();
            Form { serial, heard: h }
        });
        cx.simulate_accessibility_activation();
        form.update(cx, |f, cx| f.serial.update(cx, |i, cx| i.set("SN-0001", cx)));
        cx.run_until_parked();
        let json = cx.update(|w, _| w.debug_a11y_tree_json()).expect("an accessibility tree");
        let all = nodes(&json);
        let field = all.iter().find(|n| n["role"] == "TextInput").unwrap_or_else(|| panic!("no text field in {json}"));
        assert_eq!(field["label"], "Serial, such as SN-0003");
        assert_eq!(field["value"], "SN-0001");
        let acts = field["on_action"].as_array().cloned().unwrap_or_default();
        assert!(acts.iter().any(|a| a == "SetValue") && acts.iter().any(|a| a == "Focus"), "{field}");
        let button = all.iter().find(|n| n["role"] == "Button" && n["label"] == "Hand over").unwrap_or_else(|| panic!("no button in {json}"));
        assert!(button["on_action"].as_array().is_some_and(|a| a.iter().any(|x| x == "Click")), "{button}");
        // What automation sets is as if it was typed: the app hears it.
        form.update(cx, |f, cx| f.serial.update(cx, |i, cx| i.set_by_automation("SN-0002", cx)));
        cx.run_until_parked();
        assert_eq!(form.update(cx, |f, cx| f.serial.read(cx).text().to_string()), "SN-0002");
        assert_eq!(form.update(cx, |f, _| f.heard.get()), 1);
        assert_eq!(heard.get(), 1);
    }

    struct One(Entity<Input>);
    impl Render for One {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().p(px(20.)).child(div().w(px(120.)).flex().debug_selector(|| "box".into()).child(self.0.clone()))
        }
    }

    fn one(cx: &mut gpui::TestAppContext) -> (Entity<Input>, &mut gpui::VisualTestContext) {
        let (page, cx) = cx.add_window_view(|_, cx| One(cx.new(|cx| Input::new("a value", Theme::new(Default::default(), None), cx))));
        let i = page.read_with(cx, |p, _| p.0.clone());
        cx.update(|w, cx| i.read(cx).focus.clone().focus(w, cx));
        cx.simulate_resize(size(px(600.), px(300.)));
        cx.run_until_parked();
        (i, cx)
    }

    /// Undo in a field was the undo of the whole drawing (the key went on to the app), and Shift+Insert did nothing.
    #[gpui::test]
    fn a_field_has_steps_back_and_the_older_clipboard_keys(cx: &mut gpui::TestAppContext) {
        let (i, cx) = one(cx);
        let text = |cx: &mut gpui::VisualTestContext| i.read_with(cx, |i, _| i.text().to_string());
        cx.simulate_input("12");
        cx.write_to_clipboard(ClipboardItem::new_string("\n 5 mm\nnext".into()));
        cx.simulate_keystrokes("shift-insert");
        assert_eq!(text(cx), "12 5 mm");
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(text(cx), "12");
        cx.simulate_keystrokes("ctrl-z");
        assert_eq!(text(cx), "");
        cx.simulate_keystrokes("ctrl-shift-z ctrl-y");
        assert_eq!(text(cx), "12 5 mm");
        cx.simulate_keystrokes("ctrl-a shift-delete");
        assert_eq!(text(cx), "");
        assert_eq!(cx.read_from_clipboard().and_then(|i| i.text()).as_deref(), Some("12 5 mm"));
    }

    /// The cursor stays in sight at the end of a text that is longer than the box, and a press lands on the letter that is seen.
    #[gpui::test]
    fn a_long_text_moves_with_the_cursor(cx: &mut gpui::TestAppContext) {
        let (i, cx) = one(cx);
        let long = "a long path that is much wider than its box /one/two/three/four/five.csv";
        cx.simulate_input(long);
        cx.run_until_parked();
        let b = cx.debug_bounds("box").unwrap();
        let place = |i: &Input| (i.line.as_ref().unwrap().x_for_index(i.head()) - i.moved, i.moved);
        let (x, moved) = i.read_with(cx, |i, _| place(i));
        assert!(x >= px(0.) && x <= b.size.width && moved > px(0.), "the cursor is at {x:?} of {:?}, moved {moved:?}", b.size.width);
        cx.simulate_click(point(b.right() - px(4.), b.center().y), gpui::Modifiers::default());
        assert!(i.read_with(cx, |i, _| i.head()) > long.len() - 8, "a press near the right edge is near the end");
        cx.simulate_keystrokes("home");
        cx.run_until_parked();
        assert_eq!(i.read_with(cx, |i, _| place(i)), (px(0.), px(0.)));
    }

    /// A double press picks the word and not all, a pull goes on outside the box, and the right button has a menu.
    #[gpui::test]
    fn the_mouse_in_a_field(cx: &mut gpui::TestAppContext) {
        let (i, cx) = one(cx);
        cx.simulate_input("ab -12.5 mm");
        cx.run_until_parked();
        let b = cx.debug_bounds("box").unwrap();
        let picked = |cx: &mut gpui::VisualTestContext| i.read_with(cx, |i, _| i.text()[i.sel.clone()].to_string());
        // Where the sixth letter is seen: the text is a little wider than the box, so it has moved.
        let seen = |cx: &mut gpui::VisualTestContext| point(b.left() + i.read_with(cx, |i, _| i.line.as_ref().unwrap().x_for_index(5) - i.moved), b.center().y);
        let down = |cx: &mut gpui::VisualTestContext, click_count| {
            let position = seen(cx);
            cx.simulate_event(MouseDownEvent { position, button: MouseButton::Left, modifiers: Default::default(), click_count, first_mouse: false });
            cx.run_until_parked();
        };
        down(cx, 2);
        assert_eq!(picked(cx), "-12.5");
        down(cx, 3);
        assert_eq!(picked(cx), "ab -12.5 mm");
        down(cx, 1);
        cx.simulate_mouse_move(point(b.left() - px(15.), b.bottom() + px(90.)), MouseButton::Left, gpui::Modifiers::default());
        assert_eq!(picked(cx), "ab -1");
        cx.simulate_mouse_up(b.center(), MouseButton::Left, gpui::Modifiers::default());
        cx.simulate_mouse_down(point(b.left() + px(3.), b.center().y), MouseButton::Right, gpui::Modifiers::default());
        cx.run_until_parked();
        let row = cx.debug_bounds("text-menu Cut").expect("a menu with Cut");
        cx.simulate_click(row.center(), gpui::Modifiers::default());
        cx.run_until_parked();
        assert_eq!(i.read_with(cx, |i, _| i.text().to_string()), "2.5 mm");
        assert!(cx.debug_bounds("text-menu Cut").is_none(), "the menu closes");
    }

    /// The same menu without a mouse: Shift+F10 opens it at the cursor, the arrows go over it, Enter does it.
    #[gpui::test]
    fn the_menu_of_a_field_by_the_keyboard(cx: &mut gpui::TestAppContext) {
        let (i, cx) = one(cx);
        cx.simulate_input("abc");
        cx.run_until_parked();
        cx.simulate_keystrokes("shift-f10");
        cx.run_until_parked();
        assert!(cx.debug_bounds("text-menu Cut").is_some(), "the menu opens");
        // Undo, then Paste, as nothing is picked, then Select all.
        cx.simulate_keystrokes("down down enter");
        cx.run_until_parked();
        assert_eq!(i.read_with(cx, |i, _| i.text()[i.sel.clone()].to_string()), "abc");
        assert!(cx.debug_bounds("text-menu Cut").is_none(), "the menu closes");
        cx.simulate_keystrokes("shift-f10 escape");
        cx.run_until_parked();
        assert!(cx.debug_bounds("text-menu Cut").is_none());
        assert_eq!(i.read_with(cx, |i, _| i.text().to_string()), "abc");
    }

    #[test]
    fn steps_land_on_characters_and_words() {
        let s = "let é = foo_bar;";
        assert_eq!(after(s, 4), 6);
        assert_eq!(before(s, 6), 4);
        assert_eq!(word_after(s, 0), 3);
        assert_eq!(&s[word_before(s, s.len() - 1)..], "foo_bar;");
        assert_eq!(word_before("", 0), 0);
        assert_eq!(word_before("   ", 3), 0);
        assert_eq!(word_before("f(", 2), 1);
        assert_eq!(word_after("", 0), 0);
    }
}
