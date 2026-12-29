//! The scrollbar of every Quarter app: a slim blue-grey pill that shows while you scroll or come near,
//! grows under the pointer, can be dragged, and fades away after a second.

use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, Context, Element, ElementId, Entity, GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId, LayoutId,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Position, ScrollHandle, Style, Window, fill, point,
    prelude::*, px, relative, size,
};
use quarter_shell::theme::Theme;

use crate::look::c;

const STAY: Duration = Duration::from_millis(1000);
const FADE: Duration = Duration::from_millis(220);

/// A coloured mark on the bar: an error, a changed line. `at` runs from 0 (top) to 1 (bottom).
#[derive(Clone, Copy)]
pub struct BarMark {
    pub at: f32,
    pub color: gpui::Hsla,
}

/// What the bar needs to know of the list beside it. `set` is given the new top, in pixels.
pub trait Scrolls: 'static {
    fn top(&self, cx: &App) -> f32;
    fn view(&self, cx: &App) -> f32;
    fn total(&self, cx: &App) -> f32;
    fn set(&self, top: f32, cx: &mut App);
}

impl Scrolls for ScrollHandle {
    fn top(&self, _: &App) -> f32 {
        -f32::from(self.offset().y)
    }
    fn view(&self, _: &App) -> f32 {
        f32::from(self.bounds().size.height)
    }
    fn total(&self, _: &App) -> f32 {
        f32::from(self.bounds().size.height + self.max_offset().y)
    }
    fn set(&self, top: f32, _: &mut App) {
        self.set_offset(point(self.offset().x, px(-top)));
    }
}

/// The bar's memory between frames. One per scrolled area.
pub struct BarState {
    last_top: f32,
    moved: Option<Instant>,
    near: bool,
    grab: Option<f32>,
}

impl BarState {
    pub fn new(cx: &mut App) -> Entity<Self> {
        cx.new(|_: &mut Context<Self>| BarState { last_top: 0., moved: None, near: false, grab: None })
    }
}

pub struct Bar {
    state: Entity<BarState>,
    of: Box<dyn Scrolls>,
    theme: Theme,
    marks: Vec<BarMark>,
}

/// Put this last inside a `relative()` box that holds the scrolled list.
pub fn scrollbar(t: &Theme, state: &Entity<BarState>, of: impl Scrolls) -> Bar {
    Bar { state: state.clone(), of: Box::new(of), theme: t.clone(), marks: vec![] }
}

impl Bar {
    pub fn marks(mut self, m: Vec<BarMark>) -> Self {
        self.marks = m;
        self
    }
}

/// The pill's top and height for a view of `view` pixels at `top` in `total`.
pub(crate) fn pill(top: f32, view: f32, total: f32) -> (f32, f32) {
    let h = (view * view / total.max(1.)).clamp(48_f32.min(view), view);
    let room = (total - view).max(1.);
    ((top / room).clamp(0., 1.) * (view - h), h)
}

impl Element for Bar {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let mut s = Style { position: Position::Absolute, ..Default::default() };
        s.inset.top = px(0.).into();
        s.inset.right = px(0.).into();
        s.size.width = px(14.).into();
        s.size.height = relative(1.).into();
        (window.request_layout(s, [], cx), ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, b: Bounds<Pixels>, _: &mut (), window: &mut Window, _: &mut App) -> Hitbox {
        window.insert_hitbox(b, HitboxBehavior::Normal)
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, b: Bounds<Pixels>, _: &mut (), hit: &mut Hitbox, window: &mut Window, cx: &mut App) {
        let (top, view, total) = (self.of.top(cx), f32::from(b.size.height), self.of.total(cx));
        for m in &self.marks {
            let y = b.top() + px(m.at.clamp(0., 1.) * (view - 3.));
            window.paint_quad(fill(Bounds::new(point(b.right() - px(6.), y), size(px(4.), px(3.))), m.color).corner_radii(px(1.5)));
        }
        if total <= view + 1. || view <= 0. {
            return;
        }
        let still = cx.reduce_motion();
        let shown = self.state.update(cx, |s, _| {
            if (s.last_top - top).abs() > 0.5 {
                s.last_top = top;
                s.moved = Some(Instant::now());
            }
            let held = s.near || s.grab.is_some() || still;
            match s.moved {
                _ if held => 1.,
                Some(m) if m.elapsed() < STAY => 1.,
                Some(m) => (1. - (m.elapsed() - STAY).as_secs_f32() / FADE.as_secs_f32()).max(0.),
                None => 0.,
            }
        });
        let (near, grab) = (self.state.read(cx).near, self.state.read(cx).grab);
        if shown > 0. && !near && grab.is_none() && !still {
            window.request_animation_frame();
        }
        let (y, h) = pill(top, view, total);
        let wide = if near || grab.is_some() { 9. } else { 6. };
        let t = &self.theme;
        let color = if grab.is_some() { c(t.action_hover) } else if near { c(t.action) } else { c(t.action).opacity(0.55) };
        let r = Bounds::new(point(b.right() - px(3. + wide), b.top() + px(y)), size(px(wide), px(h)));
        if shown > 0. {
            window.paint_quad(fill(r, color.opacity(color.a * shown)).corner_radii(px(wide / 2.)));
        }

        let of = std::rc::Rc::new(std::mem::replace(&mut self.of, Box::new(ScrollHandle::new())));
        let go = move |pointer: Pixels, hold: f32, of: &dyn Scrolls, cx: &mut App| {
            let (_, h) = pill(0., view, total);
            let at = (f32::from(pointer - b.top()) - hold) / (view - h).max(1.);
            of.set(at.clamp(0., 1.) * (total - view), cx);
        };
        let (state, hit2, of2) = (self.state.clone(), hit.clone(), of.clone());
        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
            if phase.bubble() && e.button == MouseButton::Left && hit2.is_hovered(window) {
                let inside = e.position.y >= r.top() && e.position.y <= r.bottom();
                // A press beside the pill brings its middle there.
                let hold = if inside { f32::from(e.position.y - r.top()) } else { h / 2. };
                go(e.position.y, hold, &**of2, cx);
                state.update(cx, |s, _| s.grab = Some(hold));
                cx.stop_propagation();
                window.refresh();
            }
        });
        let (state, hit2) = (self.state.clone(), hit.clone());
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
            if !phase.capture() {
                return;
            }
            let near = hit2.is_hovered(window);
            if let Some(hold) = state.read(cx).grab {
                go(e.position.y, hold, &**of, cx);
                window.refresh();
            }
            if state.read(cx).near != near {
                state.update(cx, |s, _| {
                    s.near = near;
                    s.moved = Some(Instant::now());
                });
                window.refresh();
            }
        });
        let state = self.state.clone();
        window.on_mouse_event(move |_: &MouseUpEvent, _, window, cx| {
            if state.read(cx).grab.is_some() {
                state.update(cx, |s, _| s.grab = None);
                window.refresh();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pill_runs_the_whole_way_and_never_gets_too_small() {
        assert_eq!(pill(0., 400., 800.), (0., 200.));
        assert_eq!(pill(400., 400., 800.), (200., 200.));
        assert_eq!(pill(99_600., 400., 100_000.), (352., 48.));
        assert_eq!(pill(-50., 400., 800.).0, 0.);
        assert_eq!(pill(0., 30., 4000.).1, 30.);
    }
}
