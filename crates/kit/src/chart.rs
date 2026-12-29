//! Curves over one axis, for every Quarter app: scope traces, Bode plots, flights, training runs. Curves of one
//! unit share a pane; panes share the axis. The wheel zooms where the pointer is, a drag moves, a press sets a
//! cursor, a double press shows everything.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    App, Bounds, Context, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, Pixels, Point, ScrollEvent,
    SharedString, TextAlign, TextRun, Window, canvas, div, fill, font, point, prelude::*, px, size,
};
use quarter_shell::theme::Theme;

use crate::look::c;

pub const INKS: [&str; 8] = ["#2b7ff5", "#d0522a", "#0b8a72", "#8a3a8f", "#a67a00", "#c2415c", "#3a7d1f", "#5b6270"];

#[derive(Clone)]
pub struct Curve {
    pub name: SharedString,
    pub unit: &'static str,
    pub ink: Hsla,
    pub x: Rc<Vec<f64>>,
    pub y: Rc<Vec<f64>>,
    /// Points in one run, where a sweep begins again. 0 for one line.
    pub run: usize,
    pub dashed: bool,
}

/// What is known about a long curve, worked out once, so that millions of points move as a few do.
struct Known {
    /// They keep the curve's own numbers alive, whose place in memory is its name here.
    _of: (Rc<Vec<f64>>, Rc<Vec<f64>>),
    ends: (f64, f64),
    rises: bool,
    /// The usual step along the axis: the median one.
    usual: f64,
    /// The lowest and the highest of every few points, in their order.
    coarse: Option<(Vec<f64>, Vec<f64>)>,
}

/// The panes as they were worked out last. A window draws its charts again for a press anywhere in it, and going through a
/// hundred thousand points each time holds it. They are worked out again when what they are made of is different.
struct Shape {
    view: (f64, f64),
    left: f32,
    size: (f32, f32),
    log: bool,
    /// The curves themselves, which keeps their numbers alive, and the longest step of each that is no hole.
    curves: Vec<(Curve, f64)>,
    panes: Rc<Vec<Pane>>,
}

struct Pane {
    /// The height that the lines were worked out for. They are stretched to one that is a little different.
    high: f32,
    /// The values at the bottom and at the top.
    ends: (f64, f64),
    /// Which curve, and one list of pieces for each part of it between holes. Heights are from the bottom of the pane.
    lines: Vec<(usize, Vec<Vec<(f32, f32)>>)>,
    /// The strokes of these lines as they were painted last, and the bottom and the stretch that they were made for.
    marks: RefCell<Option<((f32, f32), Marks)>>,
}

/// What is painted of one line.
enum Mark {
    /// The middle of a dot.
    Dot(f32, f32),
    Stroke(gpui::Path),
}

/// Which curve, and what is painted of it.
type Marks = Rc<Vec<(usize, Mark)>>;

impl Pane {
    /// The strokes of the lines. To make the outline of a stroke with thousands of corners takes longer than all else in a chart, so
    /// a window that is drawn again with its chart in the same place does not make them again.
    fn marks(&self, bottom: f32, stretch: f32, curves: &[Curve]) -> Marks {
        if let Some((at, marks)) = &*self.marks.borrow()
            && *at == (bottom, stretch)
        {
            return marks.clone();
        }
        let marks: Marks = Rc::new(self.lines.iter().filter_map(|(i, pieces)| Some((*i, mark(pieces, bottom, stretch, curves[*i].dashed)?))).collect());
        *self.marks.borrow_mut() = Some(((bottom, stretch), marks.clone()));
        marks
    }
}

/// How much taller or lower a pane may get before its lines are worked out again. A page that comes in changes its height by a
/// few pixels at every frame. What is less than a pixel high is left out of a line, and with this it stays about a pixel.
const STRETCH: f32 = 1.25;

/// Curves with fewer points are drawn from what they are.
const LONG: usize = 60_000;

impl Known {
    fn of(c: &Curve) -> Known {
        let (x, y) = (&c.x, &c.y);
        let ends = x.iter().copied().filter(|v| v.is_finite()).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
        let rises = c.run == 0 && x.len() == y.len() && x.windows(2).all(|w| w[1] >= w[0]);
        let coarse = (rises && x.len() > LONG * 4).then(|| {
            let step = x.len().div_ceil(LONG);
            let (mut a, mut b) = (Vec::with_capacity(LONG * 2), Vec::with_capacity(LONG * 2));
            for k in (0..x.len()).step_by(step) {
                let part = k..(k + step).min(x.len());
                let (mut lo, mut hi) = (None::<usize>, None::<usize>);
                for i in part.filter(|i| y[*i].is_finite()) {
                    if lo.is_none_or(|l| y[i] < y[l]) { lo = Some(i) }
                    if hi.is_none_or(|h| y[i] > y[h]) { hi = Some(i) }
                }
                if let (Some(l), Some(h)) = (lo, hi) {
                    for i in if l < h { [l, h] } else { [h, l] } {
                        a.push(x[i]);
                        b.push(y[i]);
                    }
                }
            }
            (a, b)
        });
        let n = if c.run > 0 { c.run.min(x.len()) } else { x.len() };
        let mut steps: Vec<f64> = x[..n].windows(2).map(|w| w[1] - w[0]).filter(|d| *d > 0.).collect();
        let mid = steps.len() / 2;
        let usual = if steps.is_empty() { 0. } else { *steps.select_nth_unstable_by(mid, f64::total_cmp).1 };
        Known { _of: (x.clone(), y.clone()), ends, rises, usual, coarse }
    }
}

pub struct Chart {
    known: RefCell<HashMap<(usize, usize), Rc<Known>>>,
    shape: RefCell<Option<Shape>>,
    pub curves: Vec<Curve>,
    pub axis: SharedString,
    pub axis_unit: &'static str,
    pub log: bool,
    /// Vertical lines a person set.
    pub cursors: Vec<f64>,
    pub theme: Theme,
    /// What stands in place of the curves when there are none: why there are none.
    pub empty: SharedString,
    /// The longest step along the axis that is no hole, from the usual step of a curve. A curve is broken at a longer one
    /// and has no value inside it. None: every curve is one line.
    pub hole: Option<fn(f64) -> f64>,
    /// The x of curves that are never cut: what is written only when it happens or changes has no usual step.
    pub unbroken: Vec<Rc<Vec<f64>>>,
    view: Option<(f64, f64)>,
    hover: Option<f64>,
    plot: Option<Bounds<Pixels>>,
    grab: Option<(Point<Pixels>, (f64, f64), bool)>,
}

const LEFT: f32 = 62.;
const BOTTOM: f32 = 24.;
const TOP: f32 = 8.;
const RIGHT: f32 = 14.;

/// Whether the size of a number is written as a letter before its unit. A column without a unit has no room for its zeros.
fn lettered(unit: &str) -> bool {
    unit.trim().is_empty() || quarter_report::takes_prefix(unit)
}

/// "4.70k": three digits and a letter for the size, as on an instrument. "0.0025 m" and "12000 rpm" where nobody writes
/// such a letter.
pub fn si(v: f64, unit: &str) -> String {
    if !v.is_finite() {
        return "–".into();
    }
    if v == 0. {
        return format!("0 {unit}").trim_end().into();
    }
    // A number without a unit gets no letter under one: "800 m" reads as metres.
    if !lettered(unit) || unit.trim().is_empty() && v.abs() < 0.9995 {
        let v = v * (1. + 1e-9);
        if !(1e-3..1e7).contains(&v.abs()) {
            return format!("{v:.2e} {unit}").trim_end().into();
        }
        let places = (2 - v.abs().log10().floor() as i32).clamp(0, 5) as usize;
        let s = format!("{v:.places$}");
        return format!("{} {unit}", if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s }).trim_end().into();
    }
    let e = ((v.abs() * (1. + 1e-12)).log10() / 3.).floor().clamp(-6., 4.) as i32;
    // 999.96 is 1.00k, not 1000.
    // Two currents that are the same must not read 3.12 and 3.13 for their last bit.
    let (mut s, mut e) = (v / 1000f64.powi(e) * (1. + 1e-9), e);
    if s.abs() >= 999.5 && e < 4 {
        (s, e) = (s / 1000., e + 1);
    }
    let places = if s.abs() >= 99.95 { 0 } else if s.abs() >= 9.995 { 1 } else { 2 };
    let prefix = ["a", "f", "p", "n", "µ", "m", "", "k", "M", "G", "T"][(e + 6) as usize];
    format!("{s:.places$} {prefix}{unit}").trim_end().into()
}

/// A label on an axis: no zeros that say nothing.
fn tick(v: f64, step: f64, unit: &str) -> String {
    if v.abs() < step * 1e-6 {
        return "0".into();
    }
    if !lettered(unit) || unit.trim().is_empty() && v.abs().max(step) < 0.9995 {
        // Below a thousandth the zeros would say nothing: 2e-4 m.
        if step < 0.999e-3 || v.abs() >= 1e7 {
            let size = |v: f64| (v.abs() * (1. + 1e-9)).log10().floor();
            let digits = (size(v) - size(step)).clamp(0., 4.) as usize;
            return format!("{v:.digits$e} {unit}").trim_end().into();
        }
        let places = (-(step.log10() + 1e-9).floor()).clamp(0., 3.) as usize;
        return format!("{v:.places$} {unit}").trim_end().into();
    }
    let big = v.abs().max(step);
    let e = ((big * (1. + 1e-9)).log10() / 3.).floor().clamp(-6., 4.) as i32;
    let (s, d) = (v / 1000f64.powi(e), step / 1000f64.powi(e));
    let places = (-(d.log10() + 1e-9).floor()).clamp(0., 4.) as usize;
    let s = format!("{s:.places$}");
    let prefix = ["a", "f", "p", "n", "µ", "m", "", "k", "M", "G", "T"][(e + 6) as usize];
    format!("{s} {prefix}{unit}").trim_end().into()
}

/// Steps of 1, 2 or 5 that give about `n` lines.
fn steps(a: f64, b: f64, n: f64) -> (f64, Vec<f64>) {
    let raw = (b - a) / n;
    if !(raw > 0. && raw.is_finite()) {
        return (1., vec![]);
    }
    let base = 10f64.powf(raw.log10().floor());
    let step = [1., 2., 5., 10.].into_iter().map(|k| k * base).find(|s| *s >= raw * 0.999).unwrap_or(10. * base);
    let first = (a / step).ceil() as i64;
    (step, (first..first + 60).map(|i| i as f64 * step).take_while(|v| *v <= b + step * 1e-9).collect())
}

impl Chart {
    pub fn new(theme: Theme, _: &mut Context<Self>) -> Self {
        Chart { known: RefCell::default(), shape: RefCell::default(), curves: vec![], axis: "".into(), axis_unit: "", log: false, cursors: vec![], theme, empty: "No curve is picked".into(), hole: None, unbroken: vec![], view: None, hover: None, plot: None, grab: None }
    }

    /// Shows everything again. Call it when the curves are about something else.
    pub fn fit(&mut self, cx: &mut Context<Self>) {
        self.view = None;
        cx.notify();
    }

    /// Goes to a moment, with this much of the axis around it, and marks it.
    pub fn look_at(&mut self, x: f64, around: f64, cx: &mut Context<Self>) {
        let (a, b) = self.range();
        // A view that has it well inside stays as it is.
        if !(x > a + (b - a) * 0.1 && x < b - (b - a) * 0.1 && b - a <= around * 4.) && !self.log {
            self.view = Some(self.held((x - around / 2., x + around / 2.)));
        }
        self.cursors = vec![x];
        cx.notify();
    }

    /// Where the axis is drawn, from the left and the right edge of the chart: for what stands above it.
    pub const EDGES: (f32, f32) = (LEFT, RIGHT);

    fn go(&self, x: f64) -> f64 {
        if self.log { x.max(f64::MIN_POSITIVE).log10() } else { x }
    }

    fn back(&self, x: f64) -> f64 {
        if self.log { 10f64.powf(x) } else { x }
    }

    fn about(&self, c: &Curve) -> Rc<Known> {
        let name = (Rc::as_ptr(&c.x) as usize, Rc::as_ptr(&c.y) as usize);
        if let Some(k) = self.known.borrow().get(&name) {
            return k.clone();
        }
        let k = Rc::new(Known::of(c));
        let mut all = self.known.borrow_mut();
        // Curves that are gone are forgotten.
        all.retain(|n, _| self.curves.iter().any(|c| *n == (Rc::as_ptr(&c.x) as usize, Rc::as_ptr(&c.y) as usize)));
        all.insert(name, k.clone());
        k
    }

    /// The part of a curve that is in sight, and no more points of it than can be told apart.
    fn near(&self, c: &Curve, (from, to): (f64, f64)) -> Curve {
        if c.x.len() <= LONG || c.run != 0 || self.log {
            return c.clone();
        }
        let k = self.about(c);
        if !k.rises {
            return c.clone();
        }
        let cut = |x: &[f64]| (x.partition_point(|v| *v < from).saturating_sub(1), (x.partition_point(|v| *v <= to) + 1).min(x.len()));
        let (a, b) = cut(&c.x);
        let (x, y) = match &k.coarse {
            Some((x, y)) if b - a > LONG * 4 => { let (a, b) = cut(x); (&x[a..b], &y[a..b]) }
            _ => (&c.x[a..b], &c.y[a..b]),
        };
        Curve { x: Rc::new(x.to_vec()), y: Rc::new(y.to_vec()), ..c.clone() }
    }

    /// The whole axis, as it is drawn: in powers of ten when it is logarithmic.
    fn all(&self) -> (f64, f64) {
        let ends = if self.log {
            self.curves.iter().flat_map(|c| c.x.iter().copied()).filter(|v| v.is_finite() && *v > 0.).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)))
        } else {
            self.curves.iter().map(|c| self.about(c).ends).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), e| (a.min(e.0), b.max(e.1)))
        };
        let (a, b) = (self.go(ends.0), self.go(ends.1));
        if !(a.is_finite() && b.is_finite()) { (0., 1.) } else if a == b { (a - 0.5, b + 0.5) } else { (a, b) }
    }

    /// What is in sight, in the axis's own numbers.
    pub fn range(&self) -> (f64, f64) {
        let (a, b) = self.view.unwrap_or_else(|| self.all());
        (self.back(a), self.back(b))
    }

    fn x_of(&self, p: Point<Pixels>) -> Option<f64> {
        let b = self.plot?;
        let (from, to) = self.view.unwrap_or_else(|| self.all());
        let t = f64::from(f32::from(p.x - b.left()) / f32::from(b.size.width));
        (-0.02..=1.02).contains(&t).then(|| self.back(from + (to - from) * t.clamp(0., 1.)))
    }

    fn down(&mut self, e: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if e.click_count == 2 {
            self.view = None;
            self.cursors.clear();
            return cx.notify();
        }
        self.grab = Some((e.position, self.view.unwrap_or_else(|| self.all()), false));
    }

    fn moved(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.hover = self.x_of(e.position);
        if let (Some((from, (a, b), was)), Some(plot)) = (self.grab, self.plot) {
            let dx = f32::from(e.position.x - from.x);
            if was || dx.abs() > 4. {
                let by = f64::from(dx / f32::from(plot.size.width)) * (b - a);
                self.view = Some(self.held((a - by, b - by)));
                self.grab = Some((from, (a, b), true));
            }
        }
        cx.notify();
    }

    /// Never past the ends of the data.
    fn held(&self, (a, b): (f64, f64)) -> (f64, f64) {
        let (l, r) = self.all();
        let w = (b - a).min(r - l);
        // Not `clamp`: r - (r - l) can be one step below l, and `clamp` ends the app when its limits are crossed.
        let a = a.min(r - w).max(l);
        (a, a + w)
    }

    fn up(&mut self, e: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, _, false)) = self.grab.take()
            && let Some(x) = self.x_of(e.position)
        {
            if e.modifiers.shift && !self.cursors.is_empty() {
                self.cursors.truncate(1);
            } else {
                self.cursors.clear();
            }
            self.cursors.push(x);
        }
        cx.notify();
    }

    fn wheel(&mut self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let d = e.delta.pixel_delta(px(40.));
        let (a, b) = self.view.unwrap_or_else(|| self.all());
        let Some(at) = self.x_of(e.position).map(|x| self.go(x)) else { return };
        if d.x.abs() > d.y.abs() {
            let by = f64::from(f32::from(d.x)) / 600. * (b - a);
            self.view = Some(self.held((a - by, b - by)));
        } else {
            let k = (-f64::from(f32::from(d.y)) / 240.).exp();
            let (l, r) = self.all();
            let w = ((b - a) * k).clamp((r - l) * 1e-7, r - l);
            let t = (at - a) / (b - a);
            self.view = Some(self.held((at - t * w, at + (1. - t) * w)));
        }
        cx.stop_propagation();
        cx.notify();
    }
}

/// The value of a curve at a place, on the straight line between its points. Only its first run counts.
pub fn at(curve: &Curve, x: f64) -> Option<f64> {
    let n = if curve.run > 0 { curve.run } else { curve.x.len() };
    let (xs, ys) = (&curve.x[..n], &curve.y[..n]);
    if n < 2 || x < xs[0].min(xs[n - 1]) || x > xs[0].max(xs[n - 1]) {
        return None;
    }
    let up = xs[n - 1] > xs[0];
    let i = xs.partition_point(|v| if up { *v < x } else { *v > x }).clamp(1, n - 1);
    let (a, b) = (xs[i - 1], xs[i]);
    Some(if a == b { ys[i] } else { ys[i - 1] + (ys[i] - ys[i - 1]) * (x - a) / (b - a) })
}

/// The value of every run of a curve at a place: one for each curve of a sweep of two sources. A run that does not reach
/// the place has none.
pub fn at_runs(curve: &Curve, x: f64) -> Vec<f64> {
    if curve.run == 0 || curve.run >= curve.x.len() {
        return at(curve, x).into_iter().collect();
    }
    (0..curve.x.len() / curve.run).filter_map(|k| {
        let r = k * curve.run..(k + 1) * curve.run;
        at(&Curve { x: Rc::new(curve.x[r.clone()].to_vec()), y: Rc::new(curve.y[r].to_vec()), run: 0, ..curve.clone() }, x)
    }).collect()
}

/// The parts of a curve between its holes: the steps longer than `most`, in either direction.
fn parts(x: &[f64], most: f64) -> Vec<std::ops::Range<usize>> {
    let mut out = vec![];
    let mut from = 0;
    for i in 1..x.len() {
        if (x[i] - x[i - 1]).abs() > most {
            out.push(from..i);
            from = i;
        }
    }
    out.push(from..x.len());
    out
}

impl Render for Chart {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity();
        div()
            .id("chart")
            .size_full()
            .cursor(if self.grab.is_some_and(|g| g.2) { gpui::CursorStyle::ClosedHand } else { gpui::CursorStyle::Crosshair })
            .on_mouse_down(MouseButton::Left, cx.listener(Self::down))
            .on_mouse_move(cx.listener(Self::moved))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::up))
            .on_scroll(cx.listener(Self::wheel))
            .on_hover(cx.listener(|s, over: &bool, _, cx| {
                if !over {
                    s.hover = None;
                    cx.notify();
                }
            }))
            .child(canvas(|_, _, _| (), move |b, (), w, cx| me.update(cx, |s, cx| s.paint(b, w, cx))).size_full())
    }
}

impl Chart {
    /// The longest step of this curve that is no hole.
    fn most(&self, c: &Curve) -> f64 {
        if self.unbroken.iter().any(|x| Rc::ptr_eq(x, &c.x)) {
            return f64::INFINITY;
        }
        self.hole.map_or(f64::INFINITY, |rule| rule(self.about(c).usual))
    }

    /// The value of a curve at a place, as `at` has it, but none inside a hole.
    pub fn value(&self, c: &Curve, x: f64) -> Option<f64> {
        if self.hole.is_some() && c.run == 0 {
            let most = self.most(c);
            if !parts(&c.x, most).into_iter().any(|r| !r.is_empty() && c.x[r.start] <= x && x <= c.x[r.end - 1]) {
                return None;
            }
        }
        at(c, x)
    }

    /// One pane for each unit, each `wide` and `high`, with its lines: as they were, when nothing that they are made of changed.
    /// Those may be of a height that is a little different, see [`Pane::high`].
    fn panes(&self, units: &[&'static str], view: (f64, f64), left: f32, (wide, high): (f32, f32)) -> Rc<Vec<Pane>> {
        let curves: Vec<(Curve, f64)> = self.curves.iter().map(|c| (c.clone(), self.most(c))).collect();
        let same = |a: &(Curve, f64), b: &(Curve, f64)| Rc::ptr_eq(&a.0.x, &b.0.x) && Rc::ptr_eq(&a.0.y, &b.0.y) && a.0.run == b.0.run && a.0.unit == b.0.unit && a.0.dashed == b.0.dashed && a.1 == b.1;
        if let Some(s) = &*self.shape.borrow()
            && s.view == view && s.left == left && s.size.0 == wide && high <= s.size.1 * STRETCH && s.size.1 <= high * STRETCH && s.log == self.log && s.curves.len() == curves.len()
            && s.curves.iter().zip(&curves).all(|(a, b)| same(a, b))
        {
            return s.panes.clone();
        }
        let (from, to) = view;
        let seen: Vec<Curve> = self.curves.iter().map(|c| self.near(c, view)).collect();
        let panes: Vec<Pane> = units.iter().map(|&unit| {
            let here = || seen.iter().enumerate().filter(move |x| x.1.unit == unit);
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for (_, x) in here() {
                for (a, v) in x.x.iter().zip(x.y.iter()) {
                    let a = self.go(*a);
                    if a >= from && a <= to && v.is_finite() {
                        (lo, hi) = (lo.min(*v), hi.max(*v));
                    }
                }
            }
            if !lo.is_finite() {
                (lo, hi) = (0., 1.);
            }
            let pad = if hi - lo > 1e-9 * hi.abs().max(lo.abs()) { (hi - lo) * 0.08 } else { hi.abs().max(1e-3) * 0.5 };
            (lo, hi) = (lo - pad, hi + pad);
            let mut lines = vec![];
            for (n, x) in here() {
                let run = if x.run > 0 { x.run } else { x.x.len().max(1) };
                for k in 0..x.x.len().div_ceil(run) {
                    let r = k * run..((k + 1) * run).min(x.x.len());
                    let (xs, ys) = (&x.x[r.clone()], &x.y[r]);
                    for p in parts(xs, curves[n].1) {
                        let sx = |g: f64| left + ((g - from) / (to - from) * f64::from(wide)) as f32;
                        let sy = |v: f64| -(((v - lo) / (hi - lo) * f64::from(high)) as f32);
                        lines.push((n, drawn(&xs[p.clone()], &ys[p], |v| self.go(v), view, sx, sy)));
                    }
                }
            }
            Pane { high, ends: (lo, hi), lines, marks: RefCell::default() }
        }).collect();
        let panes = Rc::new(panes);
        *self.shape.borrow_mut() = Some(Shape { view, left, size: (wide, high), log: self.log, curves, panes: panes.clone() });
        panes
    }

    fn paint(&mut self, b: Bounds<Pixels>, w: &mut Window, cx: &mut App) {
        let t = self.theme.clone();
        let plot = Bounds::new(point(b.left() + px(LEFT), b.top() + px(TOP)), size((b.size.width - px(LEFT + RIGHT)).max(px(10.)), (b.size.height - px(TOP + BOTTOM)).max(px(10.))));
        self.plot = Some(plot);
        let word = |w: &mut Window, cx: &mut App, s: String, at: Point<Pixels>, ink: Hsla, align: TextAlign, big: f32| {
            let run = TextRun { len: s.len(), font: font(t.font_mono), color: ink, background_color: None, underline: None, strikethrough: None };
            let l = w.text_system().shape_line(s.into(), px(big), &[run], None);
            let x = match align {
                TextAlign::Right => at.x - l.width,
                TextAlign::Center => at.x - l.width / 2.,
                _ => at.x,
            };
            let width = l.width;
            l.paint(point(x, at.y), px(big + 4.), TextAlign::Left, None, w, cx).ok();
            width
        };
        if self.curves.is_empty() {
            word(w, cx, self.empty.to_string(), plot.center() - point(px(0.), px(8.)), c(t.ink_3), TextAlign::Center, 12.);
            return;
        }
        let mut units: Vec<&'static str> = vec![];
        for x in &self.curves {
            if !units.contains(&x.unit) {
                units.push(x.unit);
            }
        }
        let (from, to) = self.view.unwrap_or_else(|| self.all());
        let wide = f64::from(f32::from(plot.size.width));
        let sx = |x: f64| plot.left() + px(((x - from) / (to - from) * wide) as f32);
        // The axis.
        let marks: Vec<(f64, String, bool)> = if self.log {
            let mut v = vec![];
            for d in from.floor() as i32..=to.ceil() as i32 {
                for k in 1..10 {
                    let x = 10f64.powi(d) * f64::from(k);
                    let p = x.log10();
                    if p >= from - 1e-9 && p <= to + 1e-9 {
                        let few = to - from < 1.2;
                        v.push((p, if k == 1 || few && matches!(k, 2 | 5) { tick(x, x, self.axis_unit) } else { String::new() }, k == 1));
                    }
                }
            }
            v
        } else {
            let (step, v) = steps(from, to, (wide / 95.).max(2.));
            v.into_iter().map(|x| (x, tick(x, step, self.axis_unit), true)).collect()
        };
        for (x, label, strong) in marks {
            let at = sx(x);
            w.paint_quad(fill(Bounds::new(point(at, plot.top()), size(px(1.), plot.size.height)), c(t.line).opacity(if strong { 0.6 } else { 0.3 })));
            if !label.is_empty() {
                // At the edges a label stands inside, or half of it would be cut off.
                let side = if at + px(26.) > b.right() { (b.right() - px(3.), TextAlign::Right) } else { (at, TextAlign::Center) };
                word(w, cx, label, point(side.0, plot.bottom() + px(5.)), c(t.ink_3), side.1, 10.5);
            }
        }
        if self.axis.chars().count() <= 5 {
            word(w, cx, self.axis.to_string(), point(b.left() + px(6.), plot.bottom() + px(5.)), c(t.ink_3), TextAlign::Left, 10.5);
        }
        let gap = 12.;
        let high = (f32::from(plot.size.height) - gap * (units.len() - 1) as f32) / units.len() as f32;
        let panes = self.panes(&units, (from, to), f32::from(plot.left()), (f32::from(plot.size.width), high));
        let mut tags: Vec<(Point<Pixels>, String, Hsla)> = vec![];
        let seek = self.hover.or(self.cursors.first().copied());
        for (n, unit) in units.iter().enumerate() {
            let top = plot.top() + px(n as f32 * (high + gap));
            let pane = Bounds::new(point(plot.left(), top), size(plot.size.width, px(high)));
            let (lo, hi) = panes[n].ends;
            let sy = |y: f64| pane.bottom() - px(((y - lo) / (hi - lo) * f64::from(high)) as f32);
            // A soft fill, no frame (no borders, ever).
            w.paint_quad(fill(pane, c(t.surface_sunken).opacity(0.7)).corner_radii(px(8.)));
            let (step, lines) = steps(lo, hi, f64::from(high / 34.).clamp(2., 10.));
            for y in lines {
                let zero = y.abs() < step * 1e-6;
                w.paint_quad(fill(Bounds::new(point(pane.left(), sy(y)), size(pane.size.width, px(1.))), c(if zero { t.line_strong } else { t.line }).opacity(if zero { 0.9 } else { 0.55 })));
                word(w, cx, tick(y, step, unit), point(pane.left() - px(6.), sy(y) - px(7.)), c(t.ink_3), TextAlign::Right, 10.5);
            }
            w.with_content_mask(Some(gpui::ContentMask { bounds: pane }), |w| {
                for (i, mark) in panes[n].marks(f32::from(pane.bottom()), high / panes[n].high, &self.curves).iter() {
                    let ink = self.curves[*i].ink;
                    match mark {
                        Mark::Dot(x, y) => w.paint_quad(fill(Bounds::centered_at(point(px(*x), px(*y)), size(px(3.), px(3.))), ink)),
                        Mark::Stroke(path) => w.paint_path(path.clone(), ink),
                    }
                }
            });
            if let Some(at_x) = seek {
                for x in self.curves.iter().filter(|x| x.unit == *unit) {
                    let mut all = if x.run > 0 { at_runs(x, at_x) } else { self.value(x, at_x).into_iter().collect() };
                    // Many curves of a sweep: the lowest and the highest speak for them.
                    if all.len() > 8 {
                        all.sort_by(f64::total_cmp);
                        all = vec![all[0], all[all.len() - 1]];
                    }
                    for y in all {
                        tags.push((point(sx(self.go(at_x)), sy(y)), si(y, unit), x.ink));
                    }
                }
            }
        }
        // Where the words at the cursors are, so that no value covers them.
        let mut taken: Vec<Label> = vec![];
        for (n, x) in self.cursors.iter().enumerate() {
            let at = sx(self.go(*x));
            w.paint_quad(fill(Bounds::new(point(at, plot.top()), size(px(1.5), plot.size.height)), c(t.action)));
            let s = format!("{} {}", ["A", "B"][n.min(1)], si(*x, self.axis_unit));
            let from = point(at + px(5.), plot.top() + px(2. + 14. * n as f32));
            let wide = word(w, cx, s, from, c(t.action), TextAlign::Left, 10.5);
            taken.push(Label { left: from.x.into(), top: from.y.into(), wide: wide.into(), high: 14.5 });
        }
        if let Some(x) = self.hover {
            let at = sx(self.go(x));
            w.paint_quad(fill(Bounds::new(point(at, plot.top()), size(px(1.), plot.size.height)), c(t.ink_3).opacity(0.6)));
            if self.cursors.is_empty() {
                let from = point(at + px(5.), plot.top() + px(2.));
                let wide = word(w, cx, si(x, self.axis_unit), from, c(t.ink_2), TextAlign::Left, 10.5);
                taken.push(Label { left: from.x.into(), top: from.y.into(), wide: wide.into(), high: 14.5 });
            }
        }
        // The values beside their curves, moved apart where they would cover each other or the words at a cursor.
        tags.sort_by(|a, b| f32::from(a.0.y).total_cmp(&f32::from(b.0.y)));
        let (mut lines, mut places) = (vec![], vec![]);
        for (p, s, ink) in tags {
            w.paint_quad(fill(Bounds::centered_at(p, size(px(7.), px(7.))), ink).corner_radii(px(3.5)));
            let run = TextRun { len: s.len(), font: font(t.font_mono), color: gpui::white(), background_color: None, underline: None, strikethrough: None };
            let l = w.text_system().shape_line(s.into(), px(11.), &[run], None);
            let width = l.width + px(10.);
            let left = if p.x + px(10.) + width > plot.right() { p.x - px(10.) - width } else { p.x + px(10.) };
            places.push(Label { left: left.into(), top: f32::from(p.y) - 8., wide: width.into(), high: 16. });
            lines.push((l, ink));
        }
        set_apart(&mut places, &taken, (f32::from(plot.top()) - 8., plot.bottom().into()));
        for ((l, ink), at) in lines.into_iter().zip(places) {
            w.paint_quad(fill(Bounds::new(point(px(at.left), px(at.top)), size(px(at.wide), px(at.high))), ink).corner_radii(px(4.)));
            l.paint(point(px(at.left + 5.), px(at.top)), px(at.high), TextAlign::Left, None, w, cx).ok();
        }
    }
}

/// The place of a few words on the chart, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Label {
    left: f32,
    top: f32,
    wide: f32,
    high: f32,
}

impl Label {
    fn covers(&self, o: &Label) -> bool {
        self.left < o.left + o.wide && o.left < self.left + self.wide && self.top < o.top + o.high && o.top < self.top + self.high
    }
}

/// Moves labels up or down until none covers a different one or one of `taken`. They come in the order of their tops, and keep it.
/// They stay between `top` and `bottom`. When there is no room for all of them there, they go on below `bottom`.
fn set_apart(labels: &mut [Label], taken: &[Label], (top, bottom): (f32, f32)) {
    let mut from = f32::NEG_INFINITY;
    for l in labels.iter_mut() {
        l.top = l.top.max(from);
        while let Some(t) = taken.iter().find(|t| t.covers(l)) {
            l.top = t.top + t.high + 1.;
        }
        from = l.top + l.high;
    }
    // Under the plot are the numbers of the axis: what went past its end goes back up, and pushes what is over it.
    let down: Vec<f32> = labels.iter().map(|l| l.top).collect();
    let mut to = bottom;
    for l in labels.iter_mut().rev() {
        l.top = l.top.min(to - l.high);
        while let Some(t) = taken.iter().find(|t| t.covers(l)) {
            l.top = t.top - l.high - 1.;
        }
        to = l.top;
    }
    if labels.first().is_some_and(|l| l.top < top) {
        labels.iter_mut().zip(down).for_each(|(l, y)| l.top = y);
    }
}

/// Where a part of a line is too small to be seen as a line, one sample or a short burst between two holes: its place.
fn speck(keep: &[(f32, f32)]) -> Option<(f32, f32)> {
    let first = *keep.first()?;
    keep.iter().all(|p| (p.0 - first.0).abs() < 2. && (p.1 - first.1).abs() < 2.).then_some(first)
}

/// What is painted of one line, whose heights are counted from `bottom` and are `stretch` times as large.
fn mark(pieces: &[Vec<(f32, f32)>], bottom: f32, stretch: f32, dashed: bool) -> Option<Mark> {
    // One sample alone between two holes is still seen.
    if let Some((a, b)) = speck(&pieces.concat()) {
        return Some(Mark::Dot(a, bottom + b * stretch));
    }
    if pieces.iter().all(|k| k.len() < 2) {
        return None;
    }
    let mut p = PathBuilder::stroke(px(1.75));
    if dashed {
        p = p.dash_array(&[px(6.), px(4.)]);
    }
    for keep in pieces.iter().filter(|k| k.len() > 1) {
        p.move_to(point(px(keep[0].0), px(bottom + keep[0].1 * stretch)));
        for k in &keep[1..] {
            p.line_to(point(px(k.0), px(bottom + k.1 * stretch)));
        }
    }
    p.build().ok().map(Mark::Stroke)
}

/// The places on the screen that a line goes through, in the pieces that are drawn. A piece runs over the points joined by
/// lines that reach into the view (where many points share a pixel, only the lowest and the highest of them count), so it has one point outside on each side and goes to the edge. x need not rise: a curve
/// that leaves the view and comes back is drawn in several pieces.
fn drawn(x: &[f64], y: &[f64], go: impl Fn(f64) -> f64, (from, to): (f64, f64), sx: impl Fn(f64) -> f32, sy: impl Fn(f64) -> f32) -> Vec<Vec<(f32, f32)>> {
    let edge = (to - from) * 0.01;
    let mut pieces = vec![];
    let mut piece = Piece::default();
    let mut before: Option<(f64, (f32, f32))> = None;
    for (a, v) in x.iter().zip(y) {
        let g = go(*a);
        if !g.is_finite() || !v.is_finite() {
            continue;
        }
        let p = (sx(g), sy(*v));
        if let Some((was, q)) = before {
            if was.max(g) >= from - edge && was.min(g) <= to + edge {
                if piece.col.is_none() {
                    piece.add(q);
                }
                piece.add(p);
            } else if piece.col.is_some() {
                pieces.push(std::mem::take(&mut piece).end());
            }
        }
        before = Some((g, p));
    }
    if piece.col.is_some() {
        pieces.push(piece.end());
    }
    // One sample alone, as between two holes, has no segment: it is a piece of its own when it is in the view.
    let mut finite = x.iter().zip(y).map(|(a, v)| (go(*a), *v)).filter(|(g, v)| g.is_finite() && v.is_finite());
    if let (Some((g, v)), None) = (finite.next(), finite.next())
        && g >= from - edge
        && g <= to + edge
    {
        pieces.push(vec![(sx(g), sy(v))]);
    }
    pieces
}

/// One piece of a line while it is put together.
#[derive(Default)]
struct Piece {
    out: Vec<(f32, f32)>,
    /// The column, its lowest and highest, the last one, and whether the lowest came before the highest: drawn the
    /// other way round, a falling line has a comb of little teeth.
    col: Option<(i32, f32, f32, f32, bool)>,
}

impl Piece {
    fn add(&mut self, p: (f32, f32)) {
        let k = (p.0 * 1.5) as i32;
        match &mut self.col {
            Some((at, lo, hi, last, up)) if *at == k => {
                if p.1 < *lo { (*lo, *up) = (p.1, false) }
                if p.1 > *hi { (*hi, *up) = (p.1, true) }
                *last = p.1;
            }
            _ => {
                self.column();
                self.out.push(p);
                self.col = Some((k, p.1, p.1, p.1, true));
            }
        }
    }

    /// Writes what the column that is left stands for.
    fn column(&mut self) {
        if let Some((at, lo, hi, last, up)) = self.col.take() {
            let x = at as f32 / 1.5;
            if hi - lo > 1. {
                self.out.extend(if up { [(x, lo), (x, hi)] } else { [(x, hi), (x, lo)] });
            }
            self.out.push((x, last));
        }
    }

    fn end(mut self) -> Vec<(f32, f32)> {
        self.column();
        self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_as_on_an_instrument() {
        for (v, s) in [(4700., "4.70 kV"), (0.0033, "3.30 mV"), (999.96, "1.00 kV"), (-1.5e-6, "-1.50 µV"), (0., "0 V"), (123.4, "123 V"), (f64::NAN, "–"), (1000., "1.00 kV"), (3.125 - 1e-15, "3.13 V"), (3.125, "3.13 V")] {
            assert_eq!(si(v, "V"), s);
        }
        assert_eq!((tick(0.002, 0.001, "s"), tick(0., 0.5, "V"), tick(1.5, 0.5, "V"), tick(1e5, 1e5, "Hz")), ("2 ms".into(), "0".into(), "1.5 V".into(), "100 kHz".into()));
        // Units that nobody writes with a letter for the size, and never a row of zeros.
        for (v, unit, s) in [(189.31, "rpm", "189 rpm"), (12_000., "rpm", "12000 rpm"), (0.0025, "m", "0.0025 m"), (2e-4, "m", "2.00e-4 m"), (0.125, "m/s", "0.125 m/s"), (-35.04, "°", "-35 °"), (98.76, "%", "98.8 %"), (1234.5, "m", "1235 m"), (0., "rpm", "0 rpm"), (5e6, "", "5.00 M")] {
            assert_eq!(si(v, unit), s);
        }
        for (v, step, unit, s) in [(0.002, 0.001, "m", "0.002 m"), (0.0004, 0.0002, "m", "4e-4 m"), (0.0012, 0.0002, "m", "1.2e-3 m"), (150., 50., "rpm", "150 rpm"), (20_000., 5000., "rpm", "20000 rpm"), (1.5, 0.5, "m/s", "1.5 m/s"), (0., 50., "rpm", "0"), (5e6, 1e6, "", "5 M")] {
            assert_eq!(tick(v, step, unit), s);
        }
        let (step, v) = steps(0., 10., 5.);
        assert_eq!((step, v.len()), (2., 6));
        assert!(steps(1., 1., 5.).1.is_empty());
    }

    #[test]
    fn a_number_without_a_unit_never_reads_as_metres() {
        assert_eq!((si(0.8, ""), si(-0.05, ""), si(2e-4, ""), si(1.5, ""), si(5e6, "")), ("0.8".into(), "-0.05".into(), "2.00e-4".into(), "1.50".into(), "5.00 M".into()));
        assert_eq!((tick(0.8, 0.2, ""), tick(0.5, 0.5, ""), tick(1.5, 0.5, "")), ("0.8".into(), "0.5".into(), "1.5".into()));
    }

    #[test]
    fn a_lone_sample_is_a_dot() {
        let (sx, sy) = (|v: f64| v as f32 * 3., |v: f64| v as f32);
        let x = [1., 1.1, 1.2, 1.3, 95., 300.];
        let y = [10.; 6];
        let seen: Vec<bool> = parts(&x, 1.).into_iter().map(|p| speck(&drawn(&x[p.clone()], &y[p], |v| v, (0., 300.), sx, sy).concat()).is_some()).collect();
        assert_eq!(seen, [true, true, true], "the burst and both lone samples are dots");
        assert_eq!(speck(&drawn(&[0., 50.], &[1., 1.], |v| v, (0., 300.), sx, sy).concat()), None, "a line is a line");
    }

    #[test]
    fn a_curve_is_cut_at_its_holes_and_every_run_has_its_value() {
        assert_eq!(parts(&[0., 0.1, 0.2, 60.2, 60.3], 1.), [0..3, 3..5]);
        assert_eq!(parts(&[0., 1., 2.], f64::INFINITY), [0..3]);
        let c = |x: Vec<f64>, y: Vec<f64>, run| Curve { name: "a".into(), unit: "V", ink: gpui::black(), x: Rc::new(x), y: Rc::new(y), run, dashed: false };
        assert_eq!(at_runs(&c(vec![0., 1., 0., 1.], vec![0., 1., 5., 6.], 2), 0.5), [0.5, 5.5]);
        assert_eq!(at_runs(&c(vec![0., 1.], vec![0., 1.], 0), 0.5), [0.5]);
    }

    #[test]
    fn a_curve_is_read_between_its_points_in_either_direction() {
        let c = |x: Vec<f64>, y: Vec<f64>, run| Curve { name: "a".into(), unit: "V", ink: gpui::black(), x: Rc::new(x), y: Rc::new(y), run, dashed: false };
        assert_eq!(at(&c(vec![0., 1., 2.], vec![0., 10., 0.], 0), 0.5), Some(5.));
        assert_eq!(at(&c(vec![2., 1., 0.], vec![0., 10., 0.], 0), 0.5), Some(5.));
        assert_eq!(at(&c(vec![0., 1., 0., 1.], vec![0., 1., 5., 6.], 2), 0.5), Some(0.5));
        assert_eq!(at(&c(vec![0., 1.], vec![0., 1.], 0), 3.), None);
    }

    /// The sizes are those of a real window: the plot goes from 557 to 754, and the cursor at 930 has "A 5.00 ms" over its top,
    /// from 559 to 573.5. The good curve is at 573 there, so its value would be from 565 to 581, on the words of the cursor.
    #[test]
    fn no_value_covers_a_different_one_or_the_words_of_a_cursor() {
        let value = |y: f32| Label { left: 940., top: y - 8., wide: 50., high: 16. };
        let cursor = Label { left: 935., top: 559., wide: 57., high: 14.5 };
        let placed = |ys: &[f32], taken: &[Label], plot: (f32, f32)| {
            let mut all: Vec<Label> = ys.iter().map(|y| value(*y)).collect();
            set_apart(&mut all, taken, plot);
            for (i, a) in all.iter().enumerate() {
                assert!(!taken.iter().chain(&all[i + 1..]).any(|b| a.covers(b)), "{a:?} covers one of {taken:?} or {all:?}");
            }
            all.iter().map(|l| l.top).collect::<Vec<f32>>()
        };
        let plot = (549., 754.);
        assert!(cursor.covers(&value(573.)), "without this it does");
        // One pixel under the words of the cursor: 559 + 14.5 + 1. The value of the other curve stays at its curve.
        assert_eq!(placed(&[573., 740.], &[cursor], plot), [574.5, 732.]);
        // A second cursor at the same place has its words from 573 to 587.5, and both values are at the top.
        assert_eq!(placed(&[573., 574.], &[cursor, Label { top: 573., ..cursor }], plot), [588.5, 604.5]);
        // Both curves at 0 V, at the bottom: the lower value ends with the plot, and the other one is over it.
        assert_eq!(placed(&[744., 745.], &[cursor], plot), [722., 738.]);
        // Words that end left of the values are not in their way.
        assert_eq!(placed(&[573.], &[Label { left: 800., ..cursor }], plot), [565.]);
        // No room for three values in 40 pixels: they still do not cover each other.
        assert_eq!(placed(&[573., 574., 575.], &[], (557., 597.)), [565., 581., 597.]);
    }

    /// 100.1 - (100.1 - 0.1) is one step below 0.1: a zoom out or a drag of the whole range must not end the app.
    #[gpui::test]
    fn a_view_of_the_whole_range_is_held_where_it_is(cx: &mut gpui::TestAppContext) {
        let chart = cx.new(|cx| Chart::new(crate::tokens::theme(quarter_shell::theme::Mode::Light), cx));
        chart.update(cx, |chart, _| {
            for (l, r) in [(0.1, 100.1), (0.02, 12.3), (-0.0005, 0.0095), (0.0001, 1.)] {
                chart.curves = vec![Curve { name: "a".into(), unit: "V", ink: gpui::black(), x: Rc::new(vec![l, r]), y: Rc::new(vec![0., 1.]), run: 0, dashed: false }];
                // As it is, pulled to the left, pulled to the right, and wider than all.
                for view in [(l, r), (l - 1., r - 1.), (l + 1., r + 1.), (l - 1., r + 1.)] {
                    let (a, b) = chart.held(view);
                    assert!(a == l && (b - r).abs() <= 1e-12 * r.abs(), "{l}..{r}: {view:?} is held as {a}..{b}");
                }
            }
        });
    }

    /// A press beside a chart draws the window again, and the 120000 points of a log are not gone through for that.
    #[gpui::test]
    fn the_lines_are_worked_out_once_until_something_changes(cx: &mut gpui::TestAppContext) {
        let chart = cx.new(|cx| Chart::new(crate::tokens::theme(quarter_shell::theme::Mode::Light), cx));
        chart.update(cx, |chart, _| {
            let curve = |top: f64| Curve { name: "a".into(), unit: "V", ink: gpui::black(), x: Rc::new(vec![0., 1., 2.]), y: Rc::new(vec![0., top, 0.]), run: 0, dashed: false };
            chart.curves = vec![curve(10.)];
            let of = |chart: &Chart, view, high| chart.panes(&["V"], view, 62., (200., high));
            let first = of(chart, (0., 2.), 100.);
            // 0 to 10 with 8 % around it is -0.8 to 10.8, so 10 stands at 10.8 / 11.6 of the height.
            assert!((first[0].ends.0 + 0.8).abs() < 1e-12 && (first[0].ends.1 - 10.8).abs() < 1e-12);
            let top = first[0].lines[0].1[0].iter().map(|p| p.1).fold(0f32, f32::min);
            assert!((top + 100. * 10.8 / 11.6).abs() < 1e-3, "{top}");
            // Another colour is no other line.
            chart.curves[0].ink = gpui::white();
            assert!(Rc::ptr_eq(&first, &of(chart, (0., 2.), 100.)));
            // A page that comes in is a few pixels lower: the same lines, which say what height they are of.
            assert!(Rc::ptr_eq(&first, &of(chart, (0., 2.), 92.)) && first[0].high == 100.);
            // The strokes too are made once for a place, and again for another place.
            let strokes = first[0].marks(300., 1., &chart.curves);
            assert!(matches!(strokes[..], [(0, Mark::Stroke(_))]));
            assert!(Rc::ptr_eq(&strokes, &first[0].marks(300., 1., &chart.curves)) && !Rc::ptr_eq(&strokes, &first[0].marks(301., 1., &chart.curves)));
            // A zoom, a new size, a hole and other numbers are.
            assert!(!Rc::ptr_eq(&first, &of(chart, (0., 1.), 100.)) && !Rc::ptr_eq(&first, &of(chart, (0., 2.), 50.)));
            chart.hole = Some(|_| 0.5);
            assert_eq!(of(chart, (0., 2.), 100.)[0].lines.len(), 3, "cut at both holes");
            chart.curves = vec![curve(20.)];
            assert!(of(chart, (0., 2.), 100.)[0].ends.1 > 20.);
        });
    }

    /// x need not rise: one column over another, or a sweep that goes up and back.
    #[test]
    fn a_curve_that_goes_back_keeps_every_point_in_sight() {
        let screen = |x: &[f64], y: &[f64], seen: (f64, f64)| drawn(x, y, |a| a, seen, |g| g as f32 * 100., |v| v as f32 * 100.).concat();
        let has = |all: &[(f32, f32)], x: f32, y: f32| all.contains(&(x, y));
        let all = screen(&[0., 10., 1., 2., 3.], &[0., 1., 2., 3., 4.], (0., 4.));
        for (x, y) in [(100., 200.), (200., 300.), (300., 400.)] {
            assert!(has(&all, x, y), "the point at {x} is not drawn: {all:?}");
        }
        // Falling from right of the view into it.
        let all = screen(&[9., 8., 3., 2.], &[0., 1., 2., 3.], (0., 4.));
        assert!(has(&all, 300., 200.) && has(&all, 200., 300.), "{all:?}");
        // Left of the view and back: the line goes out and in again, not straight across.
        let all = screen(&[2., -10., 3.], &[0., 1., 2.], (0., 4.));
        assert!(has(&all, 200., 0.) && has(&all, -1000., 100.) && has(&all, 300., 200.), "{all:?}");
        // A rising curve has one point outside on each side, and no more of them.
        let x: Vec<f64> = (0..10).map(f64::from).collect();
        let all = screen(&x, &x, (3., 5.));
        assert!(all.iter().all(|p| (200. ..=600.).contains(&p.0)) && has(&all, 200., 200.) && has(&all, 600., 600.), "{all:?}");
    }
}
