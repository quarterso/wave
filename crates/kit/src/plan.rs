//! A flat drawing in a window: a circuit board, a schematic. A drag moves it, the wheel goes closer to where the
//! pointer is, a double press shows all of it, and a press says what lies there and lights all of its net. The
//! picture itself is worked out by `quarter-plan`.
//!
//! A page that changes the drawing gives it [`Hands`]: then it also says where the left button goes down, moves and goes up, and
//! the page paints what is about to happen over the picture ([`PlanView::over`]).

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{Bounds, Context, EventEmitter, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, PinchEvent, Pixels, Point, RenderImage, Role, ScrollDelta, ScrollEvent, Window, canvas, div, point, prelude::*, px, size};
use quarter_plan::{Look, P, Plan, Shape, draw};
use quarter_shell::theme::{Mode, Theme};

use crate::look::{c, icon_button};

const STILL: Duration = Duration::from_millis(120);
// Geist, not the interface font: a drawing paints its words from this one face, and it has Ω and arrows.
const FONT: &[u8] = include_bytes!("../assets/fonts/Geist-Regular.ttf");

pub enum PlanEvent {
    /// Something else, or nothing, is picked now.
    Picked,
    /// The left button went down here. `near` is how far a press may miss, in millimetres.
    Down { at: P, near: f32, twice: bool, shift: bool },
    Moved { at: P, near: f32 },
    Up { at: P },
}

/// What the left button is for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Hands {
    /// To look: a drag moves the drawing, and a press picks. Only [`PlanEvent::Picked`] is said.
    #[default]
    Look,
    /// The same, and each press is said first. The page may take the drag that begins with it ([`PlanView::mine`]).
    Pick,
    /// Every press is for the tool of the page. The right button and the wheel still move the drawing.
    Tool,
}

pub struct PlanView {
    pub theme: Theme,
    pub plan: Arc<Plan>,
    /// The item that was pressed, the net that is lit, and the part (plus one).
    pub picked: Option<usize>,
    pub lit: (u32, u32),
    /// Seen from the back, so the board is mirrored.
    pub flipped: bool,
    at: P,
    scale: f32,
    /// What the picture was made for: its middle, its scale, its size.
    made: Option<(P, f32, (usize, usize))>,
    image: Option<Arc<RenderImage>>,
    stale: bool,
    place: Bounds<Pixels>,
    grab: Option<(Point<Pixels>, P, bool)>,
    moved: Instant,
    waiting: bool,
    fresh: bool,
    /// Where the pointer is, in millimetres.
    pub pointer: Option<P>,
    pub hands: Hands,
    /// The page has taken the drag that is under way.
    pub mine: bool,
    /// Painted over the picture, in millimetres. Words are left out.
    pub over: Vec<(Shape, Hsla)>,
}

impl EventEmitter<PlanEvent> for PlanView {}

fn rgb(hex: &str) -> [u8; 3] {
    let c = c(hex).to_rgb();
    [c.r, c.g, c.b].map(|x| (x * 255. + 0.5) as u8)
}

impl PlanView {
    pub fn new(theme: Theme, plan: Arc<Plan>) -> PlanView {
        PlanView { theme, plan, picked: None, lit: (0, 0), flipped: false, at: (0., 0.), scale: 1., made: None, image: None, stale: true, place: Bounds::default(), grab: None, moved: Instant::now() - STILL, waiting: false, fresh: true, pointer: None, hands: Hands::Look, mine: false, over: vec![] }
    }

    pub fn show(&mut self, plan: Arc<Plan>, cx: &mut Context<Self>) {
        (self.plan, self.picked, self.lit, self.fresh) = (plan, None, (0, 0), true);
        self.again(cx);
    }

    /// The same drawing after a change of it: what is in sight, the layers that are shown and the net that is lit stay.
    pub fn change(&mut self, mut plan: Plan, cx: &mut Context<Self>) {
        for l in &mut plan.layers {
            if let Some(was) = self.plan.layers.iter().find(|w| w.name == l.name) {
                l.on = was.on;
            }
        }
        let net = self.plan.nets.get(self.lit.0 as usize).filter(|_| self.lit.0 != 0).and_then(|n| plan.nets.iter().position(|m| m == n)).unwrap_or(0);
        self.lit.0 = net as u32;
        if self.lit.1 as usize > plan.parts.len() {
            self.lit.1 = 0;
        }
        (self.plan, self.picked) = (Arc::new(plan), None);
        self.again(cx);
    }

    /// Closer or further away, about the middle.
    pub fn zoom(&mut self, by: f32, cx: &mut Context<Self>) {
        self.closer(by, self.place.center(), cx);
    }

    /// Brings a place into the middle.
    pub fn go(&mut self, at: P, cx: &mut Context<Self>) {
        self.at = at;
        self.touched(cx);
    }

    /// Paints it again, after a layer or the look of the window changed.
    pub fn again(&mut self, cx: &mut Context<Self>) {
        self.stale = true;
        cx.notify();
    }

    pub fn layer(&mut self, n: usize, on: bool, cx: &mut Context<Self>) {
        if let Some(l) = Arc::make_mut(&mut self.plan).layers.get_mut(n) {
            l.on = on;
        }
        self.again(cx);
    }

    pub fn fit(&mut self, cx: &mut Context<Self>) {
        self.fresh = true;
        self.again(cx);
    }

    /// Lights a net or a part, and goes there when a part is far away.
    pub fn light(&mut self, net: u32, part: u32, cx: &mut Context<Self>) {
        (self.lit, self.picked) = ((net, part), None);
        if let Some(p) = (part as usize).checked_sub(1).and_then(|i| self.plan.parts.get(i)) {
            let (a, b) = if p.room.0.0 < p.room.1.0 { p.room } else { ((p.at.0 - 2., p.at.1 - 2.), (p.at.0 + 2., p.at.1 + 2.)) };
            let (w, h) = (f32::from(self.place.size.width), f32::from(self.place.size.height));
            self.at = ((a.0 + b.0) / 2., (a.1 + b.1) / 2.);
            // Close enough to read it, with what is around it.
            let best = (w / (b.0 - a.0).max(1.)).min(h / (b.1 - a.1).max(1.)) * 0.25;
            if best > 0. {
                self.scale = self.scale.clamp(best * 0.5, best * 1.6);
            }
        }
        self.again(cx);
    }

    fn to_plan(&self, p: Point<Pixels>) -> P {
        let (x, y) = (f32::from(p.x - self.place.left()) - f32::from(self.place.size.width) / 2., f32::from(p.y - self.place.top()) - f32::from(self.place.size.height) / 2.);
        (self.at.0 + if self.flipped { -x } else { x } / self.scale, self.at.1 + y / self.scale)
    }

    /// Where a place of the drawing is in the window.
    pub fn on_screen(&self, p: P) -> Point<Pixels> {
        let side = if self.flipped { -1. } else { 1. };
        self.place.center() + point(px((p.0 - self.at.0) * self.scale * side), px((p.1 - self.at.1) * self.scale))
    }

    fn touched(&mut self, cx: &mut Context<Self>) {
        self.moved = Instant::now();
        if !self.waiting {
            self.waiting = true;
            // Once nothing has moved for a moment, the picture is made sharp.
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(STILL).await;
                    let more = this.update(cx, |s, cx| {
                        let more = s.moved.elapsed() < STILL;
                        if !more {
                            s.waiting = false;
                            cx.notify();
                        }
                        more
                    });
                    if !matches!(more, Ok(true)) {
                        break;
                    }
                }
            })
            .detach();
        }
        cx.notify();
    }

    fn closer(&mut self, by: f32, at: Point<Pixels>, cx: &mut Context<Self>) {
        let here = self.to_plan(at);
        self.scale = (self.scale * by).clamp(0.05, 4000.);
        let now = self.to_plan(at);
        // What is under the pointer stays under it.
        self.at = (self.at.0 + here.0 - now.0, self.at.1 + here.1 - now.1);
        self.touched(cx);
    }

    fn press(&mut self, p: Point<Pixels>, cx: &mut Context<Self>) {
        let at = self.to_plan(p);
        self.picked = self.plan.at(at, 4. / self.scale);
        self.lit = self.picked.map_or((0, 0), |i| { let t = &self.plan.items[i]; if t.net != 0 { (t.net, 0) } else { (0, t.part) } });
        cx.emit(PlanEvent::Picked);
        self.again(cx);
    }

    fn paint(&mut self, b: Bounds<Pixels>, w: &mut Window, cx: &mut Context<Self>) {
        self.place = b;
        let (wide, high) = (f32::from(b.size.width), f32::from(b.size.height));
        if wide < 8. || high < 8. {
            return;
        }
        if self.fresh {
            self.fresh = false;
            let (a, z) = self.plan.room;
            if a.0 < z.0 || a.1 < z.1 {
                self.at = ((a.0 + z.0) / 2., (a.1 + z.1) / 2.);
                self.scale = ((wide - 48.) / (z.0 - a.0).max(0.1)).min((high - 48.) / (z.1 - a.1).max(0.1)).max(0.01);
            }
            self.stale = true;
        }
        let k = w.scale_factor();
        let want = ((wide * k) as usize, (high * k) as usize);
        let made = (self.at, self.scale, want);
        let still = self.moved.elapsed() >= STILL && self.grab.is_none_or(|g| !g.2);
        if self.stale || self.made.is_none_or(|m| m.2 != want) || (still && self.made != Some(made)) {
            // A drawing with a white sheet of its own is ink on paper, whatever the window looks like.
            let dark = self.theme.mode == Mode::Dark && !self.plan.layers.iter().any(|l| l.name == "Paper");
            // Dark ink on a dark paper cannot be read, and a bright body would blind.
            let inks: Option<Vec<[u8; 3]>> = dark.then(|| self.plan.layers.iter().map(|l| if l.name == "Bodies" { [52, 49, 38] } else if l.name == "Holes" { rgb(self.theme.surface_sunken) } else { lighter(l.ink) }).collect());
            let holes: Option<Vec<[u8; 3]>> = (!dark).then(|| self.plan.layers.iter().map(|l| if l.name == "Holes" { rgb(self.theme.surface_sunken) } else { l.ink }).collect());
            let look = Look { at: self.at, scale: self.scale * k, paper: rgb(self.theme.surface_sunken), lit: (self.lit != (0, 0)).then_some(self.lit), font: Some(FONT), inks: inks.as_deref().or(holes.as_deref()) };
            let mut p = draw(&self.plan, &look, want.0, want.1);
            if self.flipped {
                for row in p.pixels.chunks_exact_mut(p.w * 4) {
                    for x in 0..p.w / 2 {
                        let (a, b) = row.split_at_mut((p.w - 1 - x) * 4);
                        a[x * 4..x * 4 + 4].swap_with_slice(&mut b[..4]);
                    }
                }
            }
            if let Some(buffer) = image::RgbaImage::from_raw(p.w as u32, p.h as u32, p.pixels) {
                let fresh = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
                if let Some(old) = self.image.replace(fresh) {
                    w.drop_image(old).ok();
                }
            }
            (self.made, self.stale) = (Some(made), false);
        }
        // While it moves, the last picture is moved along, so it follows the hand at once.
        if let (Some(i), Some((at, scale, _))) = (&self.image, self.made) {
            let grown = self.scale / scale;
            let side = if self.flipped { -1. } else { 1. };
            let mid = b.center() + point(px((at.0 - self.at.0) * self.scale * side), px((at.1 - self.at.1) * self.scale));
            let place = Bounds::centered_at(mid, size(b.size.width * grown, b.size.height * grown));
            w.with_content_mask(Some(gpui::ContentMask { bounds: b }), |w| w.paint_image(place, place, Default::default(), i.clone(), 0, false).ok());
        }
        w.with_content_mask(Some(gpui::ContentMask { bounds: b }), |w| self.paint_over(w));
        let _ = cx;
    }

    fn paint_over(&self, w: &mut Window) {
        for (shape, ink) in &self.over {
            let path = match shape {
                Shape::Line { points, wide } if points.len() > 1 => {
                    let mut l = PathBuilder::stroke(px((wide * self.scale).max(1.)));
                    l.move_to(self.on_screen(points[0]));
                    points[1..].iter().for_each(|p| l.line_to(self.on_screen(*p)));
                    l.build()
                }
                Shape::Area(loops) => {
                    let mut f = PathBuilder::fill();
                    loops.iter().filter(|l| l.len() > 2).for_each(|l| f.add_polygon(&l.iter().map(|p| self.on_screen(*p)).collect::<Vec<_>>(), true));
                    f.build()
                }
                _ => continue,
            };
            if let Ok(path) = path {
                w.paint_path(path, *ink);
            }
        }
    }
}

/// The same colour, light enough for a dark paper.
fn lighter(c: [u8; 3]) -> [u8; 3] {
    let most = c.iter().copied().max().unwrap_or(0).max(1) as f32;
    let up = (225. / most).max(1.);
    c.map(|x| { let v = f32::from(x) * up; (v + (255. - v) * 0.18).min(255.) as u8 })
}

impl Render for PlanView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme.clone();
        let me = cx.entity().downgrade();
        let paint = canvas(|_, _, _| (), move |b, (), w, cx| _ = me.update(cx, |s, cx| s.paint(b, w, cx))).size_full();
        div().id("plan").role(Role::Image).aria_label("The drawing").relative().size_full().overflow_hidden().bg(c(t.surface_sunken))
            .child(paint)
            .on_mouse_down(MouseButton::Left, cx.listener(|s, e: &MouseDownEvent, _, cx| {
                if s.hands != Hands::Look {
                    cx.emit(PlanEvent::Down { at: s.to_plan(e.position), near: 5. / s.scale, twice: e.click_count == 2, shift: e.modifiers.shift });
                }
                if s.hands == Hands::Tool {
                    s.grab = None;
                    return cx.notify();
                }
                if e.click_count == 2 {
                    return s.fit(cx);
                }
                s.grab = Some((e.position, s.at, false));
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(|s, e: &MouseDownEvent, _, _| s.grab = Some((e.position, s.at, false))))
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                let here = s.to_plan(e.position);
                if e.pressed_button.is_none() {
                    s.grab = None;
                    // The button went up outside of the window.
                    if std::mem::take(&mut s.mine) {
                        cx.emit(PlanEvent::Up { at: here });
                    }
                }
                s.pointer = Some(here);
                if s.hands == Hands::Tool && s.grab.is_none() {
                    cx.emit(PlanEvent::Moved { at: here, near: 5. / s.scale });
                }
                if let Some((from, at, gone)) = s.grab {
                    let d = e.position - from;
                    if !gone && d.x.abs() + d.y.abs() < px(4.) {
                        return;
                    }
                    if s.mine {
                        s.grab = Some((from, at, true));
                        return cx.emit(PlanEvent::Moved { at: here, near: 5. / s.scale });
                    }
                    let side = if s.flipped { -1. } else { 1. };
                    s.at = (at.0 - f32::from(d.x) / s.scale * side, at.1 - f32::from(d.y) / s.scale);
                    s.grab = Some((from, at, true));
                    s.touched(cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, e: &MouseUpEvent, _, cx| {
                let still = matches!(s.grab.take(), Some((.., false)));
                if std::mem::take(&mut s.mine) {
                    cx.emit(PlanEvent::Up { at: s.to_plan(e.position) });
                }
                if still {
                    s.press(e.position, cx);
                }
                cx.notify();
            }))
            .on_mouse_up(MouseButton::Right, cx.listener(|s, _: &MouseUpEvent, _, cx| {
                s.grab = None;
                cx.notify();
            }))
            .on_scroll(cx.listener(|s, e: &ScrollEvent, _, cx| {
                cx.stop_propagation();
                let dy = match e.delta {
                    ScrollDelta::Pixels(p) => f32::from(p.y),
                    ScrollDelta::Lines(p) => p.y * 40.,
                };
                s.closer(1.0025f32.powf(dy), e.position, cx);
            }))
            .on_pinch(cx.listener(|s, e: &PinchEvent, _, cx| s.closer((1. + e.delta).max(0.2), e.position, cx)))
            .child(
                div().absolute().top_2().left_2().flex().items_center().p(px(2.)).gap(px(1.)).rounded_lg().bg(c(t.surface).opacity(0.92))
                    .child(icon_button(&t, "plan-fit", "maximize", "Show all of it", false, cx.listener(|s, _, _, cx| s.fit(cx)))),
            )
    }
}
