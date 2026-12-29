//! The row of tabs: one line high, on the white of the top bar. The open tab is a soft filled pill (light grey, a lighter
//! grey in dark) with slightly bolder text. No box, no underline, no line between tabs. A tab has its sign, its name, a
//! dot while it is not saved, and a small cross. The blue ring is for the keyboard only.

use gpui::{Div, ElementId, FontWeight, Role, SharedString, Stateful, div, prelude::*, px};
use quarter_shell::theme::Theme;

use crate::FollowsFocus;
use crate::look::{c, icon, reach};
use crate::scale;

/// The row that holds the tabs. It scrolls sideways when they do not fit, and to the tab that the keyboard is on.
pub fn row(t: &Theme, id: impl Into<ElementId>, label: impl Into<SharedString>) -> crate::follow::Follow {
    div()
        .id(id)
        .role(Role::TabList)
        .aria_label(label.into())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(scale::S1))
        .h(px(scale::TAB + scale::S2))
        .px(px(scale::S2))
        .bg(c(t.surface))
        .overflow_x_scroll()
        .follows_focus()
}

/// One tab. The app adds its sign, its name and what a press does.
pub fn tab(t: &Theme, id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    let (fill, hover) = (c(crate::tokens::colour(t, "fill")), c(t.surface_hover));
    reach(t, div().id(id))
        .role(Role::Tab)
        .aria_label(label.into())
        .aria_selected(on)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(scale::S2))
        .h(px(scale::TAB - scale::S1))
        .px(px(scale::S3))
        .rounded_full()
        .cursor_pointer()
        .text_size(px(scale::BODY))
        .text_color(c(if on { t.ink } else { t.ink_2 }))
        .when(on, |d| d.bg(fill).font_weight(FontWeight::MEDIUM))
        .when(!on, |d| d.hover(move |h| h.bg(hover)))
}

/// The dot of a tab whose file is not saved.
pub fn unsaved(t: &Theme) -> Div {
    div().flex_none().size(px(scale::S2 - 1.)).rounded_full().bg(c(t.action))
}

/// The small cross that closes a tab. The app stops the press from reaching the tab.
pub fn close(t: &Theme, id: impl Into<ElementId>) -> Stateful<Div> {
    reach(t, div().id(id)).role(Role::Button).aria_label("Close tab").flex_none().rounded_sm().p(px(scale::S1 / 2.)).hover(|h| h.bg(c(t.surface_hover))).child(icon("x", scale::LABEL, c(t.ink_3)))
}

/// Which tab is next with Ctrl+Tab, or before with Ctrl+Shift+Tab: round at the ends.
pub fn step(count: usize, at: usize, forward: bool) -> usize {
    match (count, forward) {
        (0, _) => 0,
        (n, true) => (at + 1) % n,
        (n, false) => (at + n - 1) % n,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No selection box or underline: the open tab is a fill, never a line.
    #[test]
    fn a_tab_has_no_box_and_no_underline() {
        let src = include_str!("tabs.rs").split("#[cfg(test)]").next().unwrap();
        assert!(!src.contains(".border"), "a tab or its row has a border");
    }

    #[test]
    fn the_next_tab_goes_round() {
        assert_eq!(step(3, 2, true), 0);
        assert_eq!(step(3, 0, false), 2);
        assert_eq!(step(3, 1, true), 2);
        assert_eq!(step(0, 0, true), 0);
    }
}
