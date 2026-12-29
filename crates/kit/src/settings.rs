//! The settings of a Quarter app: where they are kept while it runs, and the window that shows them. An app gives
//! its own pages and the few parts only it can draw. Light or dark, text size, motion and keys come with the kit.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

use gpui::{
    AnyElement, App, Bounds, Context, Div, Entity, FocusHandle, FontWeight, Global, KeyDownEvent, Role, SharedString, Stateful,
    Window, WindowAppearance, WindowBounds, WindowHandle, WindowOptions, div, prelude::*, px, size,
};
use quarter_settings::{Control, Item, Page, Scope, Settings};
use quarter_shell::theme::{Mode, Theme};
use serde_json::{Value, json};

use crate::FollowsFocus;
use crate::input::{Input, InputEvent};
use crate::look::{Kind, button, c, icon, icon_button, key_text, reach, stay_within};

/// The settings while the app runs. Observe it with `cx.observe_global::<Prefs>`.
pub struct Prefs(pub Settings);

impl Global for Prefs {}

static TEXT: AtomicU32 = AtomicU32::new(13);

/// The size of code and terminal text, and the height of its lines, in pixels.
pub fn code_size() -> f32 {
    TEXT.load(Ordering::Relaxed) as f32
}

pub fn code_line() -> f32 {
    (code_size() * 1.46).round()
}

/// `Quarter` in the person's own settings folder.
pub fn quarter_dir() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        var("APPDATA")?
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support")
    } else {
        var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config")))?
    };
    Some(base.join("Quarter"))
}

/// Reads the settings. Call it once, before the first window.
pub fn init(app: &str, pages: &[Page], cx: &mut App) {
    crate::start_menu::set_app(app);
    crate::look::set_ctrl_is_main(app != "Kernel");
    // Kernel makes menus and keys of its own after this, which replace these.
    #[cfg(target_os = "macos")]
    crate::titlebar::mac_menu(if app == "Wavefront" { "Wave" } else { app }, cx);
    cx.set_global(Prefs(Settings::open(quarter_dir().as_deref(), app, pages)));
    put_to_use(cx);
}

pub fn prefs(cx: &App) -> &Settings {
    &cx.global::<Prefs>().0
}

fn put_to_use(cx: &mut App) {
    // Only Kernel has this setting. Elsewhere the size stays as it starts.
    let size = prefs(cx).number("text.size");
    if size > 0 {
        TEXT.store(size as u32, Ordering::Relaxed);
    }
    let less = match prefs(cx).choice("motion") {
        "less" => true,
        "full" => false,
        _ => crate::motion::system_wants_less(),
    };
    cx.set_reduce_motion(less);
    crate::motion::set_less(less);
}

/// Changes one setting, keeps it, and tells every window.
pub fn set(key: &str, value: Value, cx: &mut App) -> Result<(), String> {
    let out = cx.global_mut::<Prefs>().0.set(key, value);
    put_to_use(cx);
    cx.refresh_windows();
    out
}

/// Looks whether another Quarter app, or the person in a text editor, changed the files.
pub fn reload(cx: &mut App) {
    let mut now = prefs(cx).clone();
    if now.reload() {
        cx.set_global(Prefs(now));
        put_to_use(cx);
        cx.refresh_windows();
    }
}

pub fn theme_for(window: &Window, cx: &App) -> Theme {
    let dark = matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
    crate::tokens::theme(mode_for(prefs(cx).choice("look"), dark))
}

/// Light or dark, from what the person chose. Nothing chosen is light, also on a computer set to dark:
/// every app starts light. A choice that was saved wins: dark stays dark, and "like this computer" follows it.
pub fn mode_for(chosen: &str, computer_dark: bool) -> Mode {
    match chosen {
        "dark" => Mode::Dark,
        "system" if computer_dark => Mode::Dark,
        _ => Mode::Light,
    }
}

/// Light to dark and back, in every Quarter app at once.
pub fn other_look(t: &Theme, cx: &mut App) {
    let to = if t.mode == Mode::Light { "dark" } else { "light" };
    let _ = set("look", json!(to), cx);
}

/// What every title bar ends with: the settings. Light or dark is a setting, not a daily action, so it is not here.
pub fn bar_buttons(t: &Theme, open: impl Fn(&mut App) + 'static, cx: &App) -> Div {
    div().flex().flex_none().items_center().gap_0p5()
        .child(crate::control(icon_button(t, "bar-settings", "settings", "Settings", false, move |_, _, cx| open(cx)), cx))
}

/// A part of a page that only the app can draw, such as the programs it found. `words` are what the person looks for.
#[derive(Clone)]
pub struct Extra {
    pub page: &'static str,
    pub title: &'static str,
    /// Words it is found by.
    pub about: &'static str,
    #[allow(clippy::type_complexity)]
    pub draw: Rc<dyn Fn(&Theme, &mut Window, &mut App) -> AnyElement>,
}

pub struct Command {
    pub id: &'static str,
    pub title: &'static str,
    /// The keys now, its own or the preset's, as "ctrl-shift-p".
    pub keys: String,
}

/// What an app gives the window.
#[derive(Clone)]
pub struct About {
    pub name: &'static str,
    pub app_id: &'static str,
    pub extras: Vec<Extra>,
    pub commands: Rc<dyn Fn(&App) -> Vec<Command>>,
    /// A button was pressed: the name of its action.
    pub act: Rc<dyn Fn(&'static str, &mut Window, &mut App)>,
}

/// What the window of every app is drawn with, as About says it.
pub fn drawn_with() -> String {
    format!("GPUI (Apache-2.0), {}, Geist Mono (OFL-1.1), Lucide icons (ISC)", quarter_shell::font::UI_CREDIT)
}

/// What Quarter is, in the words that every About box carries.
pub const ABOUT_QUARTER: &str = "Quarter is building six desktop apps that open, work on and check engineering files on your own computer: circuits, mechanical parts, flight logs, code, test data and optics.";

/// The site of Quarter, as every About box says it.
pub const SITE: &str = "quarterfi.com";

/// The two lines of About on the company, the same in every app.
pub fn company(t: &Theme) -> [Div; 2] {
    [fact(t, "Quarter", ABOUT_QUARTER), fact(t, "Website", SITE)]
}

/// One line of About: a grey name, and what it is. A long value wraps in its own column, and is never cut at the right.
pub fn fact(t: &Theme, name: &str, value: impl Into<SharedString>) -> Div {
    div().flex().gap_4().px_4().py_2()
        .child(div().flex_none().w(px(150.)).text_color(c(t.ink_2)).child(name.to_string()))
        .child(div().flex_1().min_w_0().line_height(gpui::relative(1.4)).child(value.into()))
}

/// The part of the page About that every app has: who made it, what Quarter is, its version, the app's own `facts`, and what it is drawn
/// with. `version` is the app's own `env!("CARGO_PKG_VERSION")`.
pub fn about_app(name: &'static str, version: &'static str, facts: Vec<(&'static str, String)>) -> Extra {
    let draw = move |t: &Theme, _: &mut Window, _: &mut App| {
        div()
            .child(fact(t, "Made by", "Quarter"))
            .children(company(t))
            .child(fact(t, "Version", version))
            .children(facts.iter().map(|(name, value)| fact(t, name, value.clone())))
            .child(fact(t, "Drawn with", drawn_with()))
            .into_any_element()
    };
    Extra { page: "about", title: name, about: "version about licence", draw: Rc::new(draw) }
}

struct Open(WindowHandle<SettingsWindow>);

impl Global for Open {}

thread_local! {
    /// The settings shown over each window.
    static OVER: std::cell::RefCell<std::collections::HashMap<gpui::WindowId, Shown>> = Default::default();
}

/// The settings over one window.
#[derive(Clone)]
struct Shown {
    view: Entity<SettingsWindow>,
    /// The number of this showing, so the dialog fades in each time.
    n: u64,
    /// What had the keyboard before. It gets it back: the search box goes with the dialog, and with the keyboard on
    /// nothing no shortcut of the app is heard until a press of the mouse.
    before: Option<FocusHandle>,
}

static SHOWINGS: AtomicU32 = AtomicU32::new(0);

/// The narrowest window the settings can lie over: their list of pages, and room to read a page beside it.
const OVER_AT_LEAST: f32 = 640.;

/// Opens the settings on a page, as a dialog over the window in front, or goes to that page when they are open. With
/// no window to lie over, or one too narrow to read them over, they open in a window of their own.
pub fn open(mut about: About, page: &str, cx: &mut App) {
    about.extras.extend(crate::account::extra());
    about.extras.extend(crate::timing::extra());
    #[cfg(feature = "signin")]
    about.extras.extend(crate::signin::extra());
    let page = page.to_string();
    if let Some(w) = cx.active_window().or_else(|| cx.windows().first().copied()) {
        let (about2, page2) = (about.clone(), page.clone());
        let done = w.update(cx, move |_, window, cx| {
            if window.viewport_size().width < px(OVER_AT_LEAST) {
                return false;
            }
            let id = window.window_handle().window_id();
            let there = OVER.with(|o| o.borrow().get(&id).map(|e| e.view.clone()));
            match there {
                Some(e) => e.update(cx, |s, cx| s.go(&page2, cx)),
                None => {
                    let before = window.focused(cx);
                    let view = cx.new(|cx| {
                        let mut s = SettingsWindow::new(about2, page2, window, cx);
                        s.inline = true;
                        s
                    });
                    let n = u64::from(SHOWINGS.fetch_add(1, Ordering::Relaxed));
                    OVER.with(|o| o.borrow_mut().insert(id, Shown { view, n, before }));
                }
            }
            window.refresh();
            true
        });
        if matches!(done, Ok(true)) {
            return;
        }
    }
    open_window(about, page, cx);
}

/// Takes the settings away from over this window.
pub fn close_over(window: &mut Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    let gone = OVER.with(|o| o.borrow_mut().remove(&id));
    if let Some(shown) = gone {
        if let Some(f) = &shown.before {
            window.focus(f, cx);
        }
        window.refresh();
    }
}

/// The settings over this window, if they are open: a dimmed app, and the dialog in the middle. The frame draws it.
pub fn over(t: &Theme, window: &Window) -> Option<AnyElement> {
    let Shown { view, n, .. } = OVER.with(|o| o.borrow().get(&window.window_handle().window_id()).cloned())?;
    let k = crate::tokens::tokens();
    let room = window.viewport_size();
    let (w, h) = (k.dialog_w.min(f32::from(room.width) - 48.), k.dialog_h.min(f32::from(room.height) - 48.));
    let dialog = div()
        .id("settings-dialog")
        .occlude()
        .w(px(w))
        .h(px(h))
        .rounded(px(k.radius_dialog))
        .bg(c(t.surface))
        .shadow(vec![gpui::BoxShadow { color: c(crate::tokens::colour(t, "shadow")), offset: gpui::point(px(0.), px(16.)), blur_radius: px(48.), spread_radius: px(0.), inset: false }])
        .overflow_hidden()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(view);
    let scrim = div()
        .id("settings-scrim")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(c(crate::tokens::colour(t, "scrim")))
        .occlude()
        .on_mouse_down(gpui::MouseButton::Left, |_, window, cx| close_over(window, cx))
        .child(crate::motion::dialog_in(dialog, SharedString::from(format!("settings-in-{n}"))));
    Some(crate::motion::fade_in(scrim, SharedString::from(format!("settings-scrim-{n}"))).into_any_element())
}

/// The settings in a window of their own.
fn open_window(about: About, page: String, cx: &mut App) {
    if let Some(h) = cx.try_global::<Open>().map(|o| o.0) {
        let there = h.update(cx, |s, w, cx| {
            s.go(&page, cx);
            w.activate_window();
        });
        if there.is_ok() {
            return;
        }
    }
    let bounds = Bounds::centered(cx.primary_display().map(|d| d.id()), size(px(980.), px(680.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(760.), px(480.))),
        ..crate::window_options(&crate::titlebar::tool_title("Settings", about.app_id), about.app_id)
    };
    let opening = cx.open_window(options, move |window, cx| cx.new(|cx| SettingsWindow::new(about, page, window, cx)));
    cx.spawn(async move |cx| match opening.await {
        Ok(h) => cx.update(|cx| cx.set_global(Open(h))),
        Err(e) => eprintln!("the settings window did not open: {e}"),
    })
    .detach();
}

pub struct SettingsWindow {
    about: About,
    theme: Theme,
    page: String,
    search: Entity<Input>,
    /// The box of each text setting on screen.
    boxes: Vec<(&'static str, Entity<Input>)>,
    /// The command whose new keys are waited for.
    catching: Option<&'static str>,
    problem: Option<String>,
    focus: FocusHandle,
    /// Drawn inside the app's own window, as a dialog, and not in a window of its own.
    inline: bool,
}

impl SettingsWindow {
    fn new(about: About, page: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let theme = theme_for(window, cx);
        let search = cx.new(|cx| Input::new("Search settings", theme.clone(), cx));
        cx.subscribe(&search, |s: &mut Self, i, e, cx| {
            if matches!(e, InputEvent::Escape) {
                i.update(cx, |i, cx| i.set("", cx));
                s.catching = None;
            }
            cx.notify();
        })
        .detach();
        window.focus(&search.read(cx).focus.clone(), cx);
        let follow = |s: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            s.theme = theme_for(window, cx);
            for i in s.boxes.iter().map(|b| &b.1).chain([&s.search]) {
                i.update(cx, |i, _| i.theme = s.theme.clone());
            }
            cx.notify();
        };
        cx.observe_global_in::<Prefs>(window, follow).detach();
        cx.observe_window_appearance(window, follow).detach();
        cx.observe_window_activation(window, |_, w, cx| {
            if w.is_window_active() {
                reload(cx);
            }
        })
        .detach();
        let items: Vec<Item> = prefs(cx).pages.iter().flat_map(|p| p.sections).flat_map(|s| s.items).copied().collect();
        let boxes = items
            .into_iter()
            .filter_map(|i| {
                let Control::Text { hint } = i.control else { return None };
                let b = cx.new(|cx| {
                    let mut b = Input::new(hint, theme.clone(), cx);
                    b.set(&prefs(cx).text(i.key), cx);
                    b
                });
                cx.subscribe(&b, move |s: &mut Self, b, e, cx| {
                    if matches!(e, InputEvent::Changed) {
                        let v = b.read(cx).text().to_string();
                        s.put(i.key, json!(v), cx);
                    }
                })
                .detach();
                Some((i.key, b))
            })
            .collect();
        let mut s = SettingsWindow { about, theme, page: String::new(), search, boxes, catching: None, problem: None, focus: cx.focus_handle(), inline: false };
        s.go(&page, cx);
        s
    }

    fn go(&mut self, page: &str, cx: &mut Context<Self>) {
        let all = &prefs(cx).pages;
        self.page = all.iter().find(|p| p.id == page).or(all.first()).map(|p| p.id.to_string()).unwrap_or_default();
        self.catching = None;
        self.search.update(cx, |i, cx| i.set("", cx));
        cx.notify();
    }

    fn put(&mut self, key: &str, value: Value, cx: &mut Context<Self>) {
        self.problem = set(key, value, cx).err();
        cx.notify();
    }

    fn set_key(&mut self, command: &str, keys: Option<&str>, cx: &mut Context<Self>) {
        self.problem = cx.global_mut::<Prefs>().0.set_key(command, keys).err();
        self.catching = None;
        cx.refresh_windows();
        cx.notify();
    }

    fn pressed(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let Some(command) = self.catching else { return };
        let k = &e.keystroke;
        // A key held for the others is not yet the shortcut.
        if matches!(k.key.as_str(), "shift" | "control" | "ctrl" | "alt" | "cmd" | "platform" | "function" | "") {
            return;
        }
        cx.stop_propagation();
        let m = k.modifiers;
        match k.key.as_str() {
            "escape" if !m.modified() => self.catching = None,
            "backspace" if !m.modified() => return self.set_key(command, Some(""), cx),
            // A lone letter would take that letter from everything that is typed.
            key if !m.control && !m.alt && !m.platform && !function_key(key) => self.problem = Some("Hold Ctrl, Alt or the command key with it, or use a function key.".into()),
            key => {
                let name = key_name(m.control, m.alt, m.shift, m.platform, key, self.about.name == "Kernel");
                return self.set_key(command, Some(&name), cx);
            }
        }
        cx.notify();
    }

    fn row(&self, i: &Item, cx: &Context<Self>) -> Stateful<Div> {
        let t = &self.theme;
        let key = i.key;
        let p = prefs(cx);
        let control: AnyElement = match i.control {
            Control::Switch { .. } => {
                let on = p.on(key);
                let me = cx.entity().downgrade();
                reach(t, div().id(key)).role(Role::Switch).aria_label(i.title).aria_selected(on).aria_toggled(if on { gpui::Toggled::True } else { gpui::Toggled::False })
                    .on_key_down(move |e: &KeyDownEvent, w, cx| {
                        if !e.keystroke.modifiers.modified() && matches!(e.keystroke.key.as_str(), "space" | "enter") {
                            _ = me.update(cx, |s, cx| s.put(key, json!(!on), cx));
                            w.prevent_default();
                            cx.stop_propagation();
                        }
                    })
                    .flex().flex_none().items_center().w(px(38.)).h(px(22.)).p(px(3.)).rounded_full().cursor_pointer().bg(if on { crate::brand::primary_fill(t) } else { c(t.line_strong).into() }).when(on, |d| d.justify_end())
                    .child(div().size(px(16.)).rounded_full().bg(gpui::white()).shadow_sm())
                    .on_click(cx.listener(move |s, _, _, cx| s.put(key, json!(!on), cx)))
                    .into_any_element()
            }
            Control::Choice(all) => {
                // Tab reaches each choice, Space or Enter picks it, the arrows move it, and a screen reader hears radios.
                let me = cx.entity().downgrade();
                crate::look::choice(t, key, all, p.choice(key), move |v, _, cx| _ = me.update(cx, |s, cx| s.put(key, json!(v), cx))).into_any_element()
            }
            Control::Number { least, most, unit, .. } => {
                let n = p.number(key);
                let step = |id: &'static str, label: &'static str, name: &'static str, to: i64| {
                    let can = (least..=most).contains(&to);
                    div().id(id).role(Role::Button).aria_label(label).flex().items_center().justify_center().size(px(28.)).when(can, |d| d.cursor_pointer().hover(|h| h.bg(c(t.surface_hover)))).child(icon(name, 13., c(if can { t.ink_2 } else { t.line_strong }))).when(can, |d| reach(t, d).on_click(cx.listener(move |s, _, _, cx| s.put(key, json!(to), cx))))
                };
                div().flex().flex_none().items_center().rounded_lg().bg(c(t.surface_hover)).overflow_hidden()
                    .child(step("less", "Smaller", "minus", n - 1))
                    .child(div().w(px(58.)).text_center().font_family(t.font_mono).text_size(px(crate::scale::LABEL)).child(format!("{n} {unit}")))
                    .child(step("more", "Larger", "plus", n + 1))
                    .into_any_element()
            }
            Control::Text { .. } => match self.boxes.iter().find(|b| b.0 == key) {
                Some((_, b)) => div().flex_none().w(px(280.)).h(px(30.)).px_2p5().flex().items_center().rounded_lg().bg(c(t.surface_hover)).child(b.clone()).into_any_element(),
                None => div().into_any_element(),
            },
            Control::Button { label, action } => {
                let act = self.about.act.clone();
                reach(t, button(t, key, label, None, Kind::Quiet, move |_, w, cx| act(action, w, cx))).into_any_element()
            }
        };
        let changed = p.changed(key);
        div().id(SharedString::from(format!("row {key}"))).flex().flex_none().items_center().gap_5().px_4().py_3()
            .child(
                div().flex().flex_col().flex_1().min_w_0()
                    .child(
                        div().flex().items_center().gap_2().child(div().font_weight(FontWeight::MEDIUM).child(i.title))
                            .when(i.for_all_apps(), |d| d.child(div().px_1p5().rounded(px(4.)).bg(c(t.action_soft)).text_color(c(t.action_soft_ink)).text_size(px(crate::scale::NOTE)).child("All Quarter apps")))
                            .when(changed, |d| {
                                d.child(reach(t, div().id("back")).role(Role::Button).aria_label("Back to how it started").cursor_pointer().text_size(px(crate::scale::NOTE)).text_color(c(t.link)).child("Reset").on_click(cx.listener(move |s, _, _, cx| {
                                    s.problem = cx.global_mut::<Prefs>().0.reset(key).err();
                                    put_to_use(cx);
                                    if let Some(b) = s.boxes.iter().find(|b| b.0 == key) {
                                        b.1.update(cx, |b, cx| b.set("", cx));
                                    }
                                    cx.refresh_windows();
                                    cx.notify();
                                })))
                            }),
                    )
                    .when(!i.about.is_empty(), |d| d.child(div().text_size(px(12.)).text_color(c(t.ink_3)).child(i.about))),
            )
            .child(control)
    }

    fn keys(&self, words: &str, cx: &Context<Self>) -> Vec<AnyElement> {
        let t = &self.theme;
        let own = prefs(cx).own_keys();
        let words = words.to_lowercase();
        let all = (self.about.commands)(cx);
        // The same keys on two commands: only one of them hears it.
        let twice = |k: &str| !k.is_empty() && all.iter().filter(|x| x.keys == k).count() > 1;
        all.iter()
            .filter(|x| words.split_whitespace().all(|w| format!("keys shortcut {} {} {}", x.title, x.keys, key_text(&x.keys)).to_lowercase().contains(w)))
            .map(|x| {
                let id = x.id;
                let (wait, mine) = (self.catching == Some(id), own.iter().any(|(o, _)| o == id));
                div().id(id).flex().flex_none().items_center().gap_3().h(px(36.)).px_4().hover(|h| h.bg(c(t.surface_hover)))
                    .child(div().flex_1().min_w_0().truncate().child(x.title))
                    .when(twice(&x.keys), |d| d.child(div().flex_none().text_size(px(crate::scale::NOTE)).text_color(c(t.changed_ink)).child("Used twice")))
                    .when(mine, |d| d.child(reach(t, div().id("key-back")).role(Role::Button).aria_label("Back to the preset's keys").cursor_pointer().text_size(px(crate::scale::NOTE)).text_color(c(t.link)).child("Reset").on_click(cx.listener(move |s, _, _, cx| s.set_key(id, None, cx)))))
                    .child(
                        reach(t, div().id("key")).role(Role::Button).aria_label("Set new keys").flex_none().min_w(px(92.)).px_2().h(px(24.)).flex().items_center().justify_center().rounded_md().bg(c(t.surface)).cursor_pointer().font_family(t.font_mono).text_size(px(crate::scale::NOTE)).text_color(c(if wait { t.link } else { t.ink_2 }))
                            .child(if wait { "Press the keys".to_string() } else if x.keys.is_empty() { "None".into() } else { key_text(&x.keys) })
                            .on_click(cx.listener(move |s, _, w, cx| {
                                s.catching = if s.catching == Some(id) { None } else { Some(id) };
                                s.problem = None;
                                w.focus(&s.focus, cx);
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            })
            .collect()
    }

    fn block(&self, title: &str, rows: Vec<AnyElement>) -> Div {
        let t = &self.theme;
        div().flex().flex_col().flex_none().pb_6()
            .child(div().px_1().pb_2().text_size(px(crate::scale::LABEL)).text_color(c(t.ink_3)).child(title.to_string()))
            .child(div().flex().flex_col().rounded(px(crate::tokens::tokens().radius_card - 4.)).bg(c(t.surface_sunken)).overflow_hidden().child(div().flex().flex_col().mt(px(-1.)).children(rows)))
    }

    fn extra(&self, x: &Extra, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let t = self.theme.clone();
        let inside = (x.draw)(&t, window, cx);
        self.block(x.title, vec![div().child(inside).into_any_element()])
    }
}

impl Render for SettingsWindow {
    #[allow(refining_impl_trait)]
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme.clone();
        let fill = c(crate::tokens::colour(&t, "fill"));
        let words = self.search.read(cx).text().trim().to_string();
        let pages: Vec<Page> = prefs(cx).pages.clone();
        let mut inside: Vec<AnyElement> = vec![];
        let title: SharedString;
        if words.is_empty() {
            let page = pages.iter().find(|p| p.id == self.page).copied().unwrap_or(pages[0]);
            title = page.title.into();
            if page.id == "about" {
                inside.push(div().flex().flex_none().px_1().pb_5().child(crate::brand::lockup(&t, crate::brand::ABOUT)).into_any_element());
            }
            for s in page.sections {
                let rows = s.items.iter().map(|i| self.row(i, cx).into_any_element()).collect();
                inside.push(self.block(s.title, rows).into_any_element());
            }
            if page.id == "keys" {
                let rows = self.keys("", cx);
                inside.push(self.block("Every command. Press its keys to change them. Backspace leaves it without", rows).into_any_element());
            }
            for x in self.about.extras.clone().iter().filter(|x| x.page == page.id) {
                inside.push(self.extra(x, window, cx).into_any_element());
            }
        } else {
            title = "Found".into();
            let found = prefs(cx).search(&words);
            let mut at = 0;
            while at < found.len() {
                let (p, s) = (found[at].0, found[at].1);
                let same: Vec<_> = found[at..].iter().take_while(|f| f.0.id == p.id && f.1 == s).collect();
                at += same.len();
                inside.push(self.block(&format!("{}: {s}", p.title), same.iter().map(|f| self.row(f.2, cx).into_any_element()).collect()).into_any_element());
            }
            let keys = self.keys(&words, cx);
            if !keys.is_empty() {
                inside.push(self.block("Keys", keys).into_any_element());
            }
            let low = words.to_lowercase();
            for x in self.about.extras.clone().iter().filter(|x| low.split_whitespace().all(|w| format!("{} {}", x.title, x.about).to_lowercase().contains(w))) {
                inside.push(self.extra(x, window, cx).into_any_element());
            }
            if inside.is_empty() {
                inside.push(div().p_4().text_color(c(t.ink_2)).child("No setting has these words.").into_any_element());
            }
        }
        let nav = div().flex().flex_col().flex_none().w(px(232.)).h_full().px_3().pb_3().gap_0p5()
            .child(
                div().flex().items_center().gap_2().h(px(34.)).px_3().mb_3().rounded_full().bg(c(crate::tokens::colour(&t, "pill"))).shadow(crate::look::float_shadow(&t))
                    .child(icon("search", 15., c(t.ink_3))).child(div().flex_1().min_w_0().child(self.search.clone())),
            )
            .children(pages.iter().map(|p| {
                let (id, on) = (p.id, words.is_empty() && p.id == self.page);
                reach(&t, div().id(id)).role(Role::Tab).aria_label(p.title).aria_selected(on).flex().items_center().gap_2p5().h(px(34.)).px_3().rounded_full().cursor_pointer()
                    .when(on, |d| d.bg(fill).font_weight(FontWeight::MEDIUM))
                    .when(!on, |d| d.text_color(c(t.ink_2)).hover(|h| h.bg(c(t.surface_hover))))
                    .child(icon(p.icon, 17., c(if on { t.ink } else { t.ink_2 })))
                    .child(p.title)
                    .on_click(cx.listener(move |s, _, _, cx| s.go(id, cx)))
            }))
            .child(div().flex_1())
            .child(div().id("status-build").px_3().pb_2().text_size(px(crate::scale::NOTE)).text_color(c(t.ink_3)).child(format!("{} {}", self.about.name, crate::status::build_label())))
            .children([(Scope::Suite, "Edit the shared file"), (Scope::App, "Edit this app's file")].into_iter().filter_map(|(scope, label)| {
                let file = prefs(cx).file(scope)?.to_path_buf();
                Some(reach(&t, div().id(label)).role(Role::Button).aria_label(label).flex().items_center().gap_2().h(px(26.)).px_2p5().rounded_md().cursor_pointer().text_size(px(12.)).text_color(c(t.ink_3)).hover(|h| h.bg(c(t.surface_hover)).text_color(c(t.ink))).child(icon("braces", 13., c(t.ink_3))).child(label).on_click(cx.listener(move |s, _, _, cx| {
                    s.problem = show_file(&file, cx).err();
                    cx.notify();
                })))
            }));
        let errors: Vec<Div> = prefs(cx).why_broken().into_iter().map(|w| format!("{w}, so nothing in it is used. Correct it with the buttons at the bottom left, or delete it to start again.")).chain(self.problem.clone()).map(|e| div().flex_none().mx_6().mb_3().px_3().py_2().rounded_lg().bg(c(t.removed_bg)).text_color(c(t.removed_ink)).child(e)).collect();
        if self.inline {
            let close = reach(&t, icon_button(&t, "settings-close", "x", "Close", false, |_, w, cx| close_over(w, cx)));
            return div().id("settings").role(Role::Dialog).aria_label("Settings").track_focus(&self.focus).key_context("Settings")
                .capture_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                    if s.catching.is_none() && e.keystroke.key == "escape" && s.search.read(cx).text().is_empty() {
                        close_over(w, cx);
                        cx.stop_propagation();
                        return;
                    }
                    s.pressed(e, cx)
                }))
                .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| _ = stay_within(&s.focus, e, w, cx)))
                .relative().size_full().flex().text_color(c(t.ink)).font_family(t.font_ui).text_size(px(13.))
                .child(nav.pt_5().bg(c(t.bg)))
                .child(div().flex().flex_col().flex_1().min_w_0()
                    .child(div().flex().flex_none().items_center().px_8().pt_6().pb_4().child(div().flex_1().text_size(px(crate::scale::HEAD)).font_weight(FontWeight::SEMIBOLD).child(title)).child(close))
                    .children(errors)
                    .child(div().id(SharedString::from(format!("page {} {}", self.page, words.is_empty()))).flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().px_8().pb_6().children(inside)))
                .into_any_element();
        }
        let body = div().flex().flex_1().min_h_0().child(nav).child(
            div().flex().flex_col().flex_1().min_w_0().mr_1p5().mb_1p5().rounded_xl().bg(c(t.app_bg))
                .child(div().flex_none().px_6().pt_5().pb_3().text_size(px(crate::scale::HEAD)).font_weight(FontWeight::SEMIBOLD).child(title))
                .children(errors)
                .child(div().id(SharedString::from(format!("page {} {}", self.page, words.is_empty()))).flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().px_6().pb_4().children(inside)),
        );
        let head = div().flex().flex_1().items_center().gap_2().child(icon("settings", 16., c(t.ink_3))).child(div().font_weight(FontWeight::MEDIUM).child(format!("{} settings", self.about.name))).into_any_element();
        let all = div().size_full().flex().flex_col().child(crate::title_bar(&t, window, head)).child(body);
        crate::frame(&t, window, div().id("settings").role(Role::Application).aria_label("Settings").track_focus(&self.focus).key_context("Settings").capture_key_down(cx.listener(|s, e, _, cx| s.pressed(e, cx))).on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| _ = stay_within(&s.focus, e, w, cx))).size_full().text_color(c(t.ink)).font_family(t.font_ui).text_size(px(13.)).child(all)).into_any_element()
    }
}

/// Opens a settings file in whatever the person edits JSON with. An empty one is made first, so there is something to open.
fn show_file(f: &Path, cx: &mut App) -> Result<(), String> {
    if !f.exists() {
        f.parent().map(std::fs::create_dir_all).transpose().and_then(|_| std::fs::write(f, "{}\n")).map_err(|e| e.to_string())?;
    }
    cx.open_with_system(f);
    Ok(())
}

/// "f1" to "f255". A key such as "ö" or "§" is more than one byte and no function key: cutting it after its first byte
/// ended the app, with all that was not saved (audit H16).
/// A caught shortcut as the app compares it (audit H17). Kernel binds through GPUI, where the command key is `cmd-`. The
/// other apps build a pressed key as `ctrl-alt-shift-` with the command key counted as Ctrl, so for them it is stored
/// that way; otherwise a shortcut caught with the command key on a Mac never matches and never fires.
pub fn key_name(control: bool, alt: bool, shift: bool, platform: bool, key: &str, gpui: bool) -> String {
    let parts: Vec<(bool, &str)> = if gpui {
        vec![(control, "ctrl-"), (alt, "alt-"), (shift, "shift-"), (platform, "cmd-")]
    } else {
        vec![(control || platform, "ctrl-"), (alt, "alt-"), (shift, "shift-")]
    };
    parts.into_iter().filter(|(on, _)| *on).map(|(_, n)| n).collect::<String>() + key
}

fn function_key(key: &str) -> bool {
    key.strip_prefix('f').is_some_and(|n| n.parse::<u8>().is_ok())
}

#[cfg(test)]
mod key_tests {
    use super::function_key;

    #[test]
    fn a_shortcut_caught_with_the_command_key_is_stored_as_the_app_compares_it() {
        // Entropy, Statics, Pilot, Voltage, Hub and Control count the command key as Ctrl.
        assert_eq!(super::key_name(false, false, true, true, "s", false), "ctrl-shift-s");
        assert_eq!(super::key_name(true, true, false, false, "k", false), "ctrl-alt-k");
        // Kernel binds through GPUI, where cmd is its own key.
        assert_eq!(super::key_name(false, false, true, true, "s", true), "shift-cmd-s");
        assert_eq!(super::key_name(false, false, false, false, "f5", false), "f5");
    }

    #[test]
    fn a_key_that_is_no_ascii_letter_is_no_function_key_and_ends_nothing() {
        for key in ["ö", "ä", "é", "§", "ß", "ö1", "€", "f", "s", "enter", "a1"] {
            assert!(!function_key(key), "{key}");
        }
        assert!(function_key("f1") && function_key("f12") && function_key("f24"));
    }
}

#[cfg(test)]
mod look_tests {
    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("quarter-look-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Every app starts light, even on a computer set to dark. A person who chose dark keeps dark.
    #[test]
    fn light_is_the_default_and_a_saved_choice_wins() {
        let none = dir("none");
        let s = Settings::open(Some(&none), "Voltage", &[]);
        assert_eq!(s.choice("look"), "light", "nothing saved");
        assert_eq!(mode_for(s.choice("look"), true), Mode::Light, "nothing saved, on a dark computer");
        let dark = dir("dark");
        std::fs::write(dark.join("settings.json"), r#"{"look": "dark"}"#).unwrap();
        let s = Settings::open(Some(&dark), "Voltage", &[]);
        assert_eq!(mode_for(s.choice("look"), false), Mode::Dark, "dark saved, on a light computer");
        assert_eq!(mode_for("system", true), Mode::Dark);
        assert_eq!(mode_for("system", false), Mode::Light);
        let _ = std::fs::remove_dir_all(&none);
        let _ = std::fs::remove_dir_all(&dark);
    }
}
