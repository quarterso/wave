//! The Quarter brand inside the apps: the quarter slice, the wordmark, the marks of the apps, and the blue of a primary
//! fill. The files in `assets/brand` are made from the brand kit by `tools/brand/from_kit.py`, once for light and once for
//! dark. The gradient goes on marks only. Words and fills are always a plain colour.

use gpui::{Background, Img, img, prelude::*, px};
use quarter_shell::theme::{AppId, Mode, Theme};

use crate::look::c;

/// The size of the mark in the bar of every window, where it stands beside a name of 15 points: 1.12 of its capital, as in
/// the lockup.
pub const BAR: f32 = 12.;
/// The height of the lockup at the head of a page: the capital is 10 points high and in the middle, and the mark is 11.2
/// and stands on the line of the word, as in the bar of the website.
pub const HEAD: f32 = 16.;
/// The height of the lockup in About, where it is the largest.
pub const ABOUT: f32 = 32.;

/// How much wider than high the files of the lockup are. The room that is over is at the right.
pub(crate) const LOCKUP: f32 = 4.5;

/// The quarter slice in its gradient, at the size of the bar. It is flat below and stands on the line of the name beside it.
/// A row centres the capital of that name, and the mark is a little higher, so it goes up by one point.
pub fn mark(t: &Theme) -> Img {
    app_mark(t, AppId::Hub, BAR).relative().top(px(-1.))
}

/// The file of an app's mark in the gradient. The Hub carries the mark of Quarter itself.
pub fn app_mark_file(a: AppId, mode: Mode) -> &'static str {
    let (light, dark) = match a {
        AppId::Kernel => ("brand/kernel.svg", "brand/kernel-dark.svg"),
        AppId::Voltage => ("brand/voltage.svg", "brand/voltage-dark.svg"),
        AppId::Statics => ("brand/statics.svg", "brand/statics-dark.svg"),
        AppId::Pilot => ("brand/pilot.svg", "brand/pilot-dark.svg"),
        AppId::Entropy => ("brand/entropy.svg", "brand/entropy-dark.svg"),
        AppId::Wave => ("brand/wave.svg", "brand/wave-dark.svg"),
        AppId::Control => ("brand/control.svg", "brand/control-dark.svg"),
        AppId::Hub => ("brand/mark.svg", "brand/mark-dark.svg"),
    };
    if mode == Mode::Dark { dark } else { light }
}

/// An app's mark in the gradient, `size` points square: where an app is shown as itself, such as in the Hub. In a line of
/// text or while it moves, a mark is the one-colour [`crate::icon`].
pub fn app_mark(t: &Theme, a: AppId, size: f32) -> Img {
    img(app_mark_file(a, t.mode)).w(px(size)).h(px(size)).flex_none()
}

/// The file of the lockup for a height. Small letters are drawn wider and looser, so there are two drawings.
pub(crate) fn lockup_file(mode: Mode, height: f32) -> &'static str {
    match (mode, height > HEAD) {
        (Mode::Light, false) => "brand/lockup-light.svg",
        (Mode::Dark, false) => "brand/lockup-dark.svg",
        (Mode::Light, true) => "brand/lockup-large-light.svg",
        (Mode::Dark, true) => "brand/lockup-large-dark.svg",
    }
}

/// The quarter slice and the wordmark "Quarter", `height` points high: [`HEAD`] or [`ABOUT`]. A file is sharp at the
/// size that it is made for, so another height needs a file of its own.
pub fn lockup(t: &Theme, height: f32) -> Img {
    img(lockup_file(t.mode, height)).w(px(height * LOCKUP)).h(px(height)).flex_none()
}

/// The fill of a primary button: one plain blue, the lightest of the brand on which white words keep 4.5 to 1.
pub fn primary_fill(t: &Theme) -> Background {
    c(crate::tokens::colour(t, "primary")).into()
}
