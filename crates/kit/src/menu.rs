//! The menus in the title bar: File, Edit, View and the others, the same in every Quarter app. They are made of the
//! app's commands, so a menu shows the key a person gave a command, and nothing is in a menu that has no command.
//!
//! By the keyboard: Tab reaches the row of titles, and F10 does on Windows and Linux. Left and Right go over the titles,
//! Down, Enter or Space opens one, Up and Down go over its commands, Enter runs one, Escape closes.

use gpui::{App, Context, Div, Entity, EventEmitter, FocusHandle, FontWeight, KeyDownEvent, MouseButton, Role, SharedString, Subscription, Window, anchored, deferred, div, prelude::*, px};
use quarter_shell::theme::Theme;

use crate::look::{c, halo, key_text};
use crate::titlebar::control;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub title: String,
    /// "ctrl-o"
    pub keys: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    pub title: &'static str,
    /// Groups with a line between them.
    pub parts: Vec<Vec<Item>>,
}

/// Somebody picked the command with this id.
pub struct Pick(pub String);

pub struct MenuBar {
    pub theme: Theme,
    menus: Vec<Menu>,
    open: Option<usize>,
    /// The title and the command in the open menu that the keyboard is at.
    title: usize,
    at: Option<usize>,
    /// One hold of the keyboard for the whole row, made with its first picture, and what had the keyboard before.
    focus: Option<FocusHandle>,
    before: Option<FocusHandle>,
    /// Whether F10 comes here although a command has it: see [`MenuBar::lend_f10`].
    f10_lent: bool,
    f10: Option<Subscription>,
}

impl EventEmitter<Pick> for MenuBar {}

/// In which menu a command stands, by the first word of its id, and how far down.
fn place(id: &str) -> (usize, usize) {
    let (first, rest) = id.split_once('.').unwrap_or((id, ""));
    match first {
        "app" if rest == "quit" => (0, 9),
        "app" => (0, 8),
        "file" if rest.starts_with("save") || matches!(rest, "report" | "excel") => (0, 2),
        "file" | "folder" | "project" => (0, 1),
        "edit" if matches!(rest, "undo" | "redo") => (1, 0),
        "edit" if rest.starts_with("go-to") || rest.starts_with("find") || rest.starts_with("replace") => (1, 3),
        "edit" => (1, 1),
        "find" | "search" | "go" => (1, 3),
        "view" => (2, 0),
        "tool" | "insert" => (3, 0),
        "part" | "add" => (3, 1),
        "run" | "task" | "test" | "debug" | "data" => (4, 0),
        "memory" => (4, 1),
        "git" | "checkpoint" => (5, 0),
        "agent" | "claude" => (6, 0),
        "help" => (7, 0),
        _ => (2, 2),
    }
}

const TITLES: [&str; 8] = ["File", "Edit", "View", "Insert", "Run", "History", "Agent", "Help"];

/// Menus from commands: id, words, key. They keep the order of the list within their group.
pub fn menus<'a>(commands: impl Iterator<Item = (&'a str, &'a str, String)>) -> Vec<Menu> {
    let mut all: Vec<Vec<(usize, Item)>> = vec![vec![]; TITLES.len()];
    for (id, title, keys) in commands {
        let (m, part) = place(id);
        all[m].push((part, Item { id: id.into(), title: title.into(), keys }));
    }
    all.into_iter().zip(TITLES).filter(|a| !a.0.is_empty()).map(|(mut v, title)| {
        v.sort_by_key(|i| i.0);
        let mut parts: Vec<Vec<Item>> = vec![];
        let mut last = None;
        for (p, i) in v {
            if last != Some(p) {
                parts.push(vec![]);
                last = Some(p);
            }
            if let Some(g) = parts.last_mut() {
                g.push(i);
            }
        }
        Menu { title, parts }
    }).collect()
}

/// Brings the menus up to date. Nothing happens when they are as they were, so it may be called at every picture.
pub fn keep(bar: &Entity<MenuBar>, theme: &Theme, menus: Vec<Menu>, cx: &mut App) {
    let b = bar.read(cx);
    if b.menus != menus || b.theme != *theme {
        let t = theme.clone();
        bar.update(cx, |b, cx| b.set(t, menus, cx));
    }
}

impl MenuBar {
    pub fn new(theme: Theme, menus: Vec<Menu>) -> MenuBar {
        MenuBar { theme, menus, open: None, title: 0, at: None, focus: None, before: None, f10_lent: false, f10: None }
    }

    /// For an app that has a command on F10 which means something only at times, as Kernel's step over a line does while a
    /// program is being debugged. With `yes` the key goes to the menus now, and without it to the command. Say it at every
    /// picture.
    pub fn lend_f10(&mut self, yes: bool) {
        self.f10_lent = yes;
    }

    /// Whether the keyboard is on the row of menus.
    pub fn has_keyboard(&self, window: &Window) -> bool {
        self.focus.as_ref().is_some_and(|f| f.is_focused(window))
    }

    /// Takes the keyboard, and keeps in mind who had it.
    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(f) = self.focus.clone().filter(|f| !f.is_focused(window)) else { return };
        self.before = window.focused(cx);
        window.focus(&f, cx);
    }

    /// Closes, and gives the keyboard back. A command such as Copy is for whatever had it, so this comes before the pick.
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (self.open, self.at) = (None, None);
        if let Some(f) = self.before.take() {
            window.focus(&f, cx);
        }
        cx.notify();
    }

    fn count(&self, i: usize) -> usize {
        self.menus.get(i).map_or(0, |m| m.parts.iter().map(Vec::len).sum())
    }

    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (key, titles) = (e.keystroke.key.as_str(), self.menus.len());
        if e.keystroke.modifiers.modified() || titles == 0 {
            if key == "tab" {
                (self.open, self.at, self.before) = (None, None, None);
                cx.notify();
            }
            return;
        }
        self.title = self.open.unwrap_or(self.title).min(titles - 1);
        let rows = self.count(self.title);
        match (key, self.open.is_some()) {
            // On to the next control of the window, which the window does.
            ("tab", _) => {
                (self.open, self.at, self.before) = (None, None, None);
                return cx.notify();
            }
            ("left" | "right", open) => {
                self.title = crate::tabs::step(titles, self.title, key == "right");
                if open {
                    (self.open, self.at) = (Some(self.title), Some(0));
                }
            }
            ("down" | "enter" | "space", false) => (self.open, self.at) = (Some(self.title), Some(0)),
            ("up", false) => (self.open, self.at) = (Some(self.title), rows.checked_sub(1)),
            ("down", true) => self.at = Some(self.at.map_or(0, |a| crate::tabs::step(rows, a, true))),
            ("up", true) => self.at = self.at.map_or(rows.checked_sub(1), |a| Some(crate::tabs::step(rows, a, false))),
            ("home", true) => self.at = Some(0),
            ("end", true) => self.at = rows.checked_sub(1),
            ("enter" | "space", true) => {
                let id = self.at.and_then(|a| self.menus[self.title].parts.iter().flatten().nth(a)).map(|i| i.id.clone());
                self.leave(window, cx);
                if let Some(id) = id {
                    cx.emit(Pick(id));
                }
            }
            ("escape", open) if open || self.before.is_some() => self.leave(window, cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// F10 goes to the menus and back, wherever the keyboard is in this window. Not on a Mac, where it is no such key.
    fn hear_f10(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if cfg!(target_os = "macos") || self.f10.is_some() {
            return;
        }
        let (me, id) = (cx.entity().downgrade(), window.window_handle().window_id());
        self.f10 = Some(cx.intercept_keystrokes(move |e, window, cx| {
            if e.keystroke.key != "f10" || e.keystroke.modifiers.modified() || window.window_handle().window_id() != id || crate::ask::is_open(window) {
                return;
            }
            let done = me.update(cx, |b, cx| {
                // A person may have given F10 to a command.
                if !b.f10_lent && b.menus.iter().flat_map(|m| m.parts.iter().flatten()).any(|i| i.keys.split(' ').any(|k| k == "f10")) {
                    return false;
                }
                if b.has_keyboard(window) {
                    b.leave(window, cx);
                } else {
                    b.title = 0;
                    b.enter(window, cx);
                    cx.notify();
                }
                true
            });
            if done.unwrap_or(false) {
                cx.stop_propagation();
            }
        }));
    }

    /// After a person changed their keys, or the look.
    fn set(&mut self, theme: Theme, menus: Vec<Menu>, cx: &mut Context<Self>) {
        (self.theme, self.menus) = (theme, menus);
        cx.notify();
    }

    fn list(&self, m: &Menu, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let n = m.parts.len();
        let mut row = 0;
        div().flex().flex_col().min_w(px(236.)).p(px(6.)).rounded(px(14.)).bg(c(crate::tokens::colour(t, "pill"))).shadow(vec![gpui::BoxShadow { color: c(crate::tokens::colour(t, "shadow")), offset: gpui::point(px(0.), px(8.)), blur_radius: px(32.), spread_radius: px(0.), inset: false }]).text_size(px(crate::scale::BODY)).text_color(c(t.ink))
            .children(m.parts.iter().enumerate().map(|(k, part)| {
                div().flex().flex_col().when(k + 1 < n, |d| d.pb(px(6.))).children(part.iter().map(|i| {
                    let id = i.id.clone();
                    let here = self.at == Some(row);
                    row += 1;
                    div().id(SharedString::from(format!("menu {}", i.id))).role(Role::MenuItem).aria_label(SharedString::from(i.title.clone())).aria_selected(here).when(here, |d| d.bg(c(crate::tokens::colour(t, "fill")))).flex().items_center().gap_6().h(px(30.)).px_2p5().rounded(px(8.)).cursor_pointer().hover(|h| h.bg(c(crate::tokens::colour(t, "fill"))))
                        .child(div().flex_1().whitespace_nowrap().child(i.title.clone())).child(div().flex_none().font_family(t.font_mono).text_size(px(crate::scale::NOTE)).text_color(c(t.ink_3)).child(key_text(&i.keys)))
                        .on_click(cx.listener(move |s, _, w, cx| {
                            s.leave(w, cx);
                            cx.emit(Pick(id.clone()));
                        }))
                }).collect::<Vec<_>>())
            }))
    }
}

impl Render for MenuBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.hear_f10(window, cx);
        let focus = self.focus.get_or_insert_with(|| cx.focus_handle().tab_stop(true)).clone();
        // The ring is on the title that the keyboard is at.
        let ring = (focus.is_focused(window) && window.last_input_was_keyboard()).then_some(self.title);
        let t = self.theme.clone();
        let open = self.open;
        div().id("menu-bar").role(Role::MenuBar).aria_label("Menus").track_focus(&focus).on_key_down(cx.listener(Self::key)).flex().flex_none().items_center().children(self.menus.iter().enumerate().map(|(i, m)| {
            let on = open == Some(i);
            div().relative()
                .child(
                    control(div(), cx).id(("menu-title", i)).role(Role::MenuItem).aria_label(m.title).aria_expanded(on).flex().items_center().h(px(28.)).px(px(10.)).rounded_full().cursor_pointer().text_size(px(13.)).text_color(c(if on { t.ink } else { t.ink_2 })).when(on, |d| d.bg(c(t.surface_hover)).font_weight(FontWeight::MEDIUM)).hover(|h| h.bg(c(t.surface_hover)).text_color(c(t.ink))).when(ring == Some(i), |d| d.shadow(halo(&t))).child(m.title)
                        // With one open, passing over another opens that one, as menus do everywhere.
                        .on_hover(cx.listener(move |s, over: &bool, _, cx| if *over && s.open.is_some_and(|o| o != i) {
                            (s.open, s.title, s.at) = (Some(i), i, None);
                            cx.notify();
                        }))
                        .on_mouse_down(MouseButton::Left, cx.listener(move |s, _, w, cx| {
                            if s.open == Some(i) {
                                s.leave(w, cx);
                            } else {
                                (s.open, s.title, s.at) = (Some(i), i, None);
                                s.enter(w, cx);
                            }
                            cx.stop_propagation();
                            cx.notify();
                        })),
                )
                .when(on, |d| d.child(div().absolute().top(px(28.)).left_0().child(deferred(anchored().child(self.list(m, cx).occlude().on_mouse_down_out(cx.listener(|s, _, w, cx| s.leave(w, cx))))).with_priority(9))))
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_find_their_menu() {
        let v = menus([("view.fit", "Fit", "f"), ("file.open", "Open…", "ctrl-o"), ("app.settings", "Settings", "ctrl-,"), ("file.save", "Save", "ctrl-s"), ("edit.undo", "Undo", "ctrl-z"), ("part.res", "Resistor", ""), ("run", "Run", "f5")].into_iter().map(|(a, b, k)| (a, b, k.to_string())));
        assert_eq!(v.iter().map(|m| m.title).collect::<Vec<_>>(), ["File", "Edit", "View", "Insert", "Run"]);
        assert_eq!(v[0].parts.iter().map(|p| p.iter().map(|i| i.id.as_str()).collect::<Vec<_>>()).collect::<Vec<_>>(), [vec!["file.open"], vec!["file.save"], vec!["app.settings"]]);
    }

    /// A window with the menus over a part that has the keyboard.
    struct Page {
        focus: FocusHandle,
        bar: Entity<MenuBar>,
        picked: Vec<(String, bool)>,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().id("page").size_full().track_focus(&self.focus).on_key_down(|e, w, cx| _ = crate::look::tab_moves(e, w, cx)).child(self.bar.clone())
        }
    }

    /// The menus without a mouse. When a command is picked, the keyboard is already back where it was.
    #[gpui::test]
    fn the_menus_answer_the_keyboard(cx: &mut gpui::TestAppContext) {
        let (page, cx) = cx.add_window_view(|window, cx| {
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            let all = menus([("file.open", "Open…", "ctrl-o"), ("file.save", "Save", "ctrl-s"), ("edit.undo", "Undo", "ctrl-z")].into_iter().map(|(a, b, k)| (a, b, k.to_string())));
            let bar = cx.new(|_| MenuBar::new(Theme::new(Default::default(), None), all));
            cx.subscribe_in(&bar, window, |p: &mut Page, _, e: &Pick, w, _| {
                let home = p.focus.is_focused(w);
                p.picked.push((e.0.clone(), home));
            })
            .detach();
            Page { focus, bar, picked: vec![] }
        });
        cx.run_until_parked();
        let press = |cx: &mut gpui::VisualTestContext, keys: &str| for k in keys.split(' ') {
            cx.simulate_keystrokes(k);
            cx.run_until_parked();
        };
        let open = |cx: &mut gpui::VisualTestContext| page.read_with(cx, |p, cx| (p.bar.read(cx).open, p.bar.read(cx).at));
        // To the menus, as F10 does where there is such a key.
        let enter = |cx: &mut gpui::VisualTestContext| {
            let bar = page.read_with(cx, |p, _| p.bar.clone());
            bar.update_in(cx, |b, w, cx| b.enter(w, cx));
            cx.run_until_parked();
        };
        enter(cx);
        press(cx, "down");
        assert_eq!(open(cx), (Some(0), Some(0)));
        press(cx, "down enter");
        assert_eq!(open(cx), (None, None));
        assert_eq!(page.read_with(cx, |p, _| p.picked.clone()), [("file.save".to_string(), true)]);
        enter(cx);
        press(cx, "enter right");
        assert_eq!(open(cx), (Some(1), Some(0)), "the next menu opens beside it");
        press(cx, "escape");
        assert_eq!(open(cx), (None, None));
        assert!(cx.update(|w, cx| page.read(cx).focus.is_focused(w)), "Escape gives the keyboard back");
        press(cx, "tab");
        assert!(cx.update(|w, cx| page.read(cx).bar.read(cx).focus.as_ref().is_some_and(|f| f.is_focused(w))), "Tab reaches the menus too");
        #[cfg(not(target_os = "macos"))]
        {
            cx.update(|w, cx| page.read(cx).focus.clone().focus(w, cx));
            cx.run_until_parked();
            press(cx, "f10 down enter");
            assert_eq!(page.read_with(cx, |p, _| p.picked.last().cloned()), Some(("file.open".to_string(), true)));

            // A command of the app has F10. It keeps it, until the app lends the key to the menus.
            let bar = page.read_with(cx, |p, _| p.bar.clone());
            let on_menus = |cx: &mut gpui::VisualTestContext| cx.update(|w, cx| page.read(cx).bar.read(cx).has_keyboard(w));
            bar.update(cx, |b, cx| {
                let all = menus([("debug.over", "Step over", "f10".to_string())].into_iter());
                b.set(b.theme.clone(), all, cx);
            });
            cx.run_until_parked();
            press(cx, "f10");
            assert!(!on_menus(cx), "F10 is the command's");
            bar.update(cx, |b, _| b.lend_f10(true));
            press(cx, "f10");
            assert!(on_menus(cx), "lent, it goes to the menus");
            press(cx, "f10");
            assert!(!on_menus(cx), "and back");
        }
    }
}
