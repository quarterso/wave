//! What the keyboard is on is brought into view. A control says where it is when the keyboard comes to it, and the
//! scrolled box around it moves until it can be seen.
//!
//! It moves once, when the keyboard arrives. After that the wheel may take the control out of view again.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Bounds, Div, Element, ElementId, FocusHandle, GlobalElementId, InspectorElementId, Interactivity, LayoutId, Overflow, Pixels, Position,
    ScrollHandle, Stateful, Style, StyleRefinement, Window, point, prelude::*, px,
};

/// Room kept between the control and the edge of the box: the ring of the keyboard and a little more.
const ROOM: f32 = 8.;

/// How far to move what stands from `from` to `to`, so that it is seen between `top` and `bottom`. Nothing when it is
/// seen already, or when it fills the whole view. What is larger than the view shows its beginning.
fn into_view(from: f32, to: f32, top: f32, bottom: f32) -> f32 {
    if from >= top && to <= bottom || from <= top && to >= bottom {
        0.
    } else if from < top || to - from > bottom - top {
        top - from
    } else {
        bottom - to
    }
}

/// Lies under a control, as large as it, and draws nothing. When the keyboard comes to the control it asks the boxes
/// around it to show it.
pub(crate) struct Spot;

/// A handle of its own below the control tells whether the control has the keyboard, and whether it had it already.
#[derive(Clone)]
struct Seen {
    here: FocusHandle,
    was: Rc<Cell<bool>>,
}

impl Element for Spot {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some("keyboard-spot".into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let mut s = Style { position: Position::Absolute, ..Default::default() };
        s.inset.top = px(0.).into();
        s.inset.right = px(0.).into();
        s.inset.bottom = px(0.).into();
        s.inset.left = px(0.).into();
        (window.request_layout(s, [], cx), ())
    }

    fn prepaint(&mut self, id: Option<&GlobalElementId>, _: Option<&InspectorElementId>, b: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        let Some(id) = id else { return };
        let seen = window.with_element_state(id, |kept: Option<Seen>, _| {
            let s = kept.unwrap_or_else(|| Seen { here: cx.focus_handle(), was: Rc::default() });
            (s.clone(), s)
        });
        window.set_focus_handle(&seen.here, cx);
        // The window itself has the keyboard too, around everything. Only a control that Tab reaches counts.
        let on = window.focused(cx).is_some_and(|f| f.tab_stop) && seen.here.within_focused(window, cx);
        if on && !seen.was.get() && window.last_input_was_keyboard() {
            // A control inside another one asks after it, and the outer one is what has the keyboard.
            let first = window.take_autoscroll().unwrap_or(b);
            window.request_autoscroll(first);
        }
        seen.was.set(on);
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), _: &mut (), _: &mut Window, _: &mut App) {}
}

/// `div().id(..).overflow_y_scroll().follows_focus()`: a scrolled box that moves to the control that the keyboard is on.
/// It is built on like any other box. For a handle of your own, call `track_scroll` after this.
pub trait FollowsFocus {
    fn follows_focus(self) -> Follow;
}

impl FollowsFocus for Stateful<Div> {
    fn follows_focus(self) -> Follow {
        Follow { inner: self, handle: None }
    }
}

pub struct Follow {
    inner: Stateful<Div>,
    handle: Option<ScrollHandle>,
}

impl Follow {
    /// Here and not only in the trait, so that this box knows the handle too.
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }
}

impl Styled for Follow {
    fn style(&mut self) -> &mut StyleRefinement {
        self.inner.style()
    }
}

impl InteractiveElement for Follow {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.inner.interactivity()
    }
}

impl StatefulInteractiveElement for Follow {}

impl ParentElement for Follow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.inner.extend(elements)
    }
}

impl Element for Follow {
    type RequestLayoutState = <Stateful<Div> as Element>::RequestLayoutState;
    type PrepaintState = <Stateful<Div> as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.inner)
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.inner.source_location()
    }

    fn a11y_role(&self) -> Option<gpui::Role> {
        self.inner.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut gpui::accesskit::Node) {
        self.inner.write_a11y_info(node)
    }

    fn request_layout(&mut self, id: Option<&GlobalElementId>, inspector: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, Self::RequestLayoutState) {
        // Where it is scrolled to is kept between pictures under its id, as the box itself would.
        if self.handle.is_none()
            && let Some(id) = id
        {
            self.handle = Some(window.with_element_state(id, |kept: Option<ScrollHandle>, _| {
                let h = kept.unwrap_or_default();
                (h.clone(), h)
            }));
        }
        if let Some(h) = &self.handle {
            let inner = std::mem::replace(&mut self.inner, gpui::div().id("taken"));
            self.inner = inner.track_scroll(h);
        }
        self.inner.request_layout(id, inspector, window, cx)
    }

    fn prepaint(&mut self, id: Option<&GlobalElementId>, inspector: Option<&InspectorElementId>, b: Bounds<Pixels>, layout: &mut Self::RequestLayoutState, window: &mut Window, cx: &mut App) -> Self::PrepaintState {
        // What a control beside this box asked for is not for this box.
        let others = window.take_autoscroll();
        let done = self.inner.prepaint(id, inspector, b, layout, window, cx);
        let Some(mut at) = window.take_autoscroll() else {
            if let Some(o) = others {
                window.request_autoscroll(o);
            }
            return done;
        };
        if let Some(h) = &self.handle {
            let (old, most) = (h.offset(), h.max_offset());
            let down = into_view(f32::from(at.top()) - ROOM, f32::from(at.bottom()) + ROOM, f32::from(b.top()), f32::from(b.bottom()));
            let along = into_view(f32::from(at.left()) - ROOM, f32::from(at.right()) + ROOM, f32::from(b.left()), f32::from(b.right()));
            // Only the way the box scrolls: what sticks out of its other side is cut off there, and the wheel could not bring it back.
            let scrolls = self.inner.style().overflow.clone();
            let (x, y) = (scrolls.x == Some(Overflow::Scroll), scrolls.y == Some(Overflow::Scroll));
            let new = point(
                if x { (old.x + px(along)).clamp(-most.x, px(0.)) } else { old.x },
                if y { (old.y + px(down)).clamp(-most.y, px(0.)) } else { old.y },
            );
            if new != old {
                h.set_offset(new);
                at.origin.x += new.x - old.x;
                at.origin.y += new.y - old.y;
                // This picture is laid out already, so the next one shows it.
                window.defer(cx, |window, _| window.refresh());
            }
        }
        // A box around this one may have to move as well.
        window.request_autoscroll(at);
        done
    }

    fn paint(&mut self, id: Option<&GlobalElementId>, inspector: Option<&InspectorElementId>, b: Bounds<Pixels>, layout: &mut Self::RequestLayoutState, prepaint: &mut Self::PrepaintState, window: &mut Window, cx: &mut App) {
        self.inner.paint(id, inspector, b, layout, prepaint, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, KeyDownEvent, Render, div};
    use quarter_shell::theme::Theme;

    use super::*;
    use crate::look::{Kind, button, tab_moves};

    #[test]
    fn only_what_is_out_of_view_moves() {
        assert_eq!(into_view(10., 40., 0., 100.), 0.);
        assert_eq!(into_view(90., 120., 0., 100.), -20.);
        assert_eq!(into_view(-30., 0., 0., 100.), 30.);
        assert_eq!(into_view(150., 400., 0., 100.), -150., "larger than the view: its beginning");
        assert_eq!(into_view(-50., 200., 0., 100.), 0., "it fills the view already");
    }

    /// Twelve buttons in a box with room for about three.
    struct Long {
        focus: FocusHandle,
        scroll: ScrollHandle,
    }

    impl Render for Long {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let t = Theme::new(Default::default(), None);
            div().id("page").size_full().track_focus(&self.focus).on_key_down(|e: &KeyDownEvent, w, cx| _ = tab_moves(e, w, cx)).child(
                div().id("long").flex().flex_col().w(px(200.)).h(px(120.)).overflow_y_scroll().follows_focus().track_scroll(&self.scroll)
                    .children((0..12usize).map(|i| button(&t, ("row", i), format!("Row {i}"), None, Kind::Quiet, |_, _, _| {}))),
            )
        }
    }

    /// Tab goes down a long list and the list goes along, round to its beginning too. The wheel is not held back.
    #[gpui::test]
    fn a_list_goes_along_with_the_keyboard(cx: &mut gpui::TestAppContext) {
        let (page, cx) = cx.add_window_view(|window, cx| {
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            Long { focus, scroll: ScrollHandle::new() }
        });
        cx.run_until_parked();
        let press = |cx: &mut gpui::VisualTestContext, key: &str, times: usize| for _ in 0..times {
            cx.simulate_keystrokes(key);
            cx.run_until_parked();
        };
        let scroll = page.read_with(cx, |p, _| p.scroll.clone());
        press(cx, "tab", 1);
        assert_eq!(scroll.offset().y, px(0.), "the first one is seen already");
        press(cx, "tab", 11);
        let (at, view) = (scroll.bounds_for_item(11).expect("the last row"), scroll.bounds());
        let top = at.top() + scroll.offset().y;
        assert!(scroll.offset().y < px(0.) && top >= view.top() && top + at.size.height <= view.bottom() + px(1.), "the last row is seen: {at:?} in {view:?}");

        // Scrolled by hand, with the keyboard still on the last row: it stays where the person put it.
        scroll.set_offset(point(px(0.), px(0.)));
        page.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert_eq!(scroll.offset().y, px(0.));

        press(cx, "shift-tab", 1);
        assert!(scroll.offset().y < px(0.), "the row before it is brought into view");
        press(cx, "tab", 2);
        assert_eq!(scroll.offset().y, px(0.), "round to the first row");
    }
}
