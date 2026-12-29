//! Motion: short, and off when the system asks for less of it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use gpui::{Animation, AnimationExt, App, ElementId, IntoElement, Styled, Window, px};

pub const QUICK: Duration = Duration::from_millis(120);
pub const CALM: Duration = Duration::from_millis(180);

/// Fast at first, then settling.
pub fn ease_out(x: f32) -> f32 {
    1. - (1. - x.clamp(0., 1.)).powi(3)
}

/// A value that moves to where it is told instead of jumping: a panel's width, the mark under a tab.
#[derive(Clone, Copy, Debug)]
pub struct Glide {
    from: f32,
    to: f32,
    since: Option<Instant>,
}

impl Glide {
    pub fn at(v: f32) -> Self {
        Glide { from: v, to: v, since: None }
    }

    pub fn target(&self) -> f32 {
        self.to
    }

    /// Starts moving to `v` from wherever it is now.
    pub fn go(&mut self, v: f32, cx: &App) {
        if v != self.to {
            *self = if cx.reduce_motion() || less() { Glide::at(v) } else { Glide { from: self.value(Instant::now()), to: v, since: Some(Instant::now()) } };
        }
    }

    /// Goes there at once, as while a panel edge is dragged.
    pub fn set(&mut self, v: f32) {
        *self = Glide::at(v);
    }

    pub fn value(&self, now: Instant) -> f32 {
        match self.since {
            Some(s) => self.from + (self.to - self.from) * ease_out(now.duration_since(s).as_secs_f32() / CALM.as_secs_f32()),
            None => self.to,
        }
    }

    /// The value for this frame. While it moves, it asks for the next one.
    pub fn now(&self, window: &Window) -> f32 {
        let now = Instant::now();
        if self.since.is_some_and(|s| now.duration_since(s) < CALM) {
            window.request_animation_frame();
        }
        self.value(now)
    }
}

static LESS: AtomicBool = AtomicBool::new(false);

/// The person asked for less motion: in the settings, or on the system. The kit sets it with the settings.
pub fn set_less(less: bool) {
    LESS.store(less, Ordering::Relaxed);
}

pub fn less() -> bool {
    LESS.load(Ordering::Relaxed)
}

/// How long a motion of `base` takes: nothing at all for a person who asked for less motion.
pub fn length(base: Duration) -> Duration {
    if less() { Duration::ZERO } else { base }
}

/// Fades in and rises a little. The id must be new for each showing, so it plays once each time. Still with less motion.
pub fn appear<E: IntoElement + Styled + 'static>(e: E, id: impl Into<ElementId>) -> gpui::AnyElement {
    if less() {
        return e.into_any_element();
    }
    e.with_animation(id, Animation::new(crate::tokens::tokens().base).with_easing(crate::tokens::ease), |e, x| e.opacity(x).mt(px((1. - x) * 8.))).into_any_element()
}

/// A dialog coming in: it fades and grows from a little smaller, in the tokens' base time.
pub fn dialog_in<E: IntoElement + Styled + 'static>(e: E, id: impl Into<ElementId>) -> gpui::AnyElement {
    if less() {
        return e.into_any_element();
    }
    let k = crate::tokens::tokens();
    let press = k.press;
    // GPUI scales only pictures, so the dialog grows by its margin: the same look as a scale from 0.97.
    e.with_animation(id, Animation::new(k.base).with_easing(crate::tokens::ease), move |e, x| e.opacity(x).mt(px((1. - x) * (1. - press) * 400.))).into_any_element()
}

/// A panel coming in from the side: it grows from nothing to `width` and fades in, once each time it is shown. The id
/// must stay the same while it is shown. Still with less motion.
pub fn slide_in<E: IntoElement + Styled + 'static>(e: E, id: impl Into<ElementId>, width: f32) -> gpui::AnyElement {
    if less() {
        return e.w(px(width)).into_any_element();
    }
    e.with_animation(id, Animation::new(crate::tokens::tokens().slow).with_easing(crate::tokens::ease), move |e, x| e.w(px(width * x)).opacity(x)).into_any_element()
}

/// A group that opens: its rows fade in and come down a little. Still with less motion.
pub fn open_in<E: IntoElement + Styled + 'static>(e: E, id: impl Into<ElementId>) -> gpui::AnyElement {
    if less() {
        return e.into_any_element();
    }
    e.with_animation(id, Animation::new(crate::tokens::tokens().base).with_easing(crate::tokens::ease), |e, x| e.opacity(x).mt(px((x - 1.) * 6.))).into_any_element()
}

/// The dim behind a dialog, coming in.
pub fn fade_in<E: IntoElement + Styled + 'static>(e: E, id: impl Into<ElementId>) -> gpui::AnyElement {
    if less() {
        return e.into_any_element();
    }
    e.with_animation(id, Animation::new(crate::tokens::tokens().fast).with_easing(crate::tokens::ease), |e, x| e.opacity(x)).into_any_element()
}

/// Does this system ask for less motion?
pub fn system_wants_less() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
        let mut on: i32 = 1;
        // SAFETY: the call writes one BOOL to `on`, which lives until it returns.
        let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
        ok != 0 && on == 0
    }
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("defaults").args(["read", "com.apple.universalaccess", "reduceMotion"]).output();
        out.is_ok_and(|o| o.stdout.starts_with(b"1"))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let out = std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "enable-animations"]).output();
        out.is_ok_and(|o| o.stdout.starts_with(b"false"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glide_starts_where_it_is_and_ends_exactly_there() {
        let t = Instant::now();
        let g = Glide { from: 0., to: 100., since: Some(t) };
        assert_eq!(g.value(t), 0.);
        let half = g.value(t + CALM / 2);
        assert!(half > 50. && half < 100., "{half}");
        assert_eq!(g.value(t + CALM * 2), 100.);
        assert_eq!(Glide::at(7.).value(t), 7.);
    }

    /// With less motion asked for, nothing moves: lengths are nought and a glide is where it goes at once.
    #[gpui::test]
    fn less_motion_means_no_motion(cx: &mut gpui::TestAppContext) {
        set_less(true);
        assert_eq!(length(Duration::from_millis(150)), Duration::ZERO);
        cx.update(|cx| {
            let mut g = Glide::at(0.);
            g.go(10., cx);
            assert_eq!(g.value(Instant::now()), 10.);
        });
        set_less(false);
        assert_eq!(length(Duration::from_millis(150)), Duration::from_millis(150));
        cx.update(|cx| {
            if !cx.reduce_motion() {
                let mut g = Glide::at(0.);
                g.go(10., cx);
                assert!(g.value(Instant::now()) < 10.);
            }
        });
    }
}
