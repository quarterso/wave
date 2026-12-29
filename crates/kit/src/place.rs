//! Where a window opens: where it was last time, when that is still on a screen that is connected, else in the middle
//! of the main screen. Never off a screen. Kept in `window.json` in the app's own settings folder, written a moment after
//! the window stops moving, not while it moves.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gpui::{App, Bounds, Context, Pixels, Size, Window, WindowBounds, point, px, size};
use serde_json::{Value, json};

/// A rectangle on the desktop, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    fn overlap(&self, o: &Rect) -> f32 {
        let w = (self.x + self.w).min(o.x + o.w) - self.x.max(o.x);
        let h = (self.y + self.h).min(o.y + o.h) - self.y.max(o.y);
        w.max(0.) * h.max(0.)
    }
}

/// Is a window at `r` on one of these screens? Most of it must be on one screen, and the top of it, where it is taken
/// with the mouse, must be on that screen too.
pub fn on_a_screen(r: Rect, screens: &[Rect]) -> bool {
    if !(r.w >= 200. && r.h >= 150. && [r.x, r.y, r.w, r.h].iter().all(|v| v.is_finite())) {
        return false;
    }
    let top = Rect { x: r.x + 40., y: r.y, w: (r.w - 80.).max(40.), h: 40. };
    screens.iter().any(|s| r.overlap(s) >= 0.6 * r.w * r.h && top.overlap(s) >= 0.5 * top.w * top.h)
}

fn file(app: &str) -> Option<PathBuf> {
    Some(crate::settings::quarter_dir()?.join(app).join("window.json"))
}

fn rect(b: Bounds<Pixels>) -> Rect {
    Rect { x: f32::from(b.origin.x), y: f32::from(b.origin.y), w: f32::from(b.size.width), h: f32::from(b.size.height) }
}

/// What the file says: the rectangle and whether the window filled the screen.
pub fn read(text: &str) -> Option<(Rect, bool)> {
    let v: Value = serde_json::from_str(text).ok()?;
    let n = |k: &str| v.get(k)?.as_f64().map(|x| x as f32);
    Some((Rect { x: n("x")?, y: n("y")?, w: n("w")?, h: n("h")? }, v.get("maximized").and_then(Value::as_bool).unwrap_or(false)))
}

/// Where a window of `app` opens: last time's place if it is on a screen now, else `normal` in the middle of the main screen.
pub fn window_bounds(app: &str, normal: Size<Pixels>, cx: &App) -> WindowBounds {
    let screens: Vec<Rect> = cx.displays().iter().map(|d| rect(d.bounds())).collect();
    let kept = file(app).and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| read(&t));
    if let Some((r, maximized)) = kept
        && on_a_screen(r, &screens)
    {
        let b = Bounds { origin: point(px(r.x), px(r.y)), size: size(px(r.w), px(r.h)) };
        return if maximized { WindowBounds::Maximized(b) } else { WindowBounds::Windowed(b) };
    }
    let main = cx.primary_display().map(|d| d.id());
    WindowBounds::Windowed(Bounds::centered(main, normal, cx))
}

/// Keeps where this window is, a moment after it stops moving or changing size.
pub fn remember<V: 'static>(app: &'static str, window: &mut Window, cx: &mut Context<V>) {
    let turn = Rc::new(Cell::new(0u64));
    cx.observe_window_bounds(window, move |_, window, cx| {
        let (b, maximized) = match window.window_bounds() {
            WindowBounds::Windowed(b) => (b, false),
            WindowBounds::Maximized(b) => (b, true),
            WindowBounds::Fullscreen(_) => return,
        };
        let me = turn.get() + 1;
        turn.set(me);
        let turn = turn.clone();
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(Duration::from_millis(700)).await;
            if turn.get() != me {
                return;
            }
            let r = rect(b);
            if let Some(f) = file(app) {
                let _ = f.parent().map(std::fs::create_dir_all);
                let _ = std::fs::write(f, json!({ "x": r.x, "y": r.y, "w": r.w, "h": r.h, "maximized": maximized }).to_string());
            }
        })
        .detach();
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAPTOP: Rect = Rect { x: 0., y: 0., w: 1512., h: 982. };
    const LEFT: Rect = Rect { x: -1920., y: 0., w: 1920., h: 1080. };

    #[test]
    fn a_window_on_a_screen_stays_there() {
        assert!(on_a_screen(Rect { x: 100., y: 80., w: 1200., h: 760. }, &[LAPTOP]));
        assert!(on_a_screen(Rect { x: -1700., y: 100., w: 1360., h: 860. }, &[LAPTOP, LEFT]));
    }

    /// The tester's case: x around 2710 on a computer whose screens end at 1512. And a screen that was unplugged.
    #[test]
    fn a_window_off_every_screen_is_not_put_there() {
        assert!(!on_a_screen(Rect { x: 2710., y: 120., w: 1360., h: 860. }, &[LAPTOP]));
        assert!(!on_a_screen(Rect { x: -1700., y: 100., w: 1360., h: 860. }, &[LAPTOP]));
        // Most of it on the screen, but its top above the screen, where it cannot be taken.
        assert!(!on_a_screen(Rect { x: 100., y: -60., w: 1200., h: 700. }, &[LAPTOP]));
        // Half off the right edge.
        assert!(!on_a_screen(Rect { x: 1000., y: 100., w: 1200., h: 700. }, &[LAPTOP]));
        assert!(!on_a_screen(Rect { x: 0., y: 0., w: f32::NAN, h: 700. }, &[LAPTOP]));
        assert!(!on_a_screen(Rect { x: 0., y: 0., w: 10., h: 10. }, &[LAPTOP]));
        assert!(!on_a_screen(Rect { x: 100., y: 100., w: 1200., h: 700. }, &[]));
    }

    #[test]
    fn the_file_is_read_and_a_broken_one_is_not() {
        assert_eq!(read(r#"{"x":10,"y":20,"w":1360,"h":860,"maximized":true}"#), Some((Rect { x: 10., y: 20., w: 1360., h: 860. }, true)));
        assert_eq!(read(r#"{"x":10,"y":20,"w":1360}"#), None);
        assert_eq!(read("{ not json"), None);
    }
}
