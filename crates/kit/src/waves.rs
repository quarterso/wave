//! Digital waves in a window. The wheel goes closer to where the pointer is, a drag moves along the time, a press sets a
//! cursor and tells what every signal is there, and a double press shows the whole run. It draws no more than there
//! are pixels, so a run of a million changes moves as smoothly as a short one.

use std::sync::Arc;

use gpui::{Bounds, Context, EventEmitter, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent, Pixels, Point, Role, ScrollDelta, ScrollEvent, TextAlign, TextRun, Window, canvas, div, fill, font, point, prelude::*, px, size};
use quarter_shell::theme::Theme;
use quarter_wave::decode::{Kind as Said, Word};
use quarter_wave::{HIGH, LOW, OPEN, Radix, UNKNOWN, Waves, time};

use crate::look::{c, icon_button};

/// The names, then what each signal is at the cursor, then the waves.
const NAMES: f32 = 140.;
const VALUES: f32 = 84.;
const RULER: f32 = 24.;
const LANE: f32 = 27.;
const TALL: f32 = 72.;

pub enum WaveEvent {
    /// Another lane is picked, or a cursor moved.
    Picked,
}

#[derive(Clone)]
pub enum Lane {
    Signal { signal: usize, radix: Radix, analog: bool },
    /// What was read out of other lanes.
    Words { name: String, words: Arc<Vec<Word>> },
}

pub struct WaveView {
    pub theme: Theme,
    pub waves: Arc<Waves>,
    pub lanes: Vec<Lane>,
    pub picked: Option<usize>,
    /// What is in sight, in steps of the file.
    from: f64,
    to: f64,
    /// The first is the one that the values are told for.
    pub cursors: [Option<u64>; 2],
    top: f32,
    place: Bounds<Pixels>,
    grab: Option<(Point<Pixels>, f64, f32, bool)>,
}

impl EventEmitter<WaveEvent> for WaveView {}

impl WaveView {
    pub fn new(theme: Theme, waves: Arc<Waves>) -> WaveView {
        let mut v = WaveView { theme, waves, lanes: vec![], picked: None, from: 0., to: 1., cursors: [None; 2], top: 0., place: Bounds::default(), grab: None };
        v.whole();
        v
    }

    fn whole(&mut self) {
        (self.from, self.to) = (0., (self.waves.end as f64 * 1.01).max(1.));
    }

    /// Takes another run. What was looked at stays, as far as the new run has it.
    pub fn show(&mut self, waves: Arc<Waves>, cx: &mut Context<Self>) {
        let other = waves.step != self.waves.step || waves.end.abs_diff(self.waves.end) * 4 > waves.end;
        self.lanes = self.lanes.drain(..).filter_map(|l| match l {
            Lane::Signal { signal, radix, analog } => {
                let path = self.waves.path(signal);
                (0..waves.signals.len()).find(|i| waves.path(*i) == path).map(|signal| Lane::Signal { signal, radix, analog })
            }
            Lane::Words { .. } => None,
        }).collect();
        (self.waves, self.picked) = (waves, None);
        if other {
            self.cursors = [None; 2];
            self.whole();
        }
        cx.notify();
    }

    /// Puts a signal at the end, or takes it away when it is there. A word of several wires begins as a number.
    pub fn toggle(&mut self, signal: usize, cx: &mut Context<Self>) {
        match self.lanes.iter().position(|l| matches!(l, Lane::Signal { signal: s, .. } if *s == signal)) {
            Some(i) => _ = self.lanes.remove(i),
            None => self.lanes.push(Lane::Signal { signal, radix: Radix::Hex, analog: self.waves.track(signal).is_real() }),
        }
        self.picked = None;
        cx.emit(WaveEvent::Picked);
        cx.notify();
    }

    pub fn has(&self, signal: usize) -> bool {
        self.lanes.iter().any(|l| matches!(l, Lane::Signal { signal: s, .. } if *s == signal))
    }

    pub fn fit(&mut self, cx: &mut Context<Self>) {
        self.whole();
        cx.notify();
    }

    /// Sets the cursor and brings it into sight, with what is around it.
    pub fn visit(&mut self, t: u64, cx: &mut Context<Self>) {
        self.cursors[0] = Some(t);
        let (t, wide) = (t as f64, self.to - self.from);
        if t < self.from + wide * 0.05 || t > self.to - wide * 0.05 {
            (self.from, self.to) = (t - wide / 2., t + wide / 2.);
        }
        self.hold();
        cx.emit(WaveEvent::Picked);
        cx.notify();
    }

    /// Goes to the next or the last change of the picked signal.
    pub fn edge(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(Lane::Signal { signal, .. }) = self.picked.and_then(|i| self.lanes.get(i)) else { return };
        let here = self.cursors[0].unwrap_or(self.from.max(0.) as u64);
        if let Some(t) = self.waves.track(*signal).edge(here, forward, None) {
            self.visit(t, cx);
        }
    }

    pub fn closer(&mut self, by: f64, cx: &mut Context<Self>) {
        let mid = self.cursors[0].map(|t| t as f64).filter(|t| (self.from..self.to).contains(t)).unwrap_or((self.from + self.to) / 2.);
        self.zoom(by, mid, cx);
    }

    fn zoom(&mut self, by: f64, at: f64, cx: &mut Context<Self>) {
        let wide = (self.to - self.from) / by;
        if !(4. ..=self.waves.end.max(4) as f64 * 4.).contains(&wide) {
            return;
        }
        let part = (at - self.from) / (self.to - self.from);
        (self.from, self.to) = (at - wide * part, at + wide * (1. - part));
        self.hold();
        cx.notify();
    }

    /// Never so far away that nothing is in sight.
    fn hold(&mut self) {
        let wide = self.to - self.from;
        let from = self.from.clamp(-wide * 0.1, (self.waves.end as f64 - wide * 0.2).max(0.));
        (self.from, self.to) = (from, from + wide);
    }

    fn waves_left(&self) -> f32 {
        f32::from(self.place.left()) + NAMES + VALUES
    }

    fn room(&self) -> f32 {
        (f32::from(self.place.right()) - self.waves_left()).max(1.)
    }

    fn when(&self, x: Pixels) -> f64 {
        self.from + f64::from((f32::from(x) - self.waves_left()) / self.room()) * (self.to - self.from)
    }

    fn high(l: &Lane) -> f32 {
        if matches!(l, Lane::Signal { analog: true, .. }) { TALL } else { LANE }
    }

    fn lane_at(&self, y: Pixels) -> Option<usize> {
        let mut top = f32::from(self.place.top()) + RULER - self.top;
        let y = f32::from(y);
        if y < f32::from(self.place.top()) + RULER {
            return None;
        }
        self.lanes.iter().position(|l| {
            top += Self::high(l);
            y < top
        })
    }

    fn press(&mut self, e: &MouseUpEvent, cx: &mut Context<Self>) {
        self.picked = self.lane_at(e.position.y).or(self.picked);
        if f32::from(e.position.x) >= self.waves_left() {
            let mut t = self.when(e.position.x).round().max(0.) as u64;
            // Near a change, the change is meant.
            if let Some(Lane::Signal { signal, .. }) = self.picked.and_then(|i| self.lanes.get(i)) {
                let k = self.waves.track(*signal);
                let near = (self.to - self.from) / f64::from(self.room()) * 5.;
                let a = [k.edge(t.saturating_add(1), false, None), k.edge(t, true, None)].into_iter().flatten().min_by_key(|x| x.abs_diff(t));
                t = a.filter(|x| x.abs_diff(t) as f64 <= near).unwrap_or(t);
            }
            self.cursors[usize::from(e.modifiers.shift)] = Some(t.min(self.waves.end));
        }
        cx.emit(WaveEvent::Picked);
        cx.notify();
    }

    fn paint(&mut self, b: Bounds<Pixels>, w: &mut Window, cx: &mut gpui::App) {
        self.place = b;
        let all: f32 = self.lanes.iter().map(Self::high).sum();
        self.top = self.top.clamp(0., (all + RULER + 8. - f32::from(b.size.height)).max(0.));
        let t = self.theme.clone();
        let (left, room) = (self.waves_left(), self.room());
        let word = |w: &mut Window, cx: &mut gpui::App, s: &str, x: f32, y: f32, ink: Hsla, big: f32, mono: bool, align: TextAlign| {
            let run = TextRun { len: s.len(), font: font(if mono { t.font_mono } else { t.font_ui }), color: ink, background_color: None, underline: None, strikethrough: None };
            let l = w.text_system().shape_line(s.to_string().into(), px(big), &[run], None);
            let x = match align { TextAlign::Right => px(x) - l.width, TextAlign::Center => px(x) - l.width / 2., _ => px(x) };
            l.paint(point(x, px(y)), px(big + 4.), TextAlign::Left, None, w, cx).ok();
        };
        let quad = |w: &mut Window, x: f32, y: f32, a: f32, h: f32, ink: Hsla| w.paint_quad(fill(Bounds::new(point(px(x), px(y)), size(px(a), px(h))), ink));
        let per = (self.to - self.from) / f64::from(room);
        let x_of = |t: f64| left + ((t - self.from) / per) as f32;
        // The time, at round numbers that have room for their words.
        let step = self.waves.step;
        let want = per * step * 110.;
        let ten = 10f64.powf(want.log10().floor());
        let every = [1., 2., 5., 10.].into_iter().map(|m| m * ten).find(|s| *s >= want).unwrap_or(ten * 10.) / step;
        let (top, bottom) = (f32::from(b.top()), f32::from(b.bottom()));
        let mut k = (self.from / every).ceil().max(0.);
        while k * every <= self.to && k * every <= self.waves.end as f64 + every {
            let x = x_of(k * every);
            quad(w, x, top + RULER, 1., bottom - top - RULER, c(t.line).opacity(0.7));
            word(w, cx, &time(k * every * step), x + 4., top + 4., c(t.ink_3), 11., true, TextAlign::Left);
            k += 1.;
        }
        quad(w, f32::from(b.left()), top + RULER - 1., f32::from(b.size.width), 1., c(t.line));
        let lanes = Bounds::from_corners(point(b.left(), b.top() + px(RULER)), b.bottom_right());
        let only = |x0: f32, x1: f32| gpui::ContentMask { bounds: Bounds::from_corners(point(px(x0), lanes.top()), point(px(x1), lanes.bottom())) };
        let mut y = top + RULER - self.top;
        for (n, l) in self.lanes.iter().enumerate() {
            let high = Self::high(l);
            let (above, below) = (y + high < top + RULER, y > bottom);
            if above || below {
                y += high;
                continue;
            }
            if self.picked == Some(n) {
                w.with_content_mask(Some(gpui::ContentMask { bounds: lanes }), |w| quad(w, f32::from(b.left()), y, f32::from(b.size.width), high, c(t.surface_selected).opacity(0.7)));
            }
            let (name, value, doubt) = match l {
                Lane::Signal { signal, radix, .. } => {
                    let (s, k) = (&self.waves.signals[*signal], self.waves.track(*signal));
                    let i = k.at(self.cursors[0].unwrap_or(self.waves.end));
                    (s.name.clone(), i.map_or("-".into(), |i| k.text(i, *radix)), i.and_then(|i| k.doubt(i)))
                }
                Lane::Words { name, words } => (name.clone(), self.cursors[0].and_then(|t| words.iter().find(|w| w.from <= t && t <= w.to.max(w.from + 1))).map_or(String::new(), Word::text), None),
            };
            let mid = y + (high - 16.) / 2.;
            let names = f32::from(b.left());
            w.with_content_mask(Some(only(names, names + NAMES - 4.)), |w| word(w, cx, &name, names + 10., mid, c(t.ink), 12.5, false, TextAlign::Left));
            w.with_content_mask(Some(only(names + NAMES, names + NAMES + VALUES - 4.)), |w| word(w, cx, &value, names + NAMES + 2., mid, c(match doubt { Some(UNKNOWN) => t.removed_ink, Some(_) => t.changed_ink, None => t.ink_2 }), 12., true, TextAlign::Left));
            w.with_content_mask(Some(only(left, f32::from(b.right()))), |w| match l {
                Lane::Signal { signal, radix, analog } => {
                    let k = self.waves.track(*signal);
                    let spans = k.spans(self.from, self.to, room as usize);
                    let (hi, lo) = (y + 6., y + high - 6.);
                    let blue = c(t.action);
                    if *analog {
                        // As a curve: from the least to the most of what is in sight.
                        let of = |i: usize| match radix { Radix::Signed if !k.is_real() => k.text(i, Radix::Signed).parse().ok(), _ => k.number(i) };
                        let seen: Vec<(f32, f32, Option<f64>)> = spans.iter().flat_map(|s| match s.holds {
                            Some(i) => vec![(s.from, s.to, of(i))],
                            // A busy piece is told by some of its values.
                            None => (0..(s.to - s.from).ceil() as usize).map(|p| { let x = s.from + p as f32; (x, x + 1., k.at((self.from + f64::from(x) * per).max(0.) as u64).and_then(of)) }).collect(),
                        }).collect();
                        let (a, z) = seen.iter().filter_map(|s| s.2).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, z), v| (a.min(v), z.max(v)));
                        let at = |v: f64| if z > a { lo - ((v - a) / (z - a)) as f32 * (lo - hi) } else { (hi + lo) / 2. };
                        let mut last: Option<f32> = None;
                        for (x0, x1, v) in seen {
                            let Some(v) = v.map(at) else { last = None; continue };
                            quad(w, left + x0, v - 0.75, (x1 - x0).max(1.), 1.5, blue);
                            if let Some(p) = last {
                                quad(w, left + x0 - 0.75, v.min(p) - 0.75, 1.5, (v - p).abs() + 1.5, blue);
                            }
                            last = Some(v);
                        }
                        if z > a {
                            word(w, cx, &format!("{z}"), f32::from(b.right()) - 6., hi - 4., c(t.ink_3), 10., true, TextAlign::Right);
                            word(w, cx, &format!("{a}"), f32::from(b.right()) - 6., lo - 10., c(t.ink_3), 10., true, TextAlign::Right);
                        }
                        return;
                    }
                    let mut last = None;
                    for s in spans {
                        let (x0, x1) = (left + s.from, left + s.to);
                        let Some(i) = s.holds else {
                            quad(w, x0, hi, x1 - x0, lo - hi, blue.opacity(0.45));
                            last = None;
                            continue;
                        };
                        if k.wide == 1 {
                            let v = k.bit(i, 0);
                            let (line, ink) = match v { LOW => (lo, blue), HIGH => (hi, blue), OPEN => ((hi + lo) / 2., c(t.changed_edge)), _ => ((hi + lo) / 2., c(t.removed_edge)) };
                            if v == UNKNOWN {
                                quad(w, x0, hi, x1 - x0, lo - hi, c(t.removed_edge).opacity(0.18));
                            } else if v == HIGH {
                                quad(w, x0, hi, x1 - x0, lo - hi, blue.opacity(0.08));
                            }
                            quad(w, x0, line - 0.75, x1 - x0, 1.5, ink);
                            if s.from > 0. || last.is_some() {
                                quad(w, x0 - 0.75, hi - 0.75, 1.5, lo - hi + 1.5, ink);
                            }
                            last = Some(line);
                        } else {
                            let ink = match k.doubt(i) { Some(UNKNOWN) => c(t.removed_edge), Some(_) => c(t.changed_edge), None => blue };
                            quad(w, x0, hi, x1 - x0, lo - hi, ink.opacity(0.10));
                            quad(w, x0, hi, x1 - x0, 1.2, ink);
                            quad(w, x0, lo - 1.2, x1 - x0, 1.2, ink);
                            if s.from > 0. {
                                quad(w, x0 - 0.6, hi, 1.2, lo - hi, ink);
                            }
                            // Only a value that has room is written: half a number would be a wrong one.
                            let text = k.text(i, *radix);
                            if text.len() as f32 * 6.9 + 6. < x1 - x0 {
                                let seen = (x0.max(left), x1.min(f32::from(b.right())));
                                let mid_x = if seen.1 - seen.0 > text.len() as f32 * 6.9 + 6. { (seen.0 + seen.1) / 2. } else { (x0 + x1) / 2. };
                                word(w, cx, &text, mid_x, mid, c(t.ink), 11.5, true, TextAlign::Center);
                            }
                            last = Some(hi);
                        }
                    }
                }
                Lane::Words { words, .. } => {
                    let (hi, lo) = (y + 5., y + high - 5.);
                    let first = words.partition_point(|x| (x.to as f64) < self.from);
                    let mut full = f32::NEG_INFINITY;
                    for x in &words[first..] {
                        let (x0, x1) = (x_of(x.from as f64), x_of(x.to as f64));
                        if x0 > left + room {
                            break;
                        }
                        // Too many to tell apart: one mark for each pixel is enough.
                        if x1 < full {
                            continue;
                        }
                        let ink = if x.wrong.is_some() { c(t.removed_edge) } else { match x.kind { Said::Start | Said::Stop => c(t.ink_3), Said::Address | Said::Id => c(t.changed_edge), Said::Answer | Said::Check => c(t.added_edge), Said::Data => c(t.action) } };
                        let a = (x1 - x0).max(1.5);
                        quad(w, x0, hi, a, lo - hi, ink.opacity(if a < 4. { 0.6 } else { 0.16 }));
                        quad(w, x0, hi, 1.2, lo - hi, ink);
                        let text = x.text();
                        if text.len() as f32 * 6.6 + 6. < a {
                            word(w, cx, &text, x0 + a / 2., mid, c(t.ink), 11., true, TextAlign::Center);
                        }
                        full = x0 + 1.;
                    }
                }
            });
            y += high;
            w.with_content_mask(Some(gpui::ContentMask { bounds: lanes }), |w| quad(w, f32::from(b.left()), y - 1., f32::from(b.size.width), 1., c(t.line).opacity(0.5)));
        }
        for (n, at) in self.cursors.iter().enumerate() {
            let Some(at) = at else { continue };
            let x = x_of(*at as f64);
            if x < left || x > left + room {
                continue;
            }
            let ink = c([t.action, t.changed_edge][n]);
            quad(w, x - 0.75, top, 1.5, bottom - top, ink);
            let s = time(*at as f64 * step);
            let a = s.len() as f32 * 6.8 + 10.;
            let at = if x + a > left + room { x - a } else { x };
            w.paint_quad(fill(Bounds::new(point(px(at), px(top + 3.)), size(px(a), px(17.))), ink).corner_radii(px(4.)));
            word(w, cx, &s, at + 5., top + 4., gpui::white(), 11., true, TextAlign::Left);
        }
        if self.lanes.is_empty() {
            word(w, cx, "Tick a signal at the left to see it here", f32::from(b.center().x), f32::from(b.center().y) - 8., c(t.ink_3), 12.5, false, TextAlign::Center);
        }
    }
}

impl Render for WaveView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme.clone();
        let me = cx.entity();
        div().id("waves").role(Role::Image).aria_label("The waves").relative().size_full().overflow_hidden()
            .child(canvas(|_, _, _| (), move |b, (), w, cx| me.update(cx, |s, cx| s.paint(b, w, cx))).size_full())
            .on_mouse_down(MouseButton::Left, cx.listener(|s, e: &MouseDownEvent, _, cx| {
                if e.click_count == 2 && f32::from(e.position.x) >= s.waves_left() {
                    s.grab = None;
                    return s.fit(cx);
                }
                s.grab = Some((e.position, s.from, s.top, false));
            }))
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button.is_none() {
                    s.grab = None;
                }
                let Some((p, from, top, gone)) = s.grab else { return };
                let d = e.position - p;
                if !gone && d.x.abs() + d.y.abs() < px(4.) {
                    return;
                }
                let wide = s.to - s.from;
                let from = from - f64::from(f32::from(d.x) / s.room()) * wide;
                (s.from, s.to, s.top) = (from, from + wide, top - f32::from(d.y));
                s.hold();
                if let Some(g) = &mut s.grab {
                    g.3 = true;
                }
                cx.notify();
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, e: &MouseUpEvent, _, cx| if let Some((.., false)) = s.grab.take() { s.press(e, cx) }))
            .on_scroll(cx.listener(|s, e: &ScrollEvent, _, cx| {
                cx.stop_propagation();
                let (dx, dy) = match e.delta { ScrollDelta::Pixels(p) => (f32::from(p.x), f32::from(p.y)), ScrollDelta::Lines(p) => (p.x * 40., p.y * 40.) };
                if f32::from(e.position.x) < s.waves_left() {
                    s.top -= dy;
                    return cx.notify();
                }
                let along = if e.modifiers.shift { dx + dy } else { dx };
                if along.abs() > dy.abs() || e.modifiers.shift {
                    let by = f64::from(-along / s.room()) * (s.to - s.from);
                    (s.from, s.to) = (s.from + by, s.to + by);
                    s.hold();
                    return cx.notify();
                }
                let at = s.when(e.position.x);
                s.zoom(1.0025f64.powf(f64::from(dy)), at, cx);
            }))
            .on_pinch(cx.listener(|s, e: &PinchEvent, _, cx| { let at = s.when(e.position.x); s.zoom(f64::from((1. + e.delta).max(0.2)), at, cx) }))
            .child(div().absolute().top(px(1.)).left_1().child(icon_button(&t, "waves-fit", "maximize", "Show the whole run", false, cx.listener(|s, _, _, cx| s.fit(cx)))))
    }
}
