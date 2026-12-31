//! A part in three dimensions, in a window. A drag turns it, the right button moves it, the wheel goes closer to where
//! the pointer is, a double press shows all of it. A press on a face says what that face is, and a second one how far
//! the two are apart. The picture itself is worked out by `quarter-solid`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, Bounds, Context, Div, EventEmitter, FontWeight, Hsla, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, PinchEvent, Pixels, Point,
    RenderImage, Role, ScrollDelta, ScrollEvent, SharedString, Stateful, TextAlign, TextRun, Window, canvas, div, font, point, prelude::*, px,
};
use quarter_shell::theme::{Mode, Theme};
use quarter_solid::compare::mm;
use quarter_solid::vec::{V, dot};
use quarter_solid::{Between, Camera, Cut, Form, Layer, Picture, Scene, Surface, between, draw, surface};

use crate::look::{c, icon, icon_button};
use crate::motion::Glide;

/// The names of the six sides and the corner view, with where they look from (turn, tilt). The one list: the word track
/// over a 3D view and an app's "look.*" commands both read it, so no app keeps a copy of its own.
pub const SIDES: [(&str, f32, f32); 7] = [("Corner", -35., 28.), ("Front", 0., 0.), ("Back", 180., 0.), ("Left", 270., 0.), ("Right", 90., 0.), ("Top", 0., 90.), ("Bottom", 0., -90.)];

/// The words of the sides, for the word track.
const SIDE_WORDS: [&str; 7] = ["Corner", "Front", "Back", "Left", "Right", "Top", "Bottom"];

/// Where a command such as "look.front" looks from, by the side's name.
pub fn side(command: &str) -> Option<(f32, f32)> {
    let name = command.strip_prefix("look.")?;
    SIDES.iter().find(|s| s.0.eq_ignore_ascii_case(name)).map(|s| (s.1, s.2))
}

/// The id and the title of each side's command: "look.front", "Front view".
pub fn side_commands() -> impl Iterator<Item = (String, String)> {
    SIDES.iter().map(|s| (format!("look.{}", s.0.to_lowercase()), format!("{} view", s.0)))
}
const STILL: Duration = Duration::from_millis(140);

pub struct Pressed {
    pub layer: usize,
    pub face: u32,
    pub spot: V,
    pub surface: Surface,
}

pub enum SolidEvent {
    /// Something, or nothing, is picked now.
    Picked,
    /// Where the page does the picking: a triangle and an edge under the pointer, and the spot. The triangle is one of `layer`.
    Pressed { layer: usize, face: Option<u32>, wire: Option<usize>, spot: V },
    /// With [`SolidView::pen`] on, the left button is the page's: the line of sight through the pointer.
    Pen(Pen),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Down,
    Move,
    Up,
}

/// The pointer on a drawing: a spot in front of everything, the way a person looks, and how many mm a pixel is.
#[derive(Clone, Copy, Debug)]
pub struct Pen {
    pub act: Act,
    pub from: V,
    pub way: V,
    pub mm: f32,
    /// The button is down.
    pub held: bool,
    pub twice: bool,
    /// The key that lets the pointer catch nothing, and the one that picks more.
    pub loose: bool,
    pub more: bool,
}

/// Something drawn over the part, in the space of the part.
pub enum Over {
    Line { at: Vec<V>, ink: Hsla, wide: f32, dashed: bool },
    Dot { at: V, ink: Hsla, full: bool },
    /// `off` goes along the part too, but is so many pixels long however close somebody looks.
    Text { at: V, off: V, text: SharedString, ink: Hsla, back: Hsla },
}

pub struct SolidView {
    pub theme: Theme,
    pub layers: Vec<Layer>,
    /// Colours for the marks of the layers.
    pub inks: Vec<[u8; 3]>,
    pub picked: Vec<Pressed>,
    pub edges: bool,
    pub ground: bool,
    /// The page picks, and not this view: it gives the edges to press, and says what is lit.
    pub wires: Option<Arc<Vec<Vec<V>>>>,
    pub lit_wires: Vec<usize>,
    hot: Option<usize>,
    /// Lines over the part, such as the drawing of a step.
    pub sketch: Vec<Vec<V>>,
    /// The left button draws, and the right one moves the view. What is drawn so far stands in `over`.
    pub pen: bool,
    pub over: Vec<Over>,
    /// Kept free at the right of the tools, for a button of the page.
    pub room: f32,
    /// Stands in a page that scrolls: the wheel is the page's, unless Ctrl is held.
    pub calm: bool,
    /// What is shown when nothing is picked.
    pub hint: SharedString,
    camera: Camera,
    going: Option<(Camera, Camera, Glide)>,
    /// Along x, y or z, and how far through it, from 0 to 1.
    cut: Option<(usize, f32)>,
    low: V,
    high: V,
    image: Option<Arc<RenderImage>>,
    picture: Option<Picture>,
    drawn: Option<(usize, usize, usize)>,
    /// How many pictures were worked out, for a test to see that a paint with nothing new costs nothing.
    draws: u32,
    /// The size in device pixels at the last paint. When it changes, the window is being resized.
    size: (f32, f32),
    place: Bounds<Pixels>,
    grab: Option<(Point<Pixels>, Point<Pixels>, bool)>,
    slide: Option<Bounds<Pixels>>,
    moved: Instant,
    waiting: bool,
    /// Not seen yet, so it still has to find how much fits in its place.
    fresh: bool,
    /// One body in full, and the rest seen through.
    lit: Option<[Layer; 2]>,
    /// Takes the faces of the surfaces that are picked, once for each press.
    marks: Vec<(usize, u32, [u8; 3])>,
}

impl EventEmitter<SolidEvent> for SolidView {}

fn rgb(hex: &str) -> [u8; 3] {
    let c = c(hex).to_rgb();
    [c.r, c.g, c.b].map(|x| (x * 255. + 0.5) as u8)
}

/// The box around everything that is shown.
fn around(layers: &[Layer]) -> (V, V) {
    layers.iter().filter(|l| !l.shape.model.points.is_empty()).fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), l| {
        ([0, 1, 2].map(|k| lo[k].min(l.shape.low[k] + l.shift[k])), [0, 1, 2].map(|k| hi[k].max(l.shape.high[k] + l.shift[k])))
    })
}

impl SolidView {
    pub fn new(theme: Theme, layers: Vec<Layer>) -> SolidView {
        let mut s = SolidView {
            theme,
            layers: vec![],
            inks: vec![],
            picked: vec![],
            edges: true,
            ground: true,
            calm: false,
            wires: None,
            lit_wires: vec![],
            hot: None,
            sketch: vec![],
            pen: false,
            over: vec![],
            room: 8.,
            hint: "Click a face to measure it, and a second one for the distance.".into(),
            camera: Camera::around([-1.; 3], [1.; 3]),
            going: None,
            cut: None,
            low: [0.; 3],
            high: [0.; 3],
            image: None,
            picture: None,
            drawn: None,
            draws: 0,
            size: (0., 0.),
            place: Bounds::default(),
            grab: None,
            slide: None,
            moved: Instant::now() - STILL,
            waiting: false,
            fresh: true,
            marks: vec![],
            lit: None,
        };
        s.put(layers);
        s.camera = Camera::around(s.low, s.high);
        s
    }

    fn put(&mut self, layers: Vec<Layer>) {
        self.layers = layers;
        let (lo, hi) = around(&self.layers);
        if lo[0] <= hi[0] {
            (self.low, self.high) = (lo, hi);
        }
        (self.picked, self.marks, self.lit, self.drawn) = (vec![], vec![], None, None);
    }

    /// Other shapes from the same spot, as after a change to a size.
    pub fn show(&mut self, layers: Vec<Layer>, cx: &mut Context<Self>) {
        let before = (self.low, self.high);
        self.put(layers);
        // Something of quite another size would be out of the picture.
        let wide = |a: V, b: V| quarter_solid::vec::len(quarter_solid::vec::sub(b, a));
        let (a, b) = (wide(before.0, before.1), wide(self.low, self.high));
        if !self.pen && (b > a * 1.5 || b < a / 1.5) {
            self.camera = Camera { turn: self.camera.turn, tilt: self.camera.tilt, ..Camera::around(self.low, self.high) };
        }
        cx.notify();
    }

    /// Draws again, as after the colours or the marks of a layer changed.
    pub fn again(&mut self, cx: &mut Context<Self>) {
        self.drawn = None;
        cx.notify();
    }

    pub fn look_from(&mut self, turn: f32, tilt: f32, cx: &mut Context<Self>) {
        if self.fresh {
            (self.camera.turn, self.camera.tilt) = (turn, tilt);
            return cx.notify();
        }
        let to = self.fitted(turn, tilt);
        self.go(to, cx);
    }

    /// Looks from a side at one spot, with so many mm from the top of the picture to its foot.
    pub fn look_at(&mut self, turn: f32, tilt: f32, at: V, high: f32, cx: &mut Context<Self>) {
        self.fresh = false;
        self.go(Camera { at, turn, tilt, high }, cx);
    }

    /// Where a spot is in the picture, from its upper left corner, and so many pixels on from there.
    pub fn on_screen(&self, p: V, off: V) -> (f32, f32) {
        let ((x, y), (r, u, _)) = (self.camera.place(p, f32::from(self.place.size.width), f32::from(self.place.size.height)), self.camera.axes());
        (x + dot(off, r), y - dot(off, u))
    }

    fn sight(&self, act: Act, at: Point<Pixels>, held: bool, twice: bool, m: &Modifiers) -> Pen {
        let (w, h) = (f32::from(self.place.size.width), f32::from(self.place.size.height).max(1.));
        let ((r, u, way), mm) = (self.camera.axes(), self.camera.high / h);
        let (x, y) = ((f32::from(at.x - self.place.left()) - w / 2.) * mm, (h / 2. - f32::from(at.y - self.place.top())) * mm);
        Pen { act, from: [0, 1, 2].map(|k| self.camera.at[k] + r[k] * x + u[k] * y), way, mm, held, twice, loose: m.control || m.platform, more: m.shift }
    }

    /// Straight at something wide and low, all of it is closer than the box around it needs.
    fn fitted(&self, turn: f32, tilt: f32) -> Camera {
        let mut to = Camera { turn, tilt, ..Camera::around(self.low, self.high) };
        let (w, h) = (f32::from(self.place.size.width).max(1.), f32::from(self.place.size.height).max(1.));
        let (r, u, _) = to.axes();
        let half = quarter_solid::vec::mul(quarter_solid::vec::sub(self.high, self.low), 0.5);
        let reach = |v: V| v[0].abs() * half[0] + v[1].abs() * half[1] + v[2].abs() * half[2];
        // The row of views stands over the top, and the hint over the foot. The part goes into what is free between them.
        let (top, foot) = if h > 160. { (48., if self.hint.is_empty() && self.picked.is_empty() { 10. } else if w < 560. { 66. } else { 48. }) } else { (0., 0.) };
        to.high = (2. * reach(u) * h / (h - top - foot)).max(2. * reach(r) * h / w).max(1e-3) * 1.1;
        to.at = quarter_solid::vec::add(to.at, quarter_solid::vec::mul(u, (top - foot) / 2. * to.high / h));
        to
    }

    fn go(&mut self, mut to: Camera, cx: &mut Context<Self>) {
        // The short way around.
        to.turn = self.camera.turn + (to.turn - self.camera.turn + 540.).rem_euclid(360.) - 180.;
        let mut g = Glide::at(0.);
        g.go(1., cx);
        self.going = Some((self.camera, to, g));
        cx.notify();
    }

    pub fn fit(&mut self, cx: &mut Context<Self>) {
        let to = self.fitted(self.camera.turn, self.camera.tilt);
        self.go(to, cx);
    }

    /// Cuts through along the next of x, y and z, and then no more.
    pub fn next_cut(&mut self, cx: &mut Context<Self>) {
        self.cut = match self.cut {
            None => Some((0, 0.5)),
            Some((k, _)) if k < 2 => Some((k + 1, 0.5)),
            _ => None,
        };
        self.again(cx);
    }

    pub fn cut_at(&mut self, cut: Option<(usize, f32)>, cx: &mut Context<Self>) {
        self.cut = cut;
        self.again(cx);
    }

    /// Two faces, and how they lie to each other.
    pub fn apart(&self) -> Option<Between> {
        let [a, b] = self.picked.as_slice() else { return None };
        Some(between(&a.surface, a.spot, &b.surface, b.spot))
    }

    /// Lights up one body of the first layer, as when it is picked in a list.
    pub fn light(&mut self, body: Option<usize>, cx: &mut Context<Self>) {
        (self.picked, self.marks) = (vec![], vec![]);
        self.lit = body.and_then(|b| {
            let l = self.layers.first()?;
            let faces = l.shape.model.bodies.get(b)?.faces.clone();
            let tint = Arc::new((0..l.shape.model.faces.len()).map(|f| faces.contains(&f) as u8).collect::<Vec<_>>());
            let one = |only: u8| Layer { tint: tint.clone(), only: Some(only), ghost: only == 0, ..l.clone() };
            self.marks = faces.map(|f| (0, f as u32, if self.theme.mode == Mode::Dark { [120, 200, 130] } else { [242, 170, 60] })).collect();
            Some([one(1), one(0)])
        });
        self.again(cx);
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        (self.picked, self.marks, self.lit) = (vec![], vec![], None);
        cx.emit(SolidEvent::Picked);
        self.again(cx);
    }

    /// The edge within a few pixels of the pointer that nothing stands in front of.
    fn wire_at(&self, at: Point<Pixels>) -> Option<usize> {
        let (b, wires) = (self.place, self.wires.as_ref()?);
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        let p = (f32::from(at.x - b.left()), f32::from(at.y - b.top()));
        let k = self.drawn.map_or(1., |d| d.1 as f32 / h.max(1.));
        let away = self.camera.axes().2;
        let deep = |q: V| dot(quarter_solid::vec::sub(q, self.camera.at), away);
        let mut best: Option<(f32, usize)> = None;
        for (i, line) in wires.iter().enumerate() {
            for s in line.windows(2) {
                let (a, c) = (self.camera.place(s[0], w, h), self.camera.place(s[1], w, h));
                let (e, v) = ((c.0 - a.0, c.1 - a.1), (p.0 - a.0, p.1 - a.1));
                let t = ((e.0 * v.0 + e.1 * v.1) / (e.0 * e.0 + e.1 * e.1).max(1e-9)).clamp(0., 1.);
                let d = (v.0 - e.0 * t).hypot(v.1 - e.1 * t);
                if d > 7. || best.is_some_and(|b| b.0 <= d) {
                    continue;
                }
                let on = quarter_solid::vec::mix(s[0], s[1], t);
                let q = self.camera.place(on, w, h);
                // What lies in front at the edge itself, and around it, since an edge is thin.
                let hidden = [(0., 0.), (2., 0.), (-2., 0.), (0., 2.), (0., -2.)].iter().all(|o| self.picture.as_ref().and_then(|p| p.at((q.0 + o.0) * k, (q.1 + o.1) * k)).is_some_and(|f| deep(f.2) < deep(on) - self.camera.high * 0.012));
                if !hidden {
                    best = Some((d, i));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Colours faces, as the page wants it.
    pub fn mark(&mut self, faces: impl IntoIterator<Item = u32>, cx: &mut Context<Self>) {
        // Half of the blue, so the shape can still be read under it.
        let (a, b) = (rgb(self.theme.accent), if self.theme.mode == Mode::Dark { [142, 158, 184] } else { [176, 190, 212] });
        let ink = [0, 1, 2].map(|k| ((a[k] as u16 * 5 + b[k] as u16 * 4) / 9) as u8);
        self.marks = faces.into_iter().map(|f| (0, f, ink)).collect();
        self.again(cx);
    }

    fn press(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let k = self.drawn.map_or(1., |d| d.1 as f32 / f32::from(self.place.size.height).max(1.));
        let spot = self.picture.as_ref().and_then(|p| p.at(f32::from(at.x - self.place.left()) * k, f32::from(at.y - self.place.top()) * k));
        if self.wires.is_some() {
            let wire = self.wire_at(at);
            cx.emit(SolidEvent::Pressed { layer: spot.map_or(0, |s| s.0), face: spot.map(|s| s.1), wire, spot: spot.map_or([0.; 3], |s| s.2) });
            return;
        }
        let Some((layer, face, spot)) = spot else { return self.clear(cx) };
        let layer = if self.lit.take().is_some() { 0 } else { layer };
        let Some(l) = self.layers.get(layer) else { return };
        if self.picked.len() > 1 {
            self.picked.clear();
        }
        // A shape that was cut finer for its marks is measured on the whole one it came from.
        let found = match &l.whole {
            Some((whole, from)) => surface(whole, from[face as usize] as usize),
            None => surface(&l.shape, face as usize),
        };
        self.picked.push(Pressed { layer, face, spot, surface: found });
        let inks = [rgb(self.theme.accent), rgb("#d0522a")];
        let layers = &self.layers;
        self.marks = self.picked.iter().enumerate().flat_map(|(i, p)| {
            let faces: Vec<u32> = match &layers[p.layer].whole {
                Some((_, from)) => {
                    let of: std::collections::HashSet<u32> = p.surface.faces.iter().copied().collect();
                    (0..from.len() as u32).filter(|&f| of.contains(&from[f as usize])).collect()
                }
                None => p.surface.faces.clone(),
            };
            faces.into_iter().map(move |f| (p.layer, f, inks[i]))
        }).collect();
        cx.emit(SolidEvent::Picked);
        self.again(cx);
    }

    fn touched(&mut self, cx: &mut Context<Self>) {
        (self.moved, self.drawn) = (Instant::now(), None);
        self.settle(cx);
        cx.notify();
    }

    /// Once nothing moves and the size stays, it is drawn again with smooth edges.
    fn settle(&mut self, cx: &mut Context<Self>) {
        if !self.waiting {
            self.waiting = true;
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(STILL).await;
                    let done = this.update(cx, |s, cx| {
                        let done = s.moved.elapsed() >= STILL && s.grab.is_none();
                        if done {
                            (s.waiting, s.drawn) = (false, None);
                            cx.notify();
                        }
                        done
                    });
                    if done.unwrap_or(true) {
                        break;
                    }
                }
            })
            .detach();
        }
    }

    fn down(&mut self, e: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.going = None;
        if self.pen && e.button == MouseButton::Left {
            let p = self.sight(Act::Down, e.position, true, e.click_count > 1, &e.modifiers);
            return cx.emit(SolidEvent::Pen(p));
        }
        if e.click_count == 2 && e.button == MouseButton::Left {
            return self.fit(cx);
        }
        self.grab = Some((e.position, e.position, e.button != MouseButton::Left || e.modifiers.shift));
    }

    fn drag(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(b) = self.slide {
            if e.pressed_button.is_none() {
                self.slide = None;
            } else if let Some((_, at)) = &mut self.cut {
                *at = (f32::from(e.position.x - b.left()) / f32::from(b.size.width).max(1.)).clamp(0., 1.);
                self.touched(cx);
            }
            return;
        }
        if self.pen && self.grab.is_none() {
            let p = self.sight(Act::Move, e.position, e.pressed_button == Some(MouseButton::Left), false, &e.modifiers);
            return cx.emit(SolidEvent::Pen(p));
        }
        if self.grab.is_none() && self.wires.is_some() {
            let hot = self.wire_at(e.position);
            if hot != self.hot {
                self.hot = hot;
                cx.notify();
            }
        }
        let Some((from, last, slide)) = self.grab else { return };
        if e.pressed_button.is_none() {
            self.grab = None;
            return;
        }
        // A hand is never quite still, and a press is not a drag.
        if from == last && f32::from(e.position.x - from.x).hypot(f32::from(e.position.y - from.y)) < 4. {
            return;
        }
        let (dx, dy) = (f32::from(e.position.x - last.x), f32::from(e.position.y - last.y));
        if slide {
            self.camera.slide(dx, dy, f32::from(self.place.size.height));
        } else {
            self.camera.orbit(dx, dy);
        }
        self.grab = Some((from, e.position, slide));
        self.touched(cx);
    }

    fn up(&mut self, e: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.slide = None;
        if self.pen && e.button == MouseButton::Left {
            let p = self.sight(Act::Up, e.position, false, false, &e.modifiers);
            return cx.emit(SolidEvent::Pen(p));
        }
        let Some((from, last, slide)) = self.grab.take() else { return };
        if from == last && !slide && e.click_count < 2 {
            self.press(e.position, cx);
        }
    }

    fn closer(&mut self, by: f32, at: Point<Pixels>, cx: &mut Context<Self>) {
        let b = self.place;
        self.going = None;
        self.camera.zoom(by, f32::from(at.x - b.left()), f32::from(at.y - b.top()), f32::from(b.size.width), f32::from(b.size.height));
        self.touched(cx);
    }

    fn wheel(&mut self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.calm && !e.modifiers.secondary(cx) {
            return;
        }
        cx.stop_propagation();
        if e.modifiers == Modifiers::shift() && let ScrollDelta::Pixels(d) = e.delta {
            self.camera.slide(f32::from(d.x), f32::from(d.y), f32::from(self.place.size.height));
            return self.touched(cx);
        }
        let dy = match e.delta {
            ScrollDelta::Pixels(p) => f32::from(p.y),
            ScrollDelta::Lines(p) => p.y * 40.,
        };
        self.closer(0.998f32.powf(dy), e.position, cx);
    }

    fn pinch(&mut self, e: &PinchEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.closer(1. / (1. + e.delta).max(0.2), e.position, cx);
    }

    fn paint(&mut self, b: Bounds<Pixels>, w: &mut Window, cx: &mut Context<Self>) {
        self.place = b;
        if self.fresh && !self.layers.is_empty() && b.size.height > px(8.) {
            self.fresh = false;
            self.camera = self.fitted(self.camera.turn, self.camera.tilt);
        }
        if let Some((from, to, g)) = &self.going {
            let k = g.now(w);
            let mix = |a: f32, b: f32| a + (b - a) * k;
            self.camera = Camera { at: [0, 1, 2].map(|i| mix(from.at[i], to.at[i])), turn: mix(from.turn, to.turn), tilt: mix(from.tilt, to.tilt), high: mix(from.high.ln(), to.high.ln()).exp() };
            self.drawn = None;
            if k >= 1. {
                self.going = None;
            }
        }
        // A new size while a picture stands is a window being resized: quick pictures until it stays, as in a turn.
        let size = ((f32::from(b.size.width) * w.scale_factor()).round(), (f32::from(b.size.height) * w.scale_factor()).round());
        if size != self.size && self.drawn.is_some() {
            self.moved = Instant::now();
            self.settle(cx);
        }
        self.size = size;
        let still = self.going.is_none() && self.moved.elapsed() >= STILL && self.grab.is_none_or(|g| g.0 == g.1) && self.slide.is_none();
        let scale = w.scale_factor();
        let (wide, high) = ((f32::from(b.size.width) * scale).round().max(1.), (f32::from(b.size.height) * scale).round().max(1.));
        let faces: usize = self.layers.iter().map(|l| l.shape.model.faces.len()).sum();
        // A very large part is drawn coarser while it turns, so it turns at once.
        let coarse = if still { 1. } else if faces > 1_500_000 { 3. } else if wide * high > 3e6 || faces > 400_000 { 2. } else { 1. };
        let want = ((wide / coarse) as usize, (high / coarse) as usize, if still && wide * high < 9e6 { 2 } else { 1 });
        if self.drawn != Some(want) && want.0 > 8 && want.1 > 8 {
            let t = &self.theme;
            let dark = t.mode == Mode::Dark;
            let cut = self.cut.map(|(k, at)| {
                // The side that is nearer to the person goes, or there would be nothing to see.
                let side = if self.camera.axes().2[k] > 0. { -1. } else { 1. };
                let mut out = [0.; 3];
                out[k] = side;
                // A hair past both ends, so nothing of the part flickers there.
                Cut { out, at: side * (self.low[k] + (self.high[k] - self.low[k]) * (at * 1.002 - 0.001)) }
            });
            let step = 10f32.powf((self.camera.high / 12.).log10().floor());
            let scene = Scene {
                layers: match &self.lit {
                    Some(l) => l,
                    None => &self.layers,
                },
                inks: &self.inks,
                plain: if dark { [142, 158, 184] } else { [176, 190, 212] },
                back: rgb(t.surface_sunken),
                edge: if dark { [12, 14, 18] } else { [44, 54, 72] },
                open: if dark { [196, 120, 74] } else { [226, 148, 98] },
                picked: &self.marks,
                cut,
                edges: self.edges,
                haze: if self.lit.is_some() { 0.24 } else { 0.58 },
                ground: self.ground.then(|| (step, self.low[2] - self.camera.high * 1e-3, rgb(t.line_strong))),
            };
            let mut p = draw(&scene, &self.camera, want.0, want.1, want.2);
            // The colours move into the image on screen. The picture that stays only finds what is pressed.
            if let Some(buffer) = image::RgbaImage::from_raw(p.w as u32, p.h as u32, std::mem::take(&mut p.pixels)) {
                let fresh = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
                if let Some(old) = self.image.replace(fresh) {
                    w.drop_image(old).ok();
                }
            }
            (self.picture, self.drawn) = (Some(p), Some(want));
            self.draws += 1;
        }
        if let Some(i) = &self.image {
            w.paint_image(b, b, Default::default(), i.clone(), 0, false).ok();
        }
        self.compass(b, w, cx);
        let path = |s: &Self, l: &[V]| l.iter().map(|p| s.on(*p, b)).collect::<Vec<_>>();
        for l in &self.sketch {
            stroke(w, &path(self, l), 2., c(if self.theme.mode == Mode::Dark { "#f0b272" } else { "#d0522a" }));
        }
        for o in &self.over {
            match o {
                Over::Line { at, ink, wide, dashed: false } => stroke(w, &path(self, at), *wide, *ink),
                Over::Line { at, ink, wide, .. } => dashes(&path(self, at)).iter().for_each(|d| stroke(w, d, *wide, *ink)),
                Over::Dot { at, ink, full } => {
                    let at = self.on(*at, b);
                    let dot = |w: &mut Window, r: f32, ink: Hsla| w.paint_quad(gpui::fill(Bounds::centered_at(at, gpui::size(px(r), px(r))), ink).corner_radii(px(r / 2.)));
                    dot(w, 9., *ink);
                    if !full {
                        dot(w, 5., c(self.theme.surface));
                    }
                }
                Over::Text { at, off, text, ink, back } => {
                    let run = TextRun { len: text.len(), font: font(self.theme.font_ui), color: *ink, background_color: None, underline: None, strikethrough: None };
                    let l = w.text_system().shape_line(text.clone(), px(12.), &[run], None);
                    let (x, y) = self.on_screen(*at, *off);
                    let at = b.origin + point(px(x) - l.width / 2., px(y - 8.));
                    w.paint_quad(gpui::fill(Bounds::new(at - point(px(5.), px(1.)), gpui::size(l.width + px(10.), px(18.))), *back).corner_radii(px(5.)));
                    l.paint(at, px(16.), TextAlign::Left, None, w, cx).ok();
                }
            }
        }
        if let Some(all) = self.wires.clone().filter(|_| !self.pen) {
            for (i, l) in all.iter().enumerate() {
                let lit = self.lit_wires.contains(&i);
                if lit || self.hot == Some(i) {
                    stroke(w, &path(self, l), if lit { 4. } else { 3. }, c(self.theme.accent).opacity(if lit { 1. } else { 0.6 }));
                }
            }
        }
        if let [a, p] = self.picked.as_slice() {
            let (s, e) = (self.on(a.spot, b), self.on(p.spot, b));
            stroke(w, &[s, e], 1.5, c(self.theme.ink));
        }
        for p in &self.picked {
            let at = self.on(p.spot, b);
            w.paint_quad(gpui::fill(Bounds::centered_at(at, gpui::size(px(8.), px(8.))), c(self.theme.ink)).corner_radii(px(4.)));
            w.paint_quad(gpui::fill(Bounds::centered_at(at, gpui::size(px(5.), px(5.))), c(self.theme.surface)).corner_radii(px(2.5)));
        }
    }

    fn on(&self, p: V, b: Bounds<Pixels>) -> Point<Pixels> {
        let (x, y) = self.camera.place(p, f32::from(b.size.width), f32::from(b.size.height));
        b.origin + point(px(x), px(y))
    }

    /// Which way x, y and z are.
    fn compass(&self, b: Bounds<Pixels>, w: &mut Window, cx: &mut Context<Self>) {
        let (r, u, a) = self.camera.axes();
        let mid = point(b.left() + px(40.), b.bottom() - px(42.));
        let mut arms = [([1., 0., 0.], "x", "#d0443a"), ([0., 1., 0.], "y", "#2e8b46"), ([0., 0., 1.], "z", "#3b78e7")];
        // The one that points at the person comes last, over the others.
        arms.sort_by(|p, q| dot(q.0, a).total_cmp(&dot(p.0, a)));
        for (v, name, ink) in arms {
            let to = mid + point(px(dot(v, r) * 24.), px(-dot(v, u) * 24.));
            stroke(w, &[mid, to], 2., c(ink));
            let run = TextRun { len: 1, font: font(self.theme.font_ui), color: c(ink), background_color: None, underline: None, strikethrough: None };
            let l = w.text_system().shape_line(name.into(), px(11.), &[run], None);
            let at = mid + point(px(dot(v, r) * 32.) - l.width / 2., px(-dot(v, u) * 32. - 7.));
            l.paint(at, px(14.), TextAlign::Left, None, w, cx).ok();
        }
    }

    /// What is picked, in words.
    fn readout(&self) -> Vec<(SharedString, SharedString)> {
        let mut out: Vec<(SharedString, SharedString)> = vec![];
        for p in &self.picked {
            let l = &self.layers[p.layer.min(self.layers.len() - 1)].shape;
            if l.model.bodies.len() > 1 && let Some(b) = l.body_of(p.face as usize) {
                out.push(("Part".into(), l.model.bodies[b].name.clone().into()));
            }
            out.push(match p.surface.form {
                Form::Flat { .. } => ("Flat face".into(), area(p.surface.area).into()),
                Form::Round { across, long, hole, all, .. } if all => (if hole { "Round hole" } else { "Cylinder" }.into(), format!("diameter {}, length {}", mm(across), mm(long)).into()),
                Form::Round { across, hole, .. } => (if hole { "Concave curve" } else { "Convex curve" }.into(), format!("radius {}", mm(across / 2.)).into()),
                Form::Free => ("Curved surface".into(), area(p.surface.area).into()),
            });
        }
        if let Some(b) = self.apart() {
            if let Some((far, what)) = b.apart {
                out.push((format!("Between {what}").into(), mm(far).into()));
            }
            if let Some(a) = b.angle {
                out.push(("Angle".into(), format!("{a:.1}°").into()));
            }
            out.push(("Between the two points".into(), mm(b.spots).into()));
        }
        out
    }

    fn tools(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let (turn, tilt) = self.going.as_ref().map_or((self.camera.turn, self.camera.tilt), |g| (g.1.turn, g.1.tilt));
        div().absolute().top_2().left_2().right(px(self.room)).flex().flex_wrap().items_center().gap_1()
            .child(
                {
                    // The sides as the kit's word track; the side looked from now sits on the white pill, and none when
                    // the view was turned by hand.
                    let on = SIDES.iter().position(|&(_, a, b)| (turn - a + 540.).rem_euclid(360.) - 180. == 0. && tilt == b).unwrap_or(SIDES.len());
                    let me = cx.entity().downgrade();
                    crate::pieces::text_segments(t, "solid-sides", &SIDE_WORDS, on, on as f32, 56., move |i, _, cx| {
                        let (_, a, b) = SIDES[i];
                        _ = me.update(cx, |s, cx| s.look_from(a, b, cx));
                    })
                },
            )
            .child(
                div().flex().items_center().p(px(2.)).gap(px(1.)).rounded_lg().bg(c(t.surface).opacity(0.92))
                    .child(small(icon_button(t, "solid-fit", "maximize", "Zoom to fit", false, cx.listener(|s, _, _, cx| s.fit(cx)))))
                    .child(small(icon_button(t, "solid-edges", "box", "Edges", self.edges, cx.listener(|s, _, _, cx| {
                        s.edges = !s.edges;
                        s.again(cx);
                    }))))
                    .child(small(icon_button(t, "solid-ground", "grid-3x3", "Ground", self.ground, cx.listener(|s, _, _, cx| {
                        s.ground = !s.ground;
                        s.again(cx);
                    }))))
                    .child(small(icon_button(t, "solid-cut", "slice", "Section view: along x, y, z, then off", self.cut.is_some(), cx.listener(|s, _, _, cx| s.next_cut(cx))))),
            )
            .children(self.cut.map(|(k, at)| {
                let me = cx.entity().downgrade();
                let far = self.low[k] + (self.high[k] - self.low[k]) * at;
                div().flex().items_center().gap_2().h(px(30.)).px_2().rounded_lg().bg(c(t.surface).opacity(0.92)).text_size(px(12.))
                    .child(["x", "y", "z"][k])
                    .child(
                        div().id("solid-slide").role(Role::Slider).aria_label("Section position").relative().w(px(150.)).h(px(16.)).cursor_pointer()
                            .child(div().absolute().top(px(7.)).left_0().right_0().h(px(2.)).rounded_full().bg(c(t.line_strong)))
                            .child(div().absolute().top(px(2.)).left(px(at * 150. - 6.)).size(px(12.)).rounded_full().bg(c(t.action)))
                            .child(canvas(|_, _, _| (), move |b, (), w, _| {
                                w.on_mouse_event(move |e: &MouseDownEvent, _, _, cx| {
                                    if b.contains(&e.position) {
                                        me.update(cx, |s, cx| {
                                            (s.slide, s.grab) = (Some(b), None);
                                            if let Some((_, at)) = &mut s.cut {
                                                *at = (f32::from(e.position.x - b.left()) / f32::from(b.size.width)).clamp(0., 1.);
                                            }
                                            s.touched(cx);
                                        }).ok();
                                    }
                                });
                            }).size_full().absolute().top_0().left_0()),
                    )
                    .child(div().w(px(74.)).text_color(c(t.ink_2)).child(mm(far as f64)))
            }))
    }
}

pub fn area(mm2: f64) -> String {
    if mm2 < 1000. { format!("{mm2:.1} mm²") } else { format!("{:.2} cm²", mm2 / 100.) }
}

fn small(b: Stateful<Div>) -> Stateful<Div> {
    b.size(px(24.))
}

fn stroke(w: &mut Window, at: &[Point<Pixels>], wide: f32, ink: Hsla) {
    let mut p = PathBuilder::stroke(px(wide));
    for (i, a) in at.iter().enumerate() {
        if i == 0 { p.move_to(*a) } else { p.line_to(*a) }
    }
    if let Ok(p) = p.build() {
        w.paint_path(p, ink);
    }
}

/// A line as short pieces with gaps between them.
fn dashes(at: &[Point<Pixels>]) -> Vec<[Point<Pixels>; 2]> {
    let (mut out, mut far) = (vec![], 0f32);
    for p in at.windows(2) {
        let (dx, dy) = (f32::from(p[1].x - p[0].x), f32::from(p[1].y - p[0].y));
        let l = dx.hypot(dy);
        let spot = |t: f32| p[0] + point(px(dx * t / l), px(dy * t / l));
        let mut t = 0.;
        // A line that runs far out of the picture is not cut into a million pieces.
        while l > 0. && l < 20_000. && t < l {
            let (n, rest) = ((far / 5.) as usize, 5. - far % 5.);
            let to = (t + rest.max(0.01)).min(l);
            if n % 2 == 0 {
                out.push([spot(t), spot(to)]);
            }
            (far, t) = (far + to - t, to);
        }
    }
    out
}

impl Render for SolidView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme.clone();
        let me = cx.entity();
        let said = self.readout();
        let picture: AnyElement = div()
            .id("solid")
            .role(Role::Image)
            .aria_label("The part in three dimensions")
            .size_full()
            .cursor(if self.grab.is_some_and(|g| g.0 != g.1) { gpui::CursorStyle::ClosedHand } else if self.pen { gpui::CursorStyle::Crosshair } else { gpui::CursorStyle::Arrow })
            .on_mouse_down(MouseButton::Left, cx.listener(Self::down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::down))
            .on_mouse_move(cx.listener(Self::drag))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::up))
            .on_mouse_up(MouseButton::Right, cx.listener(Self::up))
            .on_mouse_up(MouseButton::Middle, cx.listener(Self::up))
            .on_scroll(cx.listener(Self::wheel))
            .on_pinch(cx.listener(Self::pinch))
            .child(canvas(|_, _, _| (), move |b, (), w, cx| me.update(cx, |s, cx| s.paint(b, w, cx))).size_full())
            .into_any_element();
        div().relative().size_full().overflow_hidden().bg(c(t.surface_sunken)).text_color(c(t.ink))
            .child(picture)
            .child(self.tools(cx))
            .child(
                // No wider than the picture: in a narrow one it goes on in a second line.
                div().absolute().bottom_2().left(px(84.)).right_2().flex().child(div().min_w_0().max_w(px(470.)).rounded_lg().bg(c(t.surface).opacity(0.92)).px_2p5().py_1p5().text_size(px(12.))
                    .when(said.is_empty() && self.hint.is_empty(), |d| d.invisible())
                    .when(said.is_empty(), |d| d.text_color(c(t.ink_3)).child(div().flex().items_center().gap_1p5().child(icon("ruler", 13., c(t.ink_3))).child(div().min_w_0().child(self.hint.clone()))))
                    .children(said.into_iter().map(|(a, b)| div().flex().gap_3().child(div().flex_1().text_color(c(t.ink_2)).child(a)).child(div().font_weight(FontWeight::MEDIUM).child(b))))),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, size};
    use quarter_solid::{Shape, read};

    use super::*;

    fn bracket() -> Vec<Layer> {
        let b = include_bytes!("../../solid/tests/step/bracket.step");
        vec![Layer::of(Arc::new(Shape::new(read("bracket.step", b).unwrap())))]
    }

    /// The picture is worked out on the processor, so a paint must not do it again for nothing. While the window
    /// changes its size it is drawn coarse, which is quick, and sharp once the size stays.
    #[gpui::test]
    fn the_picture_is_drawn_only_when_something_changed(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| SolidView::new(Theme::new(Default::default(), None), bracket()));
        cx.run_until_parked();
        let first = view.read_with(cx, |v, _| (v.draws, v.drawn));
        assert_eq!(first.0, 1, "the first paint draws the part once");
        assert_eq!(first.1.map(|d| d.2), Some(2), "a window that stands still gets the sharp picture");

        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |v, _| v.draws), 1, "a paint with the same view and size draws nothing");

        cx.simulate_resize(size(px(900.), px(600.)));
        cx.run_until_parked();
        let (n, d) = view.read_with(cx, |v, _| (v.draws, v.drawn));
        assert_eq!(n, 2, "a new size is drawn again");
        assert_eq!(d.map(|d| d.2), Some(1), "while the size changes, the picture is the quick one");

        std::thread::sleep(STILL * 2);
        cx.executor().advance_clock(STILL * 4);
        cx.run_until_parked();
        let (n, d) = view.read_with(cx, |v, _| (v.draws, v.drawn));
        assert_eq!(n, 3, "once the size stays, it is drawn sharp, once");
        assert_eq!(d.map(|d| d.2), Some(2));
    }
}
