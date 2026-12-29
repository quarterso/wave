//! Our own title bar, so a window is one piece with the app. Windows keeps its snap layouts, because the
//! maximise button is told to the system as one. The Mac keeps its three lights. Linux gets our buttons.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Decorations, Div, Global, Hsla, MouseButton, Pixels, ResizeEdge, Role, Stateful, TitlebarOptions, Window,
    WindowControlArea, WindowDecorations, WindowId, WindowOptions, div, point, prelude::*, px, rgb,
};
use quarter_shell::theme::Theme;

use crate::look::{c, icon};

pub const HEIGHT: f32 = 40.;

type May = Rc<dyn Fn(&mut Window, &mut App) -> bool>;

/// What each window asks before it goes.
#[derive(Default)]
struct Asks(HashMap<WindowId, May>);

impl Global for Asks {}

/// `may` says whether the window may go now, and tells the person when it may not. It is asked by the button of the
/// system, by our own one, and before the app ends.
pub fn before_close(window: &mut Window, cx: &mut App, may: impl Fn(&mut Window, &mut App) -> bool + 'static) {
    let may: May = Rc::new(may);
    cx.default_global::<Asks>().0.insert(window.window_handle().window_id(), may.clone());
    window.on_window_should_close(cx, move |w, cx| may(w, cx));
}

/// Like [`before_close`], for a window that may have work that is not saved. `unsaved` says what, as "this sheet", or None
/// when nothing would be lost. Then the window asks, in the kit's own question over the dimmed window: Save, Don't save,
/// Cancel. `save` saves, and says whether it is done at once, so that the window may go. A save that asks for a place
/// first leaves the window open.
pub fn before_close_ask(
    window: &mut Window,
    cx: &mut App,
    unsaved: impl Fn(&mut App) -> Option<String> + 'static,
    save: impl Fn(&mut Window, &mut App) -> bool + 'static,
) {
    before_close_ask_then(window, cx, unsaved, save, |_, _| {});
}

/// [`before_close_ask`], and `discard` runs when the person picks Don't save, before the window goes: an app removes its
/// drafts there.
pub fn before_close_ask_then(
    window: &mut Window,
    cx: &mut App,
    unsaved: impl Fn(&mut App) -> Option<String> + 'static,
    save: impl Fn(&mut Window, &mut App) -> bool + 'static,
    discard: impl Fn(&mut Window, &mut App) + 'static,
) {
    let (unsaved, save, discard) = (Rc::new(unsaved), Rc::new(save), Rc::new(discard));
    before_close(window, cx, move |w, cx| {
        let Some(what) = unsaved(cx) else { return true };
        if crate::ask::is_open(w) {
            return false;
        }
        let (save, discard) = (save.clone(), discard.clone());
        crate::ask::unsaved(w, &what, move |answer, w, cx| match answer {
            0 => {
                if save(w, cx) {
                    w.remove_window();
                }
            }
            1 => {
                discard(w, cx);
                w.remove_window();
            }
            _ => {}
        });
        false
    });
}

/// Closes a window, when it may go.
pub fn close(window: &mut Window, cx: &mut App) {
    let may = cx.default_global::<Asks>().0.get(&window.window_handle().window_id()).cloned();
    if may.is_none_or(|f| f(window, cx)) {
        window.remove_window();
    }
}

/// Ends the app, when every window may go. Not at once: the window that asks for it is still busy.
pub fn quit(cx: &mut App) {
    cx.defer(|cx| {
        let asks: Vec<(WindowId, May)> = cx.default_global::<Asks>().0.iter().map(|(i, f)| (*i, f.clone())).collect();
        for (id, may) in asks {
            let Some(w) = cx.windows().into_iter().find(|w| w.window_id() == id) else { continue };
            let goes = w.update(cx, |_, w, cx| {
                let goes = may(w, cx);
                if !goes {
                    w.activate_window();
                }
                goes
            });
            if goes.is_ok_and(|g| !g) {
                return;
            }
        }
        cx.quit();
    });
}

#[cfg(target_os = "macos")]
gpui::actions!(quarter, [QuitApp]);

/// The menu of the app in the bar of the Mac. Without one there is no Quit, and Cmd+Q does nothing. The other menus are in
/// the window, as on every system. It asks about unsaved work first, as closing the window does.
#[cfg(target_os = "macos")]
pub fn mac_menu(app: &str, cx: &mut App) {
    cx.on_action(|_: &QuitApp, cx: &mut App| quit(cx));
    // The key comes first: the menu shows the key that is bound when it is made.
    cx.bind_keys([gpui::KeyBinding::new("cmd-q", QuitApp, None)]);
    cx.set_menus([gpui::Menu::new(app.to_string()).items([gpui::MenuItem::action(format!("Quit {app}"), QuitApp)])]);
}

/// Asks once before something is dropped. The second press for the same thing within twenty seconds means it.
#[derive(Default)]
pub struct Once(Option<(&'static str, Instant)>);

impl Once {
    pub fn sure(&mut self, what: &'static str) -> bool {
        let yes = self.0.is_some_and(|(w, t)| w == what && t.elapsed() < Duration::from_secs(20));
        self.0 = (!yes).then(|| (what, Instant::now()));
        yes
    }

    /// Something was typed or saved since: what was answered before was about another state.
    pub fn clear(&mut self) {
        self.0 = None;
    }
}

/// The title of a tool window: "Versions - Statics", the tool and then the app that it belongs to.
pub fn tool_title(tool: &str, app_id: &str) -> String {
    match app_id.strip_prefix("quarter.").filter(|a| !a.is_empty()) {
        // Wave keeps its old app id.
        Some("wavefront") => format!("{tool} - Wave"),
        Some(a) => format!("{tool} - {}{}", a[..1].to_uppercase(), &a[1..]),
        None => tool.to_string(),
    }
}

/// The options every Quarter window opens with.
pub fn window_options(title: &str, app_id: &str) -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(title.to_string().into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(14.), px(13.))),
        }),
        window_decorations: Some(WindowDecorations::Client),
        app_id: Some(app_id.into()),
        ..Default::default()
    }
}

/// The bar. `content` fills the space between the edge and the window buttons; what is not a button in it
/// drags the window. An app shows there only what fits. What does not is cut off, and never lies over the buttons.
pub fn title_bar(t: &Theme, window: &Window, content: AnyElement) -> Stateful<Div> {
    crate::timing::drawn();
    let mac = cfg!(target_os = "macos");
    let full = window.is_fullscreen();
    div()
        .id("title-bar")
        .role(Role::TitleBar)
        .window_control_area(WindowControlArea::Drag)
        .flex()
        .flex_none()
        .items_center()
        .h(px(HEIGHT))
        .w_full()
        // The same white as the side panels, above the soft grey of the work area.
        .bg(c(t.surface))
        .when(mac && !full, |d| d.pl(px(78.)))
        .when(!mac || full, |d| d.pl(px(10.)))
        .on_mouse_down(MouseButton::Left, |e, window, _| {
            if e.click_count == 2 {
                if cfg!(target_os = "macos") { window.titlebar_double_click() } else if cfg!(target_os = "linux") { window.zoom_window() }
            } else if cfg!(target_os = "linux") {
                window.start_window_move();
            }
        })
        .on_mouse_down(MouseButton::Right, |e, window, _| window.show_window_menu(e.position))
        .child(div().flex().flex_1().min_w_0().h_full().items_center().overflow_hidden().child(content))
        .when(!mac && !full, |d| d.child(buttons(t, window)))
}

fn buttons(t: &Theme, window: &Window) -> Div {
    let one = |id: &'static str, label: &'static str, name: &'static str, area: WindowControlArea, hover: Hsla, ink: Option<Hsla>| {
        let plain = c(t.ink_2);
        div()
            .id(id)
            .debug_selector(move || id.to_string())
            .group(id)
            .role(Role::Button)
            .aria_label(label)
            // The bar around the buttons is a Drag area too, and painted first. GPUI on Windows answers WM_NCHITTEST
            // with the first painted area under the mouse, so without this the bar wins and a button is a caption.
            .occlude()
            .window_control_area(area)
            .flex()
            .items_center()
            .justify_center()
            .w(px(44.))
            .h(px(32.))
            .rounded_lg()
            .hover(move |s| s.bg(hover))
            .child(icon(name, 15., plain).when_some(ink, |i, ink| i.group_hover(id, move |s| s.text_color(ink))))
            // Windows acts on the area itself; elsewhere the click does it.
            .when(cfg!(not(windows)), |d| {
                d.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_click(move |_, window, cx| match area {
                    WindowControlArea::Min => window.minimize_window(),
                    WindowControlArea::Max => window.zoom_window(),
                    _ => close(window, cx),
                })
            })
    };
    let soft = c(t.surface_hover);
    let big = window.is_maximized();
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_0p5()
        .pr_1p5()
        .child(one("win-min", "Minimise", "minus", WindowControlArea::Min, soft, None))
        .child(one("win-max", if big { "Restore" } else { "Maximise" }, if big { "copy" } else { "square" }, WindowControlArea::Max, soft, None))
        .child(one("win-close", "Close", "x", WindowControlArea::Close, rgb(0xd1364b).into(), Some(gpui::white())))
}

/// The frame around everything: on Linux the window draws its own rounded corners, shadow and resize edges.
pub fn frame(t: &Theme, window: &mut Window, child: impl IntoElement) -> Div {
    let inset: Pixels = px(10.);
    let body = div().relative().size_full().overflow_hidden().bg(c(t.app_bg)).child(child).children(crate::settings::over(t, window)).children(crate::ask::over(t, window));
    match window.window_decorations() {
        Decorations::Server => {
            window.set_client_inset(px(0.));
            div().size_full().child(body)
        }
        Decorations::Client { tiling } => {
            let free = !(tiling.top || tiling.bottom || tiling.left || tiling.right);
            let pad = if free { inset } else { px(0.) };
            window.set_client_inset(pad);
            let edge = |e: ResizeEdge, d: Div| {
                d.absolute().occlude().cursor(cursor(e)).on_mouse_down(MouseButton::Left, move |_, window, _| window.start_window_resize(e))
            };
            div()
                .relative()
                .size_full()
                .p(pad)
                .child(body.when(free, |d| d.rounded_xl().shadow_lg()))
                .when(free, |d| {
                    d.child(edge(ResizeEdge::Top, div().top_0().left(inset).right(inset).h(inset)))
                        .child(edge(ResizeEdge::Bottom, div().bottom_0().left(inset).right(inset).h(inset)))
                        .child(edge(ResizeEdge::Left, div().left_0().top(inset).bottom(inset).w(inset)))
                        .child(edge(ResizeEdge::Right, div().right_0().top(inset).bottom(inset).w(inset)))
                        .child(edge(ResizeEdge::TopLeft, div().top_0().left_0().size(inset)))
                        .child(edge(ResizeEdge::TopRight, div().top_0().right_0().size(inset)))
                        .child(edge(ResizeEdge::BottomLeft, div().bottom_0().left_0().size(inset)))
                        .child(edge(ResizeEdge::BottomRight, div().bottom_0().right_0().size(inset)))
                })
        }
    }
}

fn cursor(e: ResizeEdge) -> gpui::CursorStyle {
    use gpui::CursorStyle::*;
    match e {
        ResizeEdge::Top | ResizeEdge::Bottom => ResizeUpDown,
        ResizeEdge::Left | ResizeEdge::Right => ResizeLeftRight,
        ResizeEdge::TopLeft | ResizeEdge::BottomRight => ResizeUpLeftDownRight,
        ResizeEdge::TopRight | ResizeEdge::BottomLeft => ResizeUpRightDownLeft,
    }
}

/// The start of every app's top bar, the same in all of them: the quarter slice, the name of what is open (or the app's,
/// larger and close to the mark), and its menus. The bar ends with [`crate::bar_buttons`].
pub fn lead(t: &Theme, app: &str, title: impl Into<gpui::SharedString>, menu: impl IntoElement) -> Div {
    lead_home(t, app, title, menu, None)
}

/// As [`lead`]. With `home`, the mark is a button that goes back to the app's start.
pub fn lead_home(t: &Theme, app: &str, title: impl Into<gpui::SharedString>, menu: impl IntoElement, home: Option<Box<dyn Fn(&mut Window, &mut App)>>) -> Div {
    let title = title.into();
    let name = title.eq_ignore_ascii_case(app);
    let mark = crate::brand::mark(t);
    let mark = match home {
        Some(go) => {
            let hover = c(t.surface_hover);
            // Larger than the mark, for the hand, and the mark stays where it is in the other apps: 6 free at each side.
            crate::look::reach(t, div().id("app-mark")).debug_selector(|| "app-mark".into()).role(Role::Button).aria_label("Start")
                .flex().flex_none().items_center().justify_center().size(px(24.)).mx(px(-6.)).rounded_full().cursor_pointer().hover(move |h| h.bg(hover))
                // A press on it does not drag the window.
                .occlude().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, w, cx| go(w, cx)).child(mark).into_any_element()
        }
        None => mark.into_any_element(),
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(crate::scale::S2))
        // The name stands as close to the mark as in the Quarter lockup: 0.40 of its capital.
        .child(div().flex().flex_none().items_center().gap(px(4.)).px(px(crate::scale::S1)).child(mark).when(name, |d| d.child(crate::look::wordmark(t, &title, 15.))))
        .when(!name, |d| d.child(div().flex_none().max_w(px(280.)).truncate().font_weight(gpui::FontWeight::SEMIBOLD).child(title)))
        .child(menu)
}

/// Stops a press on a control from dragging the window. Put it on every control in the bar.
pub fn control<E: InteractiveElement>(e: E, cx: &App) -> E {
    let _ = cx;
    e.occlude().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    #[test]
    fn a_tool_window_is_named_by_the_tool_and_then_its_app() {
        assert_eq!(super::tool_title("Versions", "quarter.statics"), "Versions - Statics");
        assert_eq!(super::tool_title("Serial line", "quarter.voltage"), "Serial line - Voltage");
        assert_eq!(super::tool_title("Settings", "quarter.hub"), "Settings - Hub");
        assert_eq!(super::tool_title("Settings", "odd"), "Settings");
    }


    use gpui::{Context, Modifiers, Render, TestAppContext};

    use super::*;

    /// Only the bar, with a probe that hears every press the bar itself is under. The probe keeps the press, since a
    /// window of the test platform cannot be moved.
    struct Bar(Rc<Cell<u32>>);

    impl Render for Bar {
        fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let heard = self.0.clone();
            let t = Theme::new(Default::default(), None);
            title_bar(&t, window, div().into_any_element()).capture_any_mouse_down(move |_, _, cx| {
                heard.set(heard.get() + 1);
                cx.stop_propagation();
            })
        }
    }

    /// On Windows GPUI answers WM_NCHITTEST with the first control area, in the order they were painted, whose hitbox
    /// is under the mouse. The bar's Drag area is painted before its buttons. So where the bar is still under the
    /// mouse on a button, the button is a caption: a press there moves the window and minimise does nothing.
    /// The bar is under the mouse exactly when its own listeners hear the press, which is what the probe counts.
    #[gpui::test]
    fn the_bar_is_not_under_its_buttons(cx: &mut TestAppContext) {
        if cfg!(target_os = "macos") {
            return; // The Mac has its own three lights and none of ours.
        }
        let heard = Rc::new(Cell::new(0));
        let (_, cx) = cx.add_window_view(|_, _| Bar(heard.clone()));
        cx.run_until_parked();

        // The probe works: a press on the free bar is heard.
        cx.simulate_mouse_down(point(px(40.), px(HEIGHT / 2.)), MouseButton::Left, Modifiers::none());
        assert_eq!(heard.get(), 1, "a press on the free bar should reach the bar");

        for id in ["win-min", "win-max", "win-close"] {
            let b = cx.debug_bounds(id).unwrap_or_else(|| panic!("{id} is not drawn"));
            heard.set(0);
            cx.simulate_mouse_down(b.center(), MouseButton::Left, Modifiers::none());
            assert_eq!(heard.get(), 0, "the bar lies under {id}, so Windows takes a press there for the caption");
        }
    }
}
