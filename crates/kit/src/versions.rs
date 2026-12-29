//! Versions of the project, for people who do not use Git. Every app opens the same small window from its File menu:
//! write what you did, save, and go back to any version, with one file or all of them.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{AnyElement, App, Bounds, Context, Div, Entity, FontWeight, Global, Role, SharedString, Window, WindowBounds, WindowHandle, WindowOptions, div, prelude::*, px, relative, size};
use quarter_shell::theme::Theme;
use quarter_versions::{Changes, Store, Version, difference};

use crate::FollowsFocus;
use crate::input::{Input, InputEvent};
use crate::look::{Kind, button, c, card, icon, message, small_title};
use crate::settings::theme_for;

struct Open(WindowHandle<VersionsWindow>, PathBuf);

impl Global for Open {}

/// The folder that a file's project lies in: where its versions are already, or where a project begins, or its own.
/// None for a file that lies in the person's home folder, on the desktop, or in another place that holds much more than
/// one project: a version there would take everything along, and going back would take things away.
pub fn project(file: &Path) -> Option<PathBuf> {
    project_in(file, std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).as_deref())
}

fn project_in(file: &Path, home: Option<&Path>) -> Option<PathBuf> {
    let here = if file.is_dir() { file } else { file.parent().unwrap_or(Path::new(".")) };
    let found = here.ancestors().take_while(|d| Some(*d) != home).find(|d| d.join(".quarter").join("versions").is_dir() || d.join(".git").exists()).unwrap_or(here);
    // The home folder itself, what it lies in, the usual folders in it, and the beginning of a drive.
    let common = ["Desktop", "Documents", "Docs", "Downloads", "Library", "OneDrive", "Dropbox", "Pictures", "Movies", "Music", "Videos"];
    let wide = found.parent().is_none() || home.is_some_and(|h| h.starts_with(found) || (found.parent() == Some(h) && found.file_name().and_then(|n| n.to_str()).is_some_and(|n| common.iter().any(|c| c.eq_ignore_ascii_case(n)) || n.starts_with("OneDrive") || n.starts_with('.'))));
    let shared = ["/tmp", "/private/tmp", "/var", "/usr", "/etc", "/opt", "/Users", "/home", "/Volumes", "/mnt", "C:\\Windows", "C:\\Users", "C:\\Program Files"].iter().any(|s| Path::new(s) == found);
    (!wide && !shared).then(|| found.into())
}

/// Said when there is no project around a file.
pub const ALONE: &str = "Put it into a folder of its own first. A version holds a whole folder, and this one holds much more than your project.";

/// Opens the versions of the project that a file belongs to, or says why not. What is only on the screen is not in a
/// version, so it has to be saved first.
pub fn show(file: Option<&Path>, unsaved: bool, app_id: &'static str, cx: &mut App) -> Result<(), &'static str> {
    let file = file.ok_or("Open or save something first: versions belong to the folder it is in.")?;
    if unsaved {
        return Err("Save this first. A version takes what is on the disk, and not what is only on the screen.");
    }
    open(project(file).ok_or(ALONE)?, app_id, cx);
    Ok(())
}

/// Opens the window for a project, or brings it to the front.
fn open(root: PathBuf, app_id: &'static str, cx: &mut App) {
    if let Some(h) = cx.try_global::<Open>().filter(|o| o.1 == root).map(|o| o.0)
        && h.update(cx, |s, w, cx| { s.look_again(cx); w.activate_window() }).is_ok()
    {
        return;
    }
    let bounds = Bounds::centered(None, size(px(820.), px(620.)), cx);
    let name = root.file_name().map_or_else(|| root.display().to_string(), |n| n.to_string_lossy().into_owned());
    let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), window_min_size: Some(size(px(620.), px(420.))), ..crate::window_options(&crate::titlebar::tool_title("Versions", app_id), app_id) };
    let at = root.clone();
    let opening = cx.open_window(options, move |window, cx| cx.new(|cx| VersionsWindow::new(root, name, window, cx)));
    cx.spawn(async move |cx| match opening.await {
        Ok(h) => cx.update(|cx| cx.set_global(Open(h, at))),
        Err(e) => eprintln!("the window of versions did not open: {e}"),
    })
    .detach();
}

pub struct VersionsWindow {
    focus: gpui::FocusHandle,
    root: PathBuf,
    name: String,
    theme: Theme,
    words: Entity<Input>,
    all: Vec<Version>,
    /// What was done since the last one.
    since: Option<Result<Changes, String>>,
    picked: usize,
    /// Asked once before the whole folder goes back.
    sure: bool,
    busy: bool,
    said: Option<(String, bool)>,
    /// The folder was read at least once. Until then nobody knows whether it has versions.
    looked: bool,
}

fn who() -> String {
    std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).unwrap_or_default()
}

fn ago(when: u64) -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let s = now.saturating_sub(when);
    let many = |n: u64, one: &str| if n == 1 { format!("1 {one} ago") } else { format!("{n} {one}s ago") };
    match s { 0..60 => "just now".into(), 60..3600 => many(s / 60, "minute"), 3600..86_400 => many(s / 3600, "hour"), 86_400..2_592_000 => many(s / 86_400, "day"), 2_592_000..31_536_000 => many(s / 2_592_000, "month"), _ => many(s / 31_536_000, "year") }
}

impl VersionsWindow {
    fn new(root: PathBuf, name: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let theme = theme_for(window, cx);
        let words = cx.new(|cx| Input::new("What did you do? For example: longer arms, new battery", theme.clone(), cx));
        cx.subscribe_in(&words, window, |s: &mut Self, _, e: &InputEvent, w, cx| match e {
            InputEvent::Enter { .. } => s.save(cx),
            InputEvent::Escape => w.focus(&s.focus, cx),
            _ => {}
        })
        .detach();
        cx.observe_window_activation(window, |s, w, cx| if w.is_window_active() { s.look_again(cx) }).detach();
        cx.observe_window_appearance(window, |s, w, cx| {
            s.theme = theme_for(w, cx);
            let t = s.theme.clone();
            s.words.update(cx, |i, _| i.theme = t);
            cx.notify();
        })
        .detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        crate::look::keep_focus(&focus, window, cx);
        let mut s = VersionsWindow { focus, root, name, theme, words, all: vec![], since: None, picked: 0, sure: false, busy: false, said: None, looked: false };
        s.look_again(cx);
        s
    }

    /// Reads the list and the folder again, away from the window.
    fn look_again(&mut self, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let work = cx.background_spawn(async move {
            let s = Store::new(&root);
            let all = s.all();
            let since = all.first().map(|v| s.since(v));
            (all, since)
        });
        cx.spawn(async move |this, cx| {
            let (all, since) = work.await;
            this.update(cx, |s, cx| {
                (s.all, s.since, s.looked) = (all, since, true);
                s.picked = s.picked.min(s.all.len().saturating_sub(1));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let (root, words) = (self.root.clone(), self.words.read(cx).text().to_string());
        self.busy = true;
        let work = cx.background_spawn(async move { Store::new(&root).save(&words, &who()) });
        cx.spawn(async move |this, cx| {
            let out = work.await;
            this.update(cx, |s, cx| {
                s.busy = false;
                s.said = Some(match out {
                    Ok(Some(v)) => {
                        s.words.update(cx, |i, cx| i.set("", cx));
                        s.picked = 0;
                        let left = if v.left.is_empty() { String::new() } else { format!(" {} files were left out: {}", v.left.len(), v.left[0]) };
                        (format!("Saved: {} files.{left}", v.files.len()), v.left.is_empty())
                    }
                    Ok(None) => ("Nothing changed since the last version, so there is nothing to save.".into(), true),
                    Err(e) => (format!("It was not saved. {e}."), false),
                });
                s.look_again(cx);
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn back(&mut self, only: Option<Vec<String>>, cx: &mut Context<Self>) {
        let Some(v) = self.all.get(self.picked).cloned().filter(|_| !self.busy) else { return };
        if only.is_none() && !self.sure {
            self.sure = true;
            return cx.notify();
        }
        (self.busy, self.sure) = (true, false);
        let root = self.root.clone();
        let one = only.as_ref().and_then(|o| o.first().cloned());
        let work = cx.background_spawn(async move { Store::new(&root).back(&v, only.as_deref(), &who()) });
        cx.spawn(async move |this, cx| {
            let out = work.await;
            this.update(cx, |s, cx| {
                s.busy = false;
                s.said = Some(match out {
                    Ok(w) if w.is_empty() => (format!("{} as it was. What stood there before is saved as a version of its own.", one.map_or("All files are".into(), |o| format!("{o} is"))), true),
                    Ok(w) => (format!("{} files could not be put back. The first: {}.", w.len(), w[0]), false),
                    Err(e) => (format!("Nothing was changed. {e}."), false),
                });
                s.picked = 0;
                s.look_again(cx);
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// What a version changed against the one before it.
    fn changes(&self, i: usize) -> Changes {
        self.all.get(i + 1).map_or_else(Changes::default, |o| difference(&o.files, &self.all[i].files))
    }

    fn page(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let rows = self.all.iter().enumerate().map(|(i, v)| {
            let on = i == self.picked;
            let what = if i + 1 == self.all.len() { format!("{} files", v.files.len()) } else { self.changes(i).text() };
            crate::look::reach(t, div().id(("version", i))).role(Role::ListItem).aria_label(SharedString::from(v.words.clone())).aria_selected(on).flex().flex_none().items_start().gap_2().px_2().py_1p5().mx_1().rounded_lg().cursor_pointer().when(on, |d| d.bg(c(t.surface_selected))).when(!on, |d| d.hover(|h| h.bg(c(t.surface_hover))))
                .child(div().pt_0p5().child(icon(if v.by_itself { "undo-2" } else { "checkpoint" }, 14., c(if v.by_itself { t.ink_3 } else { t.action }))))
                .child(div().flex_1().min_w_0().child(div().truncate().when(!v.by_itself, |d| d.font_weight(FontWeight::MEDIUM)).child(if v.words.is_empty() { "Without words".into() } else { v.words.clone() })).child(div().truncate().text_size(px(crate::scale::NOTE)).text_color(c(t.ink_3)).child(format!("{}, {what}{}", ago(v.when), if v.who.is_empty() { String::new() } else { format!(", {}", v.who) }))))
                .on_click(cx.listener(move |s, _, _, cx| {
                    (s.picked, s.sure) = (i, false);
                    cx.notify();
                }))
        });
        let mut right: Vec<AnyElement> = vec![];
        if let Some(v) = self.all.get(self.picked) {
            right.push(div().text_size(px(crate::scale::TITLE)).font_weight(FontWeight::SEMIBOLD).child(if v.words.is_empty() { "Without words".to_string() } else { v.words.clone() }).into_any_element());
            let here = self.picked == 0 && self.since.as_ref().is_some_and(|s| s.as_ref().is_ok_and(Changes::is_empty));
            if here {
                right.push(div().text_color(c(t.ink_2)).child("This is how the folder stands now.").into_any_element());
            } else {
                right.push(div().flex().items_center().gap_2().child(button(t, "back-all", if self.sure { "Yes, put all of it back" } else { "Put all of it back…" }, Some("undo-2"), if self.sure { Kind::Danger } else { Kind::Quiet }, cx.listener(|s, _, _, cx| s.back(None, cx)))).when(self.sure, |d| d.child(div().flex_1().text_size(px(12.)).text_color(c(t.ink_2)).line_height(relative(1.4)).child("Files that came later go away. What stands here now is saved first, so you can come back to it."))).into_any_element());
            }
            let d = self.changes(self.picked);
            let mut part = |title: &str, glyph: &'static str, ink: &'static str, files: Vec<(String, String)>| {
                if files.is_empty() {
                    return;
                }
                right.push(div().pt_2().child(small_title(t, title.to_string())).into_any_element());
                for (n, (show, path)) in files.into_iter().take(200).enumerate() {
                    right.push(div().id(SharedString::from(format!("{title} {n}"))).flex().flex_none().items_center().gap_2().h(px(27.)).px_1p5().rounded_md().hover(|h| h.bg(c(t.surface_hover))).child(icon(glyph, 12., c(ink))).child(div().flex_1().min_w_0().truncate().text_size(px(crate::scale::LABEL)).child(show))
                        .when(!path.is_empty() && !here, |d| d.child(button(t, SharedString::from(format!("one {title} {n}")), "Put back", None, Kind::Quiet, cx.listener(move |s, _, _, cx| s.back(Some(vec![path.clone()]), cx)))))
                        .into_any_element());
                }
            };
            part("Changed", "dot", t.changed_edge, d.changed.iter().map(|p| (p.clone(), p.clone())).collect());
            part("Added", "plus", t.added_edge, d.added.iter().map(|p| (p.clone(), p.clone())).collect());
            part("Moved", "arrow-right", t.action, d.moved.iter().map(|(a, b)| (format!("{a} to {b}"), b.clone())).collect());
            part("Taken away", "minus", t.removed_edge, d.removed.iter().map(|p| (p.clone(), String::new())).collect());
            part("Left out", "alert", t.ink_3, v.left.iter().map(|p| (p.clone(), String::new())).collect());
            if self.picked + 1 == self.all.len() {
                part("All files of the first version", "file", t.ink_3, v.files.keys().map(|p| (p.clone(), p.clone())).collect());
            }
        }
        let now = match &self.since {
            Some(Ok(d)) if !d.is_empty() => format!("Since the last version: {}", d.text()),
            Some(Ok(_)) => "Nothing changed since the last version".into(),
            Some(Err(e)) => format!("The folder could not be read: {e}"),
            None => "Save the first version, and you can always come back to it".into(),
        };
        let top = card(t).flex().flex_col().flex_none().gap_2().p_3()
            .child(div().flex().items_center().gap_2()
                .child(div().flex().flex_1().min_w_0().items_center().h(px(34.)).px_2p5().rounded_md().bg(c(t.surface_hover)).child(div().flex_1().min_w_0().child(self.words.clone())))
                .child(button(t, "save-version", if self.busy { "Working…" } else { "Save a version" }, Some("save"), Kind::Primary, cx.listener(|s, _, _, cx| s.save(cx)))))
            .child(div().text_size(px(12.)).text_color(c(t.ink_3)).child(now))
            .children(self.said.as_ref().map(|(s, good)| div().flex().items_start().gap_2().p_2().rounded_md().bg(c(if *good { t.added_bg } else { t.removed_bg })).text_color(c(if *good { t.added_ink } else { t.removed_ink })).text_size(px(crate::scale::LABEL)).child(icon(if *good { "check" } else { "alert" }, 14., c(if *good { t.added_ink } else { t.removed_ink }))).child(div().flex_1().line_height(relative(1.4)).child(s.clone()))));
        let below = if !self.looked {
            card(t).flex().flex_1().min_h_0().child(message(t, "checkpoint", "Reading the versions…", &[], None))
        } else if self.all.is_empty() {
            card(t).flex().flex_1().min_h_0().child(message(t, "checkpoint", "No versions yet", &["Say what you did, and save. Nothing leaves this computer: versions stand in the folder itself, under \".quarter\".".into()], None))
        } else {
            div().flex().flex_1().min_h_0().gap_1p5()
                .child(card(t).flex_none().w(relative(0.42)).min_h_0().child(div().id("versions").flex().flex_col().size_full().overflow_y_scroll().follows_focus().py_1().children(rows)))
                .child(card(t).flex_1().min_w_0().min_h_0().child(div().id("version").flex().flex_col().size_full().overflow_y_scroll().follows_focus().p_4().gap_1().children(right)))
        };
        div().flex().flex_col().flex_1().min_h_0().gap_1p5().px_1p5().pb_1p5().child(top).child(below)
    }
}

impl Render for VersionsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme.clone();
        let bar = div().flex().flex_1().min_w_0().items_center().gap_2().px_2().child(icon("checkpoint", 15., c(t.action))).child(div().font_weight(FontWeight::SEMIBOLD).child(format!("Versions of {}", self.name))).child(div().flex_1().min_w_0().truncate().text_size(px(12.)).text_color(c(t.ink_3)).child(self.root.display().to_string())).into_any_element();
        let inside = div().size_full().flex().flex_col().child(crate::title_bar(&t, window, bar)).child(self.page(cx));
        crate::frame(&t, window, div().id("versions-window").role(Role::Application).aria_label("Versions").track_focus(&self.focus).key_context("Versions").on_key_down(cx.listener(|s, e: &gpui::KeyDownEvent, w, cx| {
            if crate::look::tab_moves(e, w, cx) {
                return;
            }
            let k = &e.keystroke;
            match k.key.as_str() {
                // Out of the question or the text first, as in every window.
                "escape" => {
                    s.sure = false;
                    w.focus(&s.focus, cx);
                    cx.notify();
                }
                "s" if crate::hands::main_key(k) && !k.modifiers.shift => s.save(cx),
                "w" if crate::hands::main_key(k) && !k.modifiers.shift => crate::titlebar::close(w, cx),
                _ => return,
            }
            cx.stop_propagation();
        })).size_full().text_color(c(t.ink)).font_family(t.font_ui).text_size(px(13.)).child(inside))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_never_takes_the_home_folder() {
        let h = std::env::temp_dir().join(format!("quarter-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        for d in ["Documents/quad/frame", "Desktop", "code/app/.git", "code/app/src", "loose", ".ssh"] {
            std::fs::create_dir_all(h.join(d)).unwrap();
        }
        let of = |f: &str| project_in(&h.join(f), Some(&h));
        for f in ["amp.asc", "Desktop/amp.asc", "Documents/amp.asc", ".ssh/config"] {
            std::fs::write(h.join(f), "x").unwrap();
            assert_eq!(of(f), None, "{f}");
        }
        assert_eq!(project_in(&h, Some(&h)), None);
        assert_eq!(project_in(Path::new("/"), Some(&h)), None);
        assert_eq!(of("Documents/quad/a.asc"), Some(h.join("Documents/quad")));
        assert_eq!(of("code/app/src/main.rs"), Some(h.join("code/app")));
        assert_eq!(of("loose/a.part"), Some(h.join("loose")));
        // Where versions are already, they go on, also from a folder further in.
        std::fs::create_dir_all(h.join("Documents/quad/.quarter/versions")).unwrap();
        assert_eq!(of("Documents/quad/frame/arm.part"), Some(h.join("Documents/quad")));
        std::fs::remove_dir_all(h).unwrap();
    }
}
