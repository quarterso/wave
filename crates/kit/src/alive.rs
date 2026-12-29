//! Small signs of life: the app's own mark moves while it works, and says hello when a window opens. The graphics
//! card moves it, so the window is not drawn again for it, and at rest nothing moves at all. A person who asked for
//! less motion sees the mark stand still.

use std::time::Duration;

use gpui::{Animation, AnimationExt, App, Div, Easing, ElementId, FontWeight, Hsla, IntoElement, SharedString, Svg, TimedTransformation, Transformation, div, point, prelude::*, px, size};
use quarter_shell::theme::Theme;

use crate::look::{c, icon};


/// The mark of an app at work, each in its own way.
pub fn busy_mark(app: &str, big: f32, color: Hsla, cx: &App) -> Svg {
    let mark = icon(app, big, color);
    if cx.reduce_motion() {
        return mark;
    }
    let (at, still) = (|ms| TimedTransformation::new(Duration::from_millis(ms)).with_easing(Easing::EaseInOut).with_max_fps(30.), Transformation::default());
    let step = big / 12.;
    mark.with_timed_transformation(match app {
        // It steps forward and back, as a prompt that waits.
        "kernel" => at(900).to(Transformation::translate(point(px(step * 1.4), px(0.)))).alternate(),
        // A standing wave.
        "voltage" => at(1300).to(Transformation::scale(size(1., -1.))).alternate(),
        // It climbs and comes back.
        "pilot" => at(1200).from(Transformation::translate(point(px(-step), px(step)))).to(Transformation::translate(point(px(step), px(-step)))).alternate(),
        // The load presses it down a little.
        "statics" => at(1200).to(Transformation::scale(size(1.05, 0.86))).alternate(),
        "entropy" => at(1500).from(Transformation::scale(size(0.82, 0.82))).to(Transformation::scale(size(1.08, 1.08))).alternate(),
        _ => at(1400).from(still.with_alpha(0.45)).to(still).alternate(),
    })
}

/// What an app says while it works.
pub fn busy_words(app: &str, n: usize) -> &'static str {
    // One plain word: "Finding ground" read like a finding about the circuit (Voltage, first ten minutes, item 8).
    let _ = (app, n);
    "Working"
}

/// The moving mark with a few words: for a status bar, or a panel that waits.
pub fn busy(t: &Theme, app: &str, n: usize, cx: &App) -> Div {
    div().flex().flex_none().items_center().gap_1p5().text_color(c(t.link)).child(busy_mark(app, 15., c(t.action), cx)).child(div().font_weight(FontWeight::MEDIUM).child(format!("{}…", busy_words(app, n))))
}

/// The mark as a window opens: it comes to rest once.
pub fn hello(app: &'static str, big: f32, color: Hsla) -> impl IntoElement {
    icon(app, big, color).with_animation(SharedString::from(format!("hello-{app}")), Animation::new(Duration::from_millis(750)).with_easing(settle), move |mark, x| {
        let rest = 1. - x;
        mark.with_transformation(match app {
            "kernel" => Transformation::translate(point(px(-big * 0.5 * rest), px(0.))).with_alpha(x.clamp(0., 1.)),
            "voltage" => Transformation::scale(size(1., x)),
            "pilot" => Transformation::translate(point(px(-big * 0.5 * rest), px(big * 0.4 * rest))).with_alpha(x.clamp(0., 1.)),
            "statics" => Transformation::scale(size(1., 0.6 + 0.4 * x)),
            _ => Transformation::scale(size(0.6 + 0.4 * x, 0.6 + 0.4 * x)),
        })
    })
}

/// A sign that something went well: it pops once. The id must be new each time.
pub fn pop(name: &str, big: f32, color: Hsla, id: impl Into<ElementId>) -> impl IntoElement {
    icon(name, big, color).with_animation(id, Animation::new(Duration::from_millis(420)).with_easing(settle), |i, x| {
        let s = 0.4 + 0.6 * x;
        i.with_transformation(Transformation::scale(size(s, s)))
    })
}

/// Goes a little too far and comes back.
fn settle(x: f32) -> f32 {
    const PAST: f32 = 1.4;
    let y = x - 1.;
    1. + (PAST + 1.) * y * y * y + PAST * y * y
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_motion_ends_where_the_mark_rests() {
        assert!(settle(0.).abs() < 1e-6 && (settle(1.) - 1.).abs() < 1e-6);
        assert!((0..=100).map(|i| settle(i as f32 / 100.)).fold(0., f32::max) < 1.12);
        for app in ["kernel", "voltage", "pilot", "statics", "entropy", "hub"] {
            assert!((0..20).all(|n| !busy_words(app, n).is_empty()));
        }
    }
}
