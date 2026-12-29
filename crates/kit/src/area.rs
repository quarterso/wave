//! Several lines of code in a box that grows with them: a question in SQL, a cell of a notebook. For whole files there
//! is Kernel's editor.

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Element, ElementId, ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable, Font, GlobalElementId, Hitbox, HitboxBehavior,
    InspectorElementId, KeyDownEvent, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Role, ScrollEvent, ScrollHandle, ShapedLine, SharedString, Style, TextRun, UTF16Selection, Window, anchored, deferred, div, fill, font, linear_color_stop, linear_gradient, point,
    prelude::*, px, relative, size,
};
use quarter_shell::theme::Theme;

use crate::hands::{Do, Turn, asked, menu_asked, menu_key};
use crate::input::{after, before, word_after, word_before};
use crate::look::c;
use crate::scroll::pill;

/// Between the text and the edge of the box, so that no box around it has to think of it.
const EDGE: Pixels = px(8.);

pub enum AreaEvent {
    Changed,
    /// Ctrl+Enter, or Shift+Enter: work it out.
    Run,
}

/// One thing that can be written in where the cursor is.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub name: String,
    /// What it is, in a few words.
    pub about: String,
    /// The text from here to the cursor gives way to `put`, and the cursor then stands at this place in it.
    pub from: usize,
    pub put: String,
    pub cursor: usize,
}

/// Knows what can stand at a place of a text. The last one says that the person asked, and did not only type.
pub type Offers = Rc<dyn Fn(&str, usize, bool) -> Vec<Offer>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tongue {
    Plain,
    Sql,
    Python,
    /// And SystemVerilog.
    Verilog,
    Vhdl,
    Toml,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sort {
    Word,
    Key,
    Text,
    Number,
    Remark,
}

const SQL: &[&str] = &["select", "from", "where", "group", "by", "order", "limit", "join", "left", "right", "full", "inner", "outer", "cross", "on", "using", "as", "and", "or", "not", "in", "is", "null", "case", "when", "then", "else", "end", "with", "union", "all", "distinct", "having", "between", "like", "asc", "desc", "over", "partition", "create", "table", "view", "insert", "into", "values", "explain", "offset", "exists", "cast", "interval", "true", "false"];
const PYTHON: &[&str] = &["and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield", "None", "True", "False", "match", "case"];

const VERILOG: &[&str] = &["module", "endmodule", "input", "output", "inout", "wire", "reg", "logic", "bit", "integer", "int", "real", "time", "parameter", "localparam", "assign", "always", "always_ff", "always_comb", "always_latch", "initial", "final", "begin", "end", "if", "else", "case", "casez", "casex", "endcase", "default", "for", "while", "repeat", "forever", "posedge", "negedge", "or", "and", "not", "function", "endfunction", "task", "endtask", "generate", "endgenerate", "genvar", "signed", "unsigned", "typedef", "enum", "struct", "union", "packed", "package", "endpackage", "import", "export", "interface", "endinterface", "modport", "assert", "property", "endproperty", "sequence", "endsequence", "cover", "assume", "class", "endclass", "return", "unique", "priority", "fork", "join", "wait", "disable", "automatic", "string", "void"];
const VHDL: &[&str] = &["library", "use", "entity", "is", "port", "generic", "map", "end", "architecture", "of", "begin", "signal", "variable", "constant", "process", "if", "then", "elsif", "else", "case", "when", "others", "for", "loop", "while", "wait", "until", "in", "out", "inout", "buffer", "and", "or", "not", "xor", "nand", "nor", "to", "downto", "type", "subtype", "array", "record", "range", "report", "assert", "severity", "function", "procedure", "return", "package", "body", "component", "generate", "null", "all"];
const TOML: &[&str] = &["true", "false"];

/// The pieces of one line and what each is. Texts that go over several lines are not followed.
fn pieces(l: &str, t: Tongue) -> Vec<(Range<usize>, Sort)> {
    if t == Tongue::Plain {
        return vec![(0..l.len(), Sort::Word)];
    }
    let b = l.as_bytes();
    let (mut out, mut i): (Vec<(Range<usize>, Sort)>, usize) = (vec![], 0);
    while i < b.len() {
        let from = i;
        let sort = match b[i] {
            b'#' if matches!(t, Tongue::Python | Tongue::Toml) => { i = b.len(); Sort::Remark }
            b'/' if t == Tongue::Verilog && b.get(i + 1) == Some(&b'/') => { i = b.len(); Sort::Remark }
            // 8'hff is a number, and its quote begins no text.
            b'\'' if t == Tongue::Verilog => {
                i += 1;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1 }
                Sort::Number
            }
            b'\'' if t == Tongue::Vhdl => { i = after(l, i); Sort::Word }
            b'-' if matches!(t, Tongue::Sql | Tongue::Vhdl) && b.get(i + 1) == Some(&b'-') => { i = b.len(); Sort::Remark }
            q @ (b'\'' | b'"') => {
                i += 1;
                while i < b.len() && b[i] != q {
                    i += if b[i] == b'\\' && matches!(t, Tongue::Python | Tongue::Verilog | Tongue::Toml) { 2 } else { 1 };
                }
                i = (i + 1).min(b.len());
                // A name in double quotes is a name in SQL.
                if t == Tongue::Sql && q == b'"' { Sort::Word } else { Sort::Text }
            }
            x if x.is_ascii_digit() => {
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'.' || b[i] == b'_') { i += 1 }
                Sort::Number
            }
            x if x.is_ascii_alphabetic() || x == b'_' => {
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1 }
                let w = &l[from..i];
                if match t { Tongue::Sql => SQL.contains(&w.to_ascii_lowercase().as_str()), Tongue::Verilog => VERILOG.contains(&w), Tongue::Vhdl => VHDL.contains(&w.to_ascii_lowercase().as_str()), Tongue::Toml => TOML.contains(&w), _ => PYTHON.contains(&w) } { Sort::Key } else { Sort::Word }
            }
            _ => { i = after(l, i); Sort::Word }
        };
        let i = i.min(b.len());
        // A step may have ended inside a letter of several bytes.
        let end = (i..=b.len()).find(|e| l.is_char_boundary(*e)).unwrap_or(b.len());
        match out.last_mut() {
            Some((r, s)) if *s == sort && r.end == from => r.end = end,
            _ => out.push((from..end, sort)),
        }
        if end > i { return { out.extend((end < b.len()).then(|| (end..b.len(), Sort::Word))); out } }
    }
    out
}

/// What is offered, for one place of the cursor.
struct List {
    offers: Vec<Offer>,
    picked: usize,
    at: usize,
    /// The person asked for it, or went through it by the arrows. Only then Enter takes from it: a list that came by
    /// itself never stands in the way of a new line.
    meant: bool,
}

/// A text as it was, the place of the cursor in it, and whether letters were typed one after the other from there.
struct Step {
    text: String,
    at: usize,
    typed: bool,
}

pub struct Area {
    pub focus: FocusHandle,
    text: String,
    hint: SharedString,
    sel: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    lines: Vec<ShapedLine>,
    bounds: Option<Bounds<Pixels>>,
    dragging: bool,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// Where the letter that was typed last ended.
    ended: usize,
    /// The column that the cursor keeps while it goes up and down.
    aim: Option<Pixels>,
    pub tongue: Tongue,
    pub theme: Theme,
    /// Never lower than this many lines.
    pub least: usize,
    pub offers: Option<Offers>,
    list: Option<List>,
    scroll: ScrollHandle,
    /// Sideways, for lines that are longer than the box is wide.
    side: ScrollHandle,
    /// The cursor moved, and is brought into sight.
    follow: bool,
    /// Where the bar below is held, from its left end.
    grab: Option<Pixels>,
    /// The menu under the right mouse button is open here, with the keyboard at this row.
    menu: Option<(Point<Pixels>, Option<usize>)>,
}

impl EventEmitter<AreaEvent> for Area {}

impl Focusable for Area {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Area {
    pub fn new(text: &str, hint: &str, tongue: Tongue, theme: Theme, cx: &mut Context<Self>) -> Self {
        Area { focus: cx.focus_handle(), text: text.replace("\r\n", "\n"), hint: hint.to_string().into(), sel: 0..0, reversed: false, marked: None, lines: vec![], bounds: None, dragging: false, undo: vec![], redo: vec![], ended: usize::MAX, aim: None, tongue, theme, least: 1, offers: None, list: None, scroll: ScrollHandle::new(), side: ScrollHandle::new(), follow: false, grab: None, menu: None }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set(&mut self, text: &str, cx: &mut Context<Self>) {
        self.undo.push(Step { text: std::mem::take(&mut self.text), at: self.sel.end, typed: false });
        self.text = text.replace("\r\n", "\n");
        (self.sel, self.reversed, self.marked) = (self.text.len()..self.text.len(), false, None);
        self.list = None;
        cx.notify();
    }

    /// Shows another file, or the version that is on the disk now. Undo starts anew: Ctrl+Z would else bring the text of
    /// the other file into this one, and Save would write it there. `set` is for a change to the text that is here.
    pub fn load(&mut self, text: &str, cx: &mut Context<Self>) {
        self.set(text, cx);
        self.undo.clear();
        self.redo.clear();
        self.ended = usize::MAX;
    }

    /// Looks what can be written in here. Without `asked` only when something was typed that it can go on from.
    fn look(&mut self, asked: bool, cx: &mut Context<Self>) {
        let Some(f) = self.offers.clone() else { return };
        let v = if self.sel.is_empty() && self.marked.is_none() { f(&self.text, self.sel.end, asked) } else { vec![] };
        // One that was asked for stays so while somebody types on.
        let meant = asked || self.list.as_ref().is_some_and(|l| l.meant && l.picked == 0);
        self.list = (!v.is_empty()).then(|| List { offers: v, picked: 0, at: self.sel.end, meant });
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    /// Writes in what was picked of the list, as one step back.
    fn take(&mut self, i: usize, cx: &mut Context<Self>) {
        // It was made for one place. Anywhere else it would write over what stands there.
        let Some(l) = self.list.take().filter(|l| self.sel == (l.at..l.at)) else { return };
        let Some(o) = l.offers.into_iter().nth(i).filter(|o| o.from <= self.sel.end && self.text.is_char_boundary(o.from)) else { return };
        self.put(o.from..self.sel.end, &o.put, cx);
        let at = o.from + o.cursor.min(o.put.len());
        (self.sel, self.list) = (at..at, None);
        cx.notify();
    }

    /// Writes something in where the cursor is, such as the name of a column that was pressed.
    pub fn add(&mut self, text: &str, cx: &mut Context<Self>) {
        self.put(self.sel.clone(), text, cx);
    }

    /// Puts the cursor at the beginning of a line, counted from 1, and picks the line.
    pub fn line(&mut self, n: usize, cx: &mut Context<Self>) {
        let from = self.starts().get(n.saturating_sub(1)).copied().unwrap_or(0);
        let to = self.text[from..].find('\n').map_or(self.text.len(), |e| from + e);
        (self.sel, self.reversed, self.marked, self.list) = (from..to, false, None, None);
        cx.notify();
    }

    fn head(&self) -> usize {
        if self.reversed { self.sel.start } else { self.sel.end }
    }

    fn go(&mut self, to: usize, extend: bool, cx: &mut Context<Self>) {
        self.list = None;
        if extend {
            let anchor = if self.reversed { self.sel.end } else { self.sel.start };
            self.reversed = to < anchor;
            self.sel = anchor.min(to)..anchor.max(to);
        } else {
            (self.sel, self.reversed) = (to..to, false);
        }
        self.follow = true;
        cx.notify();
    }

    fn put(&mut self, range: Range<usize>, new: &str, cx: &mut Context<Self>) {
        let new: String = new.replace("\r\n", "\n").chars().filter(|ch| !ch.is_control() || matches!(ch, '\n' | '\t')).collect::<String>().replace('\t', "    ");
        // Letters one after the other are one step back.
        let letter = new.chars().count() == 1 && new != "\n" && range.is_empty();
        if !(letter && self.ended == range.start && self.undo.last().is_some_and(|u| u.typed)) {
            self.undo.push(Step { text: self.text.clone(), at: self.sel.end, typed: letter });
            if self.undo.len() > 300 {
                self.undo.remove(0);
            }
        }
        self.ended = if letter { range.start + new.len() } else { usize::MAX };
        self.redo.clear();
        self.text.replace_range(range.clone(), &new);
        let at = range.start + new.len();
        (self.sel, self.reversed, self.marked, self.aim) = (at..at, false, None, None);
        // Several lines at once are read from their beginning.
        self.follow = !new.contains('\n') || new == "\n";
        if !self.follow {
            self.side.set_offset(Point::default());
        }
        // A list that is open follows what is typed and taken away. Anything else closes it.
        if self.list.is_some() && range.len() <= 1 && new.is_empty() { self.look(false, cx) } else { self.list = None }
        cx.emit(AreaEvent::Changed);
        cx.notify();
    }

    fn back(&mut self, again: bool, cx: &mut Context<Self>) {
        let (from, to) = if again { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let Some(Step { text, at, .. }) = from.pop() else { return };
        to.push(Step { text: std::mem::replace(&mut self.text, text), at: self.sel.end, typed: false });
        let at = at.min(self.text.len());
        let at = (0..=at).rev().find(|i| self.text.is_char_boundary(*i)).unwrap_or(0);
        (self.sel, self.reversed, self.marked, self.list, self.ended) = (at..at, false, None, None, usize::MAX);
        cx.emit(AreaEvent::Changed);
        cx.notify();
    }

    /// Where each line begins.
    fn starts(&self) -> Vec<usize> {
        std::iter::once(0).chain(self.text.match_indices('\n').map(|m| m.0 + 1)).collect()
    }

    fn line_of(&self, at: usize) -> (usize, usize) {
        let s = self.starts();
        let n = s.partition_point(|x| *x <= at) - 1;
        (n, s[n])
    }

    fn line_text(&self, n: usize) -> &str {
        self.text.split('\n').nth(n).unwrap_or("")
    }

    /// Up or down, under the same place as before.
    fn step(&mut self, down: bool, extend: bool, cx: &mut Context<Self>) {
        let head = self.head();
        let (n, from) = self.line_of(head);
        let x = self.aim.unwrap_or_else(|| self.lines.get(n).map_or(px(0.), |l| l.x_for_index(head - from)));
        let to = if down { n + 1 } else { n.wrapping_sub(1) };
        let at = match self.starts().get(to) {
            Some(s) => s + self.lines.get(to).map_or(0, |l| l.closest_index_for_x(x)).min(self.line_text(to).len()),
            None => if down { self.text.len() } else { 0 },
        };
        self.go(at, extend, cx);
        self.aim = Some(x);
    }

    fn run(&mut self, what: Do, cx: &mut Context<Self>) {
        match what {
            Do::Undo | Do::Redo => self.back(what == Do::Redo, cx),
            Do::All => {
                (self.sel, self.reversed, self.list) = (0..self.text.len(), false, None);
                cx.notify();
            }
            // The key stays here also with nothing picked: the app would copy or cut something else.
            Do::Copy | Do::Cut if self.sel.is_empty() => {}
            Do::Copy | Do::Cut => {
                cx.write_to_clipboard(ClipboardItem::new_string(self.text[self.sel.clone()].to_string()));
                if what == Do::Cut {
                    self.put(self.sel.clone(), "", cx);
                }
            }
            Do::Paste => {
                if let Some(x) = cx.read_from_clipboard().and_then(|i| i.text()) {
                    self.put(self.sel.clone(), &x, cx);
                }
            }
        }
    }

    /// The rows of the menu, and whether each can be done now.
    fn can(&self) -> [(Do, bool); 6] {
        let some = !self.sel.is_empty();
        [(Do::Undo, !self.undo.is_empty()), (Do::Redo, !self.redo.is_empty()), (Do::Cut, some), (Do::Copy, some), (Do::Paste, true), (Do::All, !self.text.is_empty())]
    }

    /// The place under the cursor, for a menu that no pointer opened.
    fn under_cursor(&self) -> Option<Point<Pixels>> {
        let b = self.bounds?;
        let head = self.head();
        let (n, from) = self.line_of(head);
        let x = self.lines.get(n).map_or(px(0.), |l| l.x_for_index(head - from));
        Some(point(b.left() + x, b.top() + px((n + 1) as f32 * 20.)))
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
            self.list = None;
            cx.notify();
            return cx.stop_propagation();
        }
        if let Some(what) = asked(&e.keystroke) {
            self.aim = None;
            self.run(what, cx);
            return cx.stop_propagation();
        }
        let m = e.keystroke.modifiers;
        let main = crate::hands::main_key(&e.keystroke);
        let word = if cfg!(target_os = "macos") { m.alt } else { m.control };
        let (t, head) = (self.text.clone(), self.head());
        let key = e.keystroke.key.as_str();
        if !matches!(key, "up" | "down") {
            self.aim = None;
        }
        if let Some(l) = &mut self.list {
            let n = l.offers.len();
            match key {
                "up" | "down" => {
                    l.picked = if key == "down" { (l.picked + 1) % n } else { (l.picked + n - 1) % n };
                    l.meant = true;
                    let i = l.picked;
                    self.scroll.scroll_to_item(i);
                    cx.notify();
                    return cx.stop_propagation();
                }
                "enter" | "tab" if !main && !m.shift && (key == "tab" || l.meant) => {
                    let i = l.picked;
                    self.take(i, cx);
                    return cx.stop_propagation();
                }
                // A new line, or the whole is run: the list would only lie over it.
                "enter" => self.list = None,
                "escape" => {
                    self.list = None;
                    cx.notify();
                    return cx.stop_propagation();
                }
                _ => {}
            }
        }
        if key == "space" && m.control && self.offers.is_some() {
            self.look(true, cx);
            return cx.stop_propagation();
        }
        let (n, from) = self.line_of(head);
        match key {
            "enter" if main || m.shift => cx.emit(AreaEvent::Run),
            "enter" => {
                // The new line begins where this one does, and one step further in after a colon.
                let line = &self.line_text(n)[..head - from];
                let mut lead: String = line.chars().take_while(|c| *c == ' ').collect();
                if self.tongue == Tongue::Python && line.trim_end().ends_with(':') {
                    lead += "    ";
                }
                self.put(self.sel.clone(), &format!("\n{lead}"), cx);
            }
            "tab" if m.shift => {
                let lead = self.line_text(n).chars().take_while(|c| *c == ' ').count().min(4);
                self.put(from..from + lead, "", cx);
                self.go(head.saturating_sub(lead).max(from), false, cx);
            }
            "tab" if !main => self.put(self.sel.clone(), "    ", cx),
            "up" => self.step(false, m.shift, cx),
            "down" => self.step(true, m.shift, cx),
            "left" if !m.shift && !self.sel.is_empty() => self.go(self.sel.start, false, cx),
            "right" if !m.shift && !self.sel.is_empty() => self.go(self.sel.end, false, cx),
            "left" => self.go(if word { word_before(&t, head) } else { before(&t, head) }, m.shift, cx),
            "right" => self.go(if word { word_after(&t, head) } else { after(&t, head) }, m.shift, cx),
            "home" => self.go(if main { 0 } else { from }, m.shift, cx),
            "end" => self.go(if main { t.len() } else { from + self.line_text(n).len() }, m.shift, cx),
            "backspace" => {
                let r = if self.sel.is_empty() {
                    let line = &self.line_text(n)[..head - from];
                    // In the empty beginning of a line, a whole step goes.
                    if !line.is_empty() && line.bytes().all(|b| b == b' ') && line.len() % 4 == 0 { head - 4..head } else { (if word { word_before(&t, head) } else { before(&t, head) })..head }
                } else { self.sel.clone() };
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

    fn at(&self, p: Point<Pixels>, high: Pixels) -> usize {
        let Some(b) = self.bounds else { return 0 };
        let starts = self.starts();
        let n = (f32::from(p.y - b.top()) / f32::from(high)).floor().clamp(0., (starts.len() - 1) as f32) as usize;
        starts[n] + self.lines.get(n).map_or(0, |l| l.closest_index_for_x(p.x - b.left())).min(self.line_text(n).len())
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

impl EntityInputHandler for Area {
    fn text_for_range(&mut self, r: Range<usize>, actual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let r = self.u16_to(r.start)..self.u16_to(r.end);
        actual.replace(self.to_u16(r.start)..self.to_u16(r.end));
        Some(self.text[r].to_string())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.to_u16(self.sel.start)..self.to_u16(self.sel.end), reversed: self.reversed })
    }

    fn set_selected_text_range(&mut self, r: Range<usize>, _: &mut Window, cx: &mut Context<Self>) {
        (self.sel, self.reversed, self.list) = (self.u16_to(r.start)..self.u16_to(r.end), false, None);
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
        if new.chars().count() == 1 {
            self.look(false, cx);
        }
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

    fn bounds_for_range(&mut self, r: Range<usize>, b: Bounds<Pixels>, w: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let at = self.u16_to(r.start);
        let (n, from) = self.line_of(at);
        let l = self.lines.get(n)?;
        let top = b.top() + w.line_height() * n as f32;
        let x = b.left() + l.x_for_index(at - from);
        Some(Bounds::from_corners(point(x, top), point(x + px(2.), top + w.line_height())))
    }

    fn selection_bounds_for_range(&mut self, r: Range<usize>, b: Bounds<Pixels>, w: &mut Window, cx: &mut Context<Self>) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(r, b, w, cx).into_iter().collect()
    }

    fn character_index_for_point(&mut self, p: Point<Pixels>, w: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.to_u16(self.at(p, w.line_height())))
    }
}

/// The height of the bar below lines that are longer than the box.
const BAR: Pixels = px(12.);

struct Lines(Entity<Area>);

impl Lines {
    /// The bar for lines that are longer than the box: always seen, and it can be dragged.
    fn bar(&self, track: Bounds<Pixels>, hit: Hitbox, window: &mut Window, cx: &mut App) {
        let a = self.0.read(cx);
        let (side, held, blue) = (a.side.clone(), a.grab.is_some(), c(a.theme.action));
        let (view, total) = (f32::from(track.size.width), f32::from(track.size.width + side.max_offset().x));
        let (x, wide) = pill(-f32::from(side.offset().x), view, total);
        window.set_cursor_style(CursorStyle::Arrow, &hit);
        let near = held || hit.is_hovered(window);
        let high = if near { px(8.) } else { px(6.) };
        let thumb = Bounds::new(point(track.left() + px(x), track.bottom() - high - px(2.)), size(px(wide), high));
        window.paint_quad(fill(thumb, blue.opacity(if near { 1. } else { 0.55 })).corner_radii(high / 2.));
        let go = move |at: Pixels, hold: Pixels| {
            let part = (f32::from(at - track.left() - hold) / (view - wide).max(1.)).clamp(0., 1.);
            side.set_offset(point(px(-part * (total - view)), side.offset().y));
        };
        let (me, go2) = (self.0.clone(), go.clone());
        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
            if phase.bubble() && e.button == MouseButton::Left && hit.is_hovered(window) {
                // A press beside the thumb brings its middle there.
                let hold = if thumb.left() <= e.position.x && e.position.x <= thumb.right() { e.position.x - thumb.left() } else { px(wide / 2.) };
                go2(e.position.x, hold);
                me.update(cx, |a, cx| { a.grab = Some(hold); cx.notify() });
                cx.stop_propagation();
            }
        });
        let me = self.0.clone();
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
            if phase.capture() && let Some(hold) = me.read(cx).grab {
                go(e.position.x, hold);
                me.update(cx, |_, cx| cx.notify());
            }
        });
        let me = self.0.clone();
        window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
            if me.read(cx).grab.is_some() {
                me.update(cx, |a, cx| { a.grab = None; cx.notify() });
            }
        });
    }
}

impl Element for Lines {
    type RequestLayoutState = ();
    type PrepaintState = (Vec<ShapedLine>, Option<(Bounds<Pixels>, Hitbox)>);

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let a = self.0.read(cx);
        let text: &str = if a.text.is_empty() { &a.hint } else { &a.text };
        let n = (text.matches('\n').count() + 1).max(a.least);
        // Lines out of sight are not measured. Every letter of this typeface is as wide as the others, and a line with
        // others, such as Chinese, has its true width once it was drawn.
        let t = window.text_system();
        let big = window.text_style().font_size.to_pixels(window.rem_size());
        let letter = t.ch_advance(t.resolve_font(&font(a.theme.font_mono)), big).unwrap_or(big * 0.6);
        let wide = text.split('\n').enumerate().fold(px(0.), |w, (n, l)| {
            let plain = l.bytes().all(|b| (b' '..=b'~').contains(&b));
            let drawn = a.lines.get(n).filter(|_| !plain).map_or(px(0.), |l| l.width);
            w.max(letter * l.chars().count() as f32).max(drawn)
        });
        let mut style = Style::default();
        style.size.width = (wide + px(2.)).into();
        style.min_size.width = relative(1.).into();
        // Room for the bar when a line is longer than the box.
        let bar = if a.side.max_offset().x > px(1.) { BAR } else { px(0.) };
        style.size.height = (window.line_height() * n as f32 + bar).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, b: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) -> Self::PrepaintState {
        let a = self.0.read(cx);
        let t = &a.theme;
        let face: Font = font(t.font_mono);
        let big = window.text_style().font_size.to_pixels(window.rem_size());
        let ink = |s: Sort| c(match s { Sort::Word => t.ink, Sort::Key => t.action_soft_ink, Sort::Text => t.added_ink, Sort::Number => t.changed_ink, Sort::Remark => t.ink_3 });
        let run = |len: usize, color| TextRun { len, font: face.clone(), color, background_color: None, underline: None, strikethrough: None };
        // The bar stays at the lower edge of what is in sight, also when the text goes on below.
        let (box_, most) = (a.side.bounds(), a.side.max_offset().x);
        let bar = (most > px(1.)).then(|| {
            let low = b.bottom().min(window.content_mask().bounds.bottom());
            let track = Bounds::new(point(box_.left(), low - BAR), size(box_.size.width, BAR));
            (track, window.insert_hitbox(track, HitboxBehavior::Normal))
        });
        if a.text.is_empty() {
            let hint = a.hint.split('\n').map(|l| window.text_system().shape_line(l.to_string().into(), big, &[run(l.len(), c(t.ink_3))], None)).collect();
            return (hint, bar);
        }
        // Only the lines in sight are worked out, and the one with the cursor: a file can have ten thousand.
        let (seen, high) = (window.content_mask().bounds, window.line_height());
        let here = a.text[..a.head()].matches('\n').count();
        let lines = a.text.split('\n').enumerate().map(|(n, l)| {
            let top = b.top() + high * n as f32;
            if n != here && (top > seen.bottom() || top + high < seen.top()) {
                return ShapedLine::default();
            }
            let runs: Vec<TextRun> = pieces(l, a.tongue).into_iter().map(|(r, s)| run(r.len(), ink(s))).collect();
            window.text_system().shape_line(l.to_string().into(), big, &runs, None)
        }).collect();
        (lines, bar)
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, b: Bounds<Pixels>, _: &mut (), (lines, bar): &mut Self::PrepaintState, window: &mut Window, cx: &mut App) {
        let lines = std::mem::take(lines);
        let a = self.0.read(cx);
        let (focus, sel, head, empty, starts) = (a.focus.clone(), a.sel.clone(), a.head(), a.text.is_empty(), a.starts());
        let (handle, follow) = (a.side.clone(), a.follow);
        let (blue, soft, shade) = (c(a.theme.action), c(a.theme.action).opacity(0.22), c(a.theme.ink));
        let seen = window.content_mask().bounds;
        let ends: Vec<usize> = a.text.split('\n').scan(0, |at, l| { let e = *at + l.len(); *at = e + 1; Some(e) }).collect();
        window.handle_input(&focus, ElementInputHandler::new(b, self.0.clone()), cx);
        let high = window.line_height();
        // The pointer is heard outside the box too, until its button is let go.
        let me = self.0.clone();
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
            if phase.capture() && me.read(cx).dragging {
                me.update(cx, |a, cx| if e.pressed_button == Some(MouseButton::Left) { let at = a.at(e.position, high); a.go(at, true, cx) } else { a.dragging = false });
            }
        });
        let here = focus.is_focused(window);
        for (n, l) in lines.iter().enumerate() {
            let top = b.top() + high * n as f32;
            if here && !empty && !sel.is_empty() && sel.start <= ends[n] && sel.end > starts[n] {
                let x0 = l.x_for_index(sel.start.max(starts[n]) - starts[n]);
                let x1 = if sel.end > ends[n] { l.width + px(6.) } else { l.x_for_index(sel.end - starts[n]) };
                window.paint_quad(fill(Bounds::from_corners(point(b.left() + x0, top), point(b.left() + x1, top + high)), soft));
            }
            l.paint(point(b.left(), top), high, gpui::TextAlign::Left, None, window, cx).ok();
            // A line that goes on beyond the edge has a shade there, so that it is seen that there is more of it.
            let side = size(px(14.), high);
            let mut dark = |at: Pixels, angle: f32| window.paint_quad(fill(Bounds::new(point(at, top), side), linear_gradient(angle, linear_color_stop(shade.opacity(0.), 0.), linear_color_stop(shade.opacity(0.16), 1.))));
            if b.left() + l.width > seen.right() + px(1.) {
                dark(seen.right() - side.width, 90.);
            }
            if b.left() < seen.left() - px(1.) && l.width > px(0.) {
                dark(seen.left(), 270.);
            }
        }
        if let Some((track, hit)) = bar.take() {
            // The room for it is made from the next frame on.
            if b.size.height < high * lines.len() as f32 + BAR - px(1.) {
                window.request_animation_frame();
            }
            self.bar(track, hit, window, cx);
        }
        if follow {
            let n = if empty { 0 } else { starts.partition_point(|s| *s <= head) - 1 };
            let x = if empty { px(0.) } else { lines[n].x_for_index(head - starts[n]) };
            let room = handle.bounds().size.width - EDGE * 2.;
            let now = handle.offset();
            let to = sideways(x, -now.x, room);
            if to != -now.x {
                handle.set_offset(point(-to, now.y));
                window.request_animation_frame();
            }
        }
        if here {
            let n = if empty { 0 } else { starts.partition_point(|s| *s <= head) - 1 };
            let x = if empty { px(0.) } else { lines[n].x_for_index(head - starts[n]) };
            window.paint_quad(fill(Bounds::new(point(b.left() + x, b.top() + high * n as f32 + px(2.)), size(px(1.5), high - px(4.))), blue));
        }
        self.0.update(cx, |a, cx| {
            a.follow = false;
            (a.lines, a.bounds) = (if empty { vec![] } else { lines }, Some(b));
            // Its line was scrolled away, and the list would stand over something else.
            if let Some(l) = &a.list {
                let low = b.top() + high * (a.line_of(l.at.min(a.text.len())).0 + 1) as f32;
                if low < seen.top() || low > seen.bottom() + high {
                    a.list = None;
                    cx.notify();
                }
            }
        });
    }
}

impl Area {
    /// The list of what can be written in, under the beginning of the word.
    fn offered(&self, cx: &Context<Self>) -> Option<gpui::Div> {
        let l = self.list.as_ref()?;
        let t = &self.theme;
        let from = l.offers.first()?.from;
        let (n, start) = self.line_of(from.min(self.text.len()));
        let x = self.lines.get(n).map_or(px(0.), |l| l.x_for_index(from.saturating_sub(start)));
        let rows = l.offers.iter().enumerate().map(|(i, o)| {
            let on = i == l.picked;
            div().id(("offer", i)).role(Role::ListItem).aria_label(SharedString::from(o.name.clone())).aria_selected(on).flex().flex_none().items_center().gap_4().h(px(24.)).px_2().rounded_md().cursor_pointer()
                .when(on, |d| d.bg(c(t.action_soft)).text_color(c(t.action_soft_ink))).when(!on, |d| d.hover(|h| h.bg(c(t.surface_hover))))
                .child(div().flex_1().min_w_0().truncate().font_family(t.font_mono).text_size(px(crate::scale::LABEL)).child(o.name.clone()))
                .child(div().flex_none().max_w(px(190.)).truncate().text_size(px(crate::scale::NOTE)).text_color(c(t.ink_3)).child(o.about.clone()))
                .when(on, |d| d.child(div().flex_none().text_size(px(11.)).text_color(c(t.ink_3)).child(if l.meant { "Enter" } else { "Tab" })))
                .on_mouse_down(MouseButton::Left, cx.listener(move |a, _, _, cx| {
                    cx.stop_propagation();
                    a.take(i, cx);
                }))
        }).collect::<Vec<_>>();
        let sheet = div().id("offers").role(Role::ListBox).aria_label("What can be written here").occlude().flex().flex_col().w(px(400.)).max_h(px(232.)).p_1().rounded_lg().bg(c(t.surface_hover)).text_color(c(t.ink)).font_family(t.font_ui).shadow_lg().overflow_y_scroll().track_scroll(&self.scroll).children(rows);
        // Below the line, and above it when there is no room.
        Some(div().absolute().left(x + EDGE + self.side.offset().x).top(px((n + 1) as f32 * 20. + 2.)).child(deferred(anchored().snap_to_window_with_margin(px(8.)).child(sheet)).with_priority(8)))
    }
}

/// How far the text is moved to the left, so that the cursor at `x` is in sight. It moves no more than it has to.
pub(crate) fn sideways(x: Pixels, now: Pixels, room: Pixels) -> Pixels {
    let near = px(24.).min(room / 4.);
    if x < now + near {
        (x - near).max(px(0.))
    } else if x > now + room - near {
        x - room + near
    } else {
        now
    }
}

impl Area {
    /// What a screen reader or UI automation sets: all of the text, as one step that Undo takes back.
    pub fn set_by_automation(&mut self, text: &str, cx: &mut Context<Self>) {
        let all = 0..self.text.len();
        self.put(all, text, cx);
    }
}

impl Render for Area {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = self.focus.is_focused(window).then(|| self.offered(cx)).flatten();
        // A text field of several lines for screen readers and UI automation, named by its hint.
        let me = cx.entity().downgrade();
        let menu = self.menu.map(|(at, on)| {
            let me = me.clone();
            crate::hands::menu(&self.theme, at, &self.can(), on, move |what, _, cx| {
                me.update(cx, |a, cx| {
                    a.menu = None;
                    if let Some(w) = what { a.run(w, cx) }
                    cx.notify();
                }).ok();
            })
        });
        let name = self.hint.lines().next().unwrap_or_default().to_string();
        div()
            .id(("area", cx.entity_id()))
            .role(Role::MultilineTextInput)
            .aria_label(SharedString::from(name))
            .aria_value(SharedString::from(self.text.clone()))
            .on_a11y_action(gpui::AccessibleAction::SetValue, move |data, _, cx| {
                if let Some(gpui::accesskit::ActionData::Value(v)) = data {
                    let v = v.to_string();
                    me.update(cx, |a, cx| a.set_by_automation(&v, cx)).ok();
                }
            })
            .relative()
            .w_full()
            .min_w_0()
            .line_height(px(20.))
            .text_size(px(13.))
            .key_context("Area")
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(MouseButton::Left, cx.listener(|a, e: &MouseDownEvent, w, cx| {
                w.focus(&a.focus, cx);
                (a.list, a.menu) = (None, None);
                a.dragging = e.click_count == 1;
                let at = a.at(e.position, px(20.));
                match e.click_count {
                    1 => a.go(at, e.modifiers.shift, cx),
                    2 => {
                        let end = word_after(&a.text, at);
                        (a.sel, a.reversed) = (word_before(&a.text, end)..end, false);
                        cx.notify();
                    }
                    _ => {
                        // The third press picks the line.
                        let (n, from) = a.line_of(at);
                        (a.sel, a.reversed) = (from..from + a.line_text(n).len(), false);
                        cx.notify();
                    }
                }
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(|a, e: &MouseDownEvent, w, cx| {
                w.focus(&a.focus, cx);
                let at = a.at(e.position, px(20.));
                // What is picked stays picked under the pointer.
                if !(a.sel.start <= at && at <= a.sel.end) {
                    a.go(at, false, cx);
                }
                (a.list, a.menu) = (None, Some((e.position, None)));
                cx.stop_propagation();
                cx.notify();
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|a, _, _, _| a.dragging = false))
            // The lines have moved sideways by now. A list around this box would take the same turn of the wheel for up or down.
            .on_scroll(cx.listener(|a, e: &ScrollEvent, w, cx| {
                let d = e.delta.pixel_delta(w.line_height());
                if a.side.max_offset().x > px(0.) && d.x.abs() > d.y.abs() {
                    cx.stop_propagation();
                }
            }))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|a, _, _, _| a.dragging = false))
            .child(div().id("lines").w_full().min_w_0().px(EDGE).overflow_x_scroll().restrict_scroll_to_axis().track_scroll(&self.side).child(Lines(cx.entity())))
            .children(list)
            .children(menu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_is_brought_into_sight_and_no_further() {
        let to = |x: f32, now: f32| f32::from(sideways(px(x), px(now), px(400.)));
        assert_eq!((to(0., 0.), to(200., 0.), to(376., 0.)), (0., 0., 0.));
        assert_eq!((to(500., 0.), to(500., 124.), to(500., 300.)), (124., 124., 300.));
        assert_eq!((to(310., 300.), to(10., 300.)), (286., 0.));
    }

    #[test]
    fn lines_are_cut_into_what_they_are() {
        let p = |l: &str, t| pieces(l, t).into_iter().map(|(r, s)| (l[r].to_string(), s)).filter(|p| !p.0.trim().is_empty()).collect::<Vec<_>>();
        let has = |v: &[(String, Sort)], w: &str, s| v.iter().any(|p| p.0.contains(w) && p.1 == s);
        let v = p("SELECT max(v) FROM \"a b\" WHERE n = 'it''s' -- 1", Tongue::Sql);
        assert!(has(&v, "SELECT", Sort::Key) && has(&v, "max", Sort::Word) && has(&v, "'it'", Sort::Text) && has(&v, "-- 1", Sort::Remark) && has(&v, "a b", Sort::Word), "{v:?}");
        let v = p("for x in range(10):  # größe", Tongue::Python);
        assert!(has(&v, "for", Sort::Key) && has(&v, "10", Sort::Number) && has(&v, "größe", Sort::Remark), "{v:?}");
        let v = p("assign q = 8'hff; // it's", Tongue::Verilog);
        assert!(has(&v, "assign", Sort::Key) && has(&v, "'hff", Sort::Number) && has(&v, "// it's", Sort::Remark), "{v:?}");
        // Every piece ends on a letter, whatever is written.
        for l in ["ü = 'ä\\ö'", "'é", "日本 = 3", "\"\\", "", "a\u{301}b"] {
            for t in [Tongue::Plain, Tongue::Sql, Tongue::Python, Tongue::Verilog, Tongue::Vhdl, Tongue::Toml] {
                let all: String = pieces(l, t).into_iter().map(|(r, _)| &l[r]).collect();
                assert_eq!(all, l);
            }
        }
    }

    /// A file that was just opened has nothing to undo: Ctrl+Z never brings back the text of another file.
    #[gpui::test]
    fn a_file_that_was_just_loaded_has_nothing_to_undo(cx: &mut gpui::TestAppContext) {
        let area = cx.new(|cx| Area::new("", "", Tongue::Toml, crate::tokens::theme(quarter_shell::theme::Mode::Light), cx));
        area.update(cx, |a, cx| {
            a.load("test A", cx);
            a.back(false, cx);
            assert_eq!(a.text(), "test A", "the box is empty again");
            a.add(", changed", cx);
            a.load("test B", cx);
            a.back(false, cx);
            assert_eq!(a.text(), "test B", "the other file is back");
            a.back(true, cx);
            assert_eq!(a.text(), "test B");
            // What is typed into it from here goes back to what was loaded, and no further.
            a.add(", changed", cx);
            a.back(false, cx);
            a.back(false, cx);
            assert_eq!(a.text(), "test B");
        });
    }
}
