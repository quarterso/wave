//! The Lens page: a table of surfaces, the drawing of its rays and the main results, worked out again at every key. The
//! numbers are those of `wavefront::editor`; this file only shows them and keeps the boxes.

use std::path::{Path, PathBuf};

use gpui::{AnyElement, Context, Div, Entity, FontWeight, PathBuilder, Role, SharedString, Stateful, Subscription, canvas, div, point, prelude::*, px};
use quarter_kit::FollowsFocus;
use quarter_kit::drafts::unfiled;
use quarter_kit::input::{Input, InputEvent};
use quarter_kit::{Kind, button, c, message, scale};
use wavefront::editor::{Answer, COLUMNS, Column, Drawing, History, Ink, LIGHTS, Lens, Light};

use crate::state::{Page, Wavefront, name_of};

/// The boxes, their width in pixels.
const WIDTHS: [f32; 4] = [96., 96., 96., 80.];

struct Cell {
    input: Entity<Input>,
    _seen: Subscription,
}

/// Said when another lens takes the place of one that is in no file.
pub const LEFT: &str = "The lens before was not saved. Press Undo to get it back.";

/// The lens that is open on the page.
pub struct Bench {
    pub history: History,
    pub answer: Result<Answer, String>,
    rows: Vec<[Cell; 4]>,
    lights: Vec<Cell>,
}

impl Bench {
    #[cfg(test)]
    pub fn box_at(&self, row: usize, column: Column) -> Entity<Input> {
        self.rows[row][column as usize].input.clone()
    }

    pub fn unsaved(&self) -> bool {
        self.history.unsaved()
    }
}

fn cell(hint: &str, on: Option<(usize, Column)>, light: Option<Light>, theme: quarter_shell::theme::Theme, cx: &mut Context<Wavefront>) -> Cell {
    let input = cx.new(|cx| Input::new(hint, theme, cx));
    let seen = cx.subscribe(&input, move |s, input, e, cx| {
        if !matches!(e, InputEvent::Changed) {
            return;
        }
        let text = input.read(cx).text().to_string();
        let Some(b) = s.bench.as_mut() else { return };
        match (on, light) {
            (Some((row, column)), _) => b.history.change(Some((row * 4 + column as usize) as u64), |l| l.set_cell(row, column, &text)),
            (_, Some(which)) => b.history.change(Some(u64::MAX - which as u64), |l| l.set_light(which, &text)),
            _ => return,
        }
        b.answer = b.history.now().answer();
        cx.notify();
    });
    Cell { input, _seen: seen }
}

fn put(input: &Entity<Input>, text: &str, cx: &mut Context<Wavefront>) {
    if input.read(cx).text() != text {
        input.update(cx, |i, cx| {
            i.set(text, cx);
            i.to_end(cx);
        });
    }
}

impl Wavefront {
    /// Shows a lens on the Lens page. A lens that was open before is one step of undo back.
    pub fn show_lens(&mut self, lens: Lens, cx: &mut Context<Self>) {
        match self.bench.as_mut() {
            Some(b) => b.history.replace(lens),
            None => self.bench = Some(Bench { history: History::new(lens), answer: Err(String::new()), rows: vec![], lights: vec![] }),
        }
        self.page = Page::Lens;
        self.fill_boxes(cx);
    }

    /// The lens that was not saved last time. It is not saved now either.
    pub fn bring_back_lens(&mut self, lens: Lens, cx: &mut Context<Self>) {
        self.show_lens(lens, cx);
        if let Some(b) = self.bench.as_mut() {
            b.history.not_saved();
        }
    }

    pub fn theme_boxes(&mut self, cx: &mut Context<Self>) {
        let Some(b) = &self.bench else { return };
        for x in b.rows.iter().flatten().chain(&b.lights) {
            let t = self.theme.clone();
            x.input.update(cx, |i, _| i.theme = t);
        }
    }

    pub fn new_lens(&mut self, cx: &mut Context<Self>) {
        self.start_lens(Lens::new_design(), cx);
    }

    /// Starts with a lens that Wave has: the new one or an example. One that was not saved is a step of undo back, and that is said.
    pub fn start_lens(&mut self, lens: Lens, cx: &mut Context<Self>) {
        let unsaved = self.bench.as_ref().is_some_and(Bench::unsaved);
        self.show_lens(lens, cx);
        if unsaved {
            self.say(LEFT, true, cx);
        }
    }

    pub fn ask_lens_file(&mut self, cx: &mut Context<Self>) {
        self.ask(cx, |s, f, cx| s.open_lens(&f, cx));
    }

    pub fn open_lens(&mut self, path: &Path, cx: &mut Context<Self>) {
        match Lens::open(path) {
            Ok((lens, note)) => {
                let unsaved = self.bench.as_ref().is_some_and(Bench::unsaved);
                self.remember(path);
                self.show_lens(lens, cx);
                let before = if unsaved { format!(" {LEFT}") } else { String::new() };
                match note {
                    Some(note) => self.say(format!("{} was opened. {note}{before}", name_of(path)), true, cx),
                    None => self.say(format!("{} was opened. Save asks for a new name, so this file stays as it is.{before}", name_of(path)), true, cx),
                }
            }
            Err(e) => self.say(format!("The lens was not opened. {e}"), false, cx),
        }
    }

    /// Makes the boxes hold the lens, after a change that was not typed in them.
    fn fill_boxes(&mut self, cx: &mut Context<Self>) {
        let theme = self.theme.clone();
        let Some(mut b) = self.bench.take() else { return };
        let lens = b.history.now().clone();
        if b.lights.is_empty() {
            b.lights = LIGHTS.iter().map(|which| cell("", None, Some(*which), theme.clone(), cx)).collect();
        }
        b.rows.truncate(lens.surfaces.len());
        while b.rows.len() < lens.surfaces.len() {
            let row = b.rows.len();
            b.rows.push(COLUMNS.map(|column| cell(match column {
                Column::Radius => "inf",
                Column::Thickness => "0",
                Column::Glass => "air",
                Column::Aperture => "none",
            }, Some((row, column)), None, theme.clone(), cx)));
        }
        for (row, cells) in b.rows.iter().enumerate() {
            for (column, c) in COLUMNS.iter().zip(cells) {
                put(&c.input, lens.cell(row, *column), cx);
            }
        }
        for (which, c) in LIGHTS.iter().zip(&b.lights) {
            put(&c.input, lens.light(*which), cx);
        }
        b.answer = lens.answer();
        self.bench = Some(b);
        cx.notify();
    }

    /// A change by a button.
    pub fn change_lens(&mut self, how: impl FnOnce(&mut Lens), cx: &mut Context<Self>) {
        let Some(b) = self.bench.as_mut() else { return };
        b.history.change(None, how);
        self.fill_boxes(cx);
    }

    pub fn undo_lens(&mut self, redo: bool, cx: &mut Context<Self>) {
        let Some(b) = self.bench.as_mut() else { return };
        if redo { b.history.redo() } else { b.history.undo() }
        self.fill_boxes(cx);
    }

    pub fn focus_lens(&mut self, cx: &mut Context<Self>) {
        let Some(b) = self.bench.as_mut() else { return };
        match b.history.now().focused() {
            Ok(l) => self.change_lens(|now| *now = l, cx),
            Err(e) => self.say(format!("The image was not moved: {e}."), false, cx),
        }
    }

    /// What would be lost if the window closed now, for the question that is asked: None when nothing is. A lens that another one
    /// took the place of is lost too, as Undo goes with the window. The calc line comes back at the next start.
    pub fn close_question(&self) -> Option<String> {
        let b = self.bench.as_ref()?;
        match (b.unsaved(), b.history.left().len()) {
            (false, 0) => None,
            (true, 0) => Some("this lens".into()),
            (false, 1) => Some("the lens you had before".into()),
            (true, 1) => Some("this lens and the one you had before".into()),
            (front, n) => Some(format!("{} lenses", n + usize::from(front))),
        }
    }

    /// Save, asked while the window closes. True when nothing is left to lose. Each lens comes to the front: a save that asks for
    /// a place, or that cannot write a cell, leaves the window open. So does one that says what is not in the file, to be read.
    pub fn save_at_close(&mut self, cx: &mut Context<Self>) -> bool {
        self.page = Page::Lens;
        loop {
            if self.bench.as_ref().is_some_and(Bench::unsaved) {
                self.save_design(false, cx);
                if self.bench.as_ref().is_some_and(Bench::unsaved) || self.notice.as_ref().is_some_and(|n| !n.1) {
                    return false;
                }
            }
            if !self.bench.as_mut().is_some_and(|b| b.history.undo_to_left()) {
                return true;
            }
            self.fill_boxes(cx);
        }
    }

    /// Saves to the file that was saved before, or asks for one. A file that was opened is never written over by itself.
    pub fn save_design(&mut self, ask: bool, cx: &mut Context<Self>) {
        let Some(lens) = self.bench.as_ref().map(|b| b.history.now().clone()) else {
            return self.say("No lens is open. Press New lens or Open lens file first.", false, cx);
        };
        if let Err(e) = lens.to_zmx() {
            return self.say(format!("Not saved: {e}."), false, cx);
        }
        if let Some(path) = lens.path.clone().filter(|_| !ask) {
            return self.write_lens(path, cx);
        }
        let name = if lens.name == "New lens" { "lens.zmx".to_string() } else { format!("{}-edited.zmx", Path::new(&lens.name).file_stem().unwrap_or_default().to_string_lossy()) };
        let rx = cx.prompt_for_new_path(&quarter_kit::save::dir(lens.path.as_deref().and_then(Path::parent)), Some(&name));
        cx.spawn(async move |this, cx| match rx.await {
            Ok(Ok(Some(to))) => {
                this.update(cx, |s, cx| s.write_lens(quarter_kit::save::with_extension(to, "zmx"), cx)).ok();
            }
            Ok(Err(e)) => {
                this.update(cx, |s, cx| s.say(format!("The save dialog did not open, so nothing was saved: {e}."), false, cx)).ok();
            }
            _ => {}
        })
        .detach();
    }

    fn write_lens(&mut self, to: PathBuf, cx: &mut Context<Self>) {
        let Some(b) = self.bench.as_mut() else { return };
        let mut lens = b.history.now().clone();
        lens.name = name_of(&to);
        // Written beside the file and then moved over it, so that a full disk does not leave half a lens.
        let part = to.with_extension("zmx.part");
        let done = lens.to_zmx().and_then(|text| std::fs::write(&part, text).and_then(|()| std::fs::rename(&part, &to)).map_err(|e| e.to_string()));
        match done {
            Ok(()) => {
                b.history.saved_at(to.clone());
                // At once: the window may close now, and a lens that was saved does not come back.
                if b.history.left().is_empty() {
                    self.drafts.done(&unfiled("lens"));
                }
                let own = b.history.now().own_glasses();
                quarter_kit::save::used(&to);
                self.remember(&to);
                if own.is_empty() {
                    self.say(format!("Saved {}.", to.display()), true, cx);
                } else {
                    self.say(format!("Saved {}. The indices of {} are not in it: a .zmx file holds only the name of a glass. Keep the table with the indices.", to.display(), own.join(", ")), false, cx);
                }
            }
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                self.say(format!("{} was not written: {e}", to.display()), false, cx);
            }
        }
    }

    fn numbers(&self, answer: &Answer) -> Div {
        let t = &self.theme;
        let mm = |v: Option<f64>| v.map_or("none".to_string(), |v| format!("{v:.3} mm"));
        let mut all = vec![
            ("Focal length".to_string(), mm(answer.focal)),
            ("Back focus".to_string(), mm(answer.back)),
            ("f-number".to_string(), answer.fnumber.map_or("none".to_string(), |v| format!("f/{v:.2}"))),
            ("First surface to image".to_string(), format!("{:.3} mm", answer.track)),
        ];
        for s in &answer.spots {
            all.push((format!("Spot rms, {}", s.name), match &s.spot {
                Ok((rms, _, 0)) => format!("{rms:.1} um"),
                Ok((rms, _, stopped)) => format!("{rms:.1} um, {stopped} rays stopped"),
                Err(e) => format!("Not checked: {e}"),
            }));
        }
        if let Some(a) = answer.airy {
            all.push(("Airy radius".to_string(), format!("{a:.1} um")));
        }
        div().flex().flex_wrap().flex_none().gap_2().children(all.into_iter().enumerate().map(|(i, (name, value))| {
            div().id(SharedString::from(format!("number {i}"))).role(Role::ListItem).aria_label(SharedString::from(format!("{name}: {value}")))
                .flex().flex_col().px_3().py_2().rounded(px(10.)).bg(c(t.surface_sunken))
                .child(div().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(name))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(value))
        }))
    }

    /// The section of the lens with its rays, to scale.
    fn drawing(&self, d: &Drawing) -> Stateful<Div> {
        let t = &self.theme;
        let (ink, faint, glass) = (c(t.ink), c(t.ink_3), c(t.ink_3).opacity(0.16));
        let d = d.clone();
        div().id("lens-drawing").debug_selector(|| "lens-drawing".into()).role(Role::Image).aria_label("Section of the lens with its rays").flex_1().min_h(px(180.)).rounded(px(12.)).bg(c(t.surface))
            .child(canvas(|_, _, _| (), move |b, (), window, _| {
                let (z0, z1, y0, y1) = d.bounds();
                let (wide, high) = (f32::from(b.size.width) - 24., f32::from(b.size.height) - 24.);
                let k = (f64::from(wide) / (z1 - z0).max(1e-9)).min(f64::from(high) / (y1 - y0).max(1e-9));
                if !(k > 0. && k.is_finite()) {
                    return;
                }
                // In the middle of the room, z to the right and y up.
                let left = f32::from(b.origin.x) + 12. + (wide - ((z1 - z0) * k) as f32) / 2.;
                let top = f32::from(b.origin.y) + 12. + (high - ((y1 - y0) * k) as f32) / 2.;
                let at = |p: &(f64, f64)| point(px(left + ((p.0 - z0) * k) as f32), px(top + ((y1 - p.1) * k) as f32));
                let trace = |mut path: PathBuilder, pts: &[(f64, f64)]| {
                    let (first, rest) = pts.split_first()?;
                    path.move_to(at(first));
                    rest.iter().for_each(|p| path.line_to(at(p)));
                    path.build().ok()
                };
                for shape in &d.glass {
                    if let Some(p) = trace(PathBuilder::fill(), shape) {
                        window.paint_path(p, glass);
                    }
                }
                for (kind, pts) in &d.lines {
                    let (width, colour) = match kind {
                        Ink::Surface => (1.5, ink),
                        Ink::Axis => (1., faint),
                        Ink::Image => (2., ink),
                        Ink::Ray(field, _) => (1., quarter_kit::palette::series(*field)),
                    };
                    let mut path = PathBuilder::stroke(px(width));
                    // A ray that does not get through is dashed up to where it ends.
                    if matches!(kind, Ink::Ray(_, false)) {
                        path = path.dash_array(&[px(4.), px(3.)]);
                    }
                    if let Some(p) = trace(path, pts) {
                        window.paint_path(p, colour);
                    }
                }
            })
            .size_full())
    }

    fn table(&self, b: &Bench, cx: &Context<Self>) -> AnyElement {
        let t = &self.theme;
        let lens = b.history.now();
        let boxed = |input: &Entity<Input>, wide: f32| div().flex().flex_none().items_center().w(px(wide)).h(px(30.)).px_2().rounded(px(8.)).bg(c(quarter_kit::tokens::colour(t, "fill"))).child(input.clone());
        let head = |text: &str, wide: f32| div().flex_none().w(px(wide)).text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(text.to_string());
        let header = div().flex().flex_none().gap_2()
            .child(head("Surface", 56.))
            .children(["Radius mm", "Thickness mm", "Glass", "Aperture mm"].iter().zip(WIDTHS).map(|(n, w)| head(n, w)))
            .child(head("Stop", 56.));
        let rows = b.rows.iter().enumerate().map(|(i, cells)| {
            let is_stop = lens.stop == i;
            div().flex().flex_none().items_center().gap_2()
                .child(div().flex_none().w(px(56.)).text_color(c(t.ink_2)).child((i + 1).to_string()))
                .children(cells.iter().zip(WIDTHS).map(|(x, w)| boxed(&x.input, w)))
                .child(div().w(px(56.)).flex_none().child(button(t, SharedString::from(format!("stop {i}")), if is_stop { "Stop" } else { "Set" }, None, if is_stop { Kind::Primary } else { Kind::Quiet }, cx.listener(move |s, _, _, cx| s.change_lens(|l| l.stop = i, cx)))))
                .child(button(t, SharedString::from(format!("add {i}")), "Add after", Some("plus"), Kind::Quiet, cx.listener(move |s, _, _, cx| s.change_lens(|l| l.insert_after(i), cx))).debug_selector(move || format!("add {i}")))
                .child(button(t, SharedString::from(format!("remove {i}")), "Remove", Some("trash"), Kind::Quiet, cx.listener(move |s, _, _, cx| s.change_lens(|l| l.remove(i), cx))).debug_selector(move || format!("remove {i}")))
        });
        div().id("lens-table").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().gap_1()
            .child(header)
            .children(rows)
            .child(div().flex_none().pt_1().text_size(px(scale::LABEL)).text_color(c(t.ink_3)).child("The thickness of the last surface leads to the image. A radius is positive when its centre is to the right. Glass is empty for air, or MIRROR. An aperture is half the diameter, and one that you type stops rays."))
            .into_any_element()
    }

    pub fn lens_page(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let region = quarter_kit::dock::region(t).flex().flex_col().flex_1().min_h_0();
        let open = |kind| button(t, "lens-open", "Open lens file…", Some("folder-open"), kind, cx.listener(|s, _, _, cx| s.ask_lens_file(cx))).debug_selector(|| "lens-open".into());
        let new = |kind| button(t, "lens-new", "New lens", Some("plus"), kind, cx.listener(|s, _, _, cx| s.new_lens(cx))).debug_selector(|| "lens-new".into());
        let Some(b) = &self.bench else {
            let actions = div().flex().flex_wrap().justify_center().gap_2().child(new(Kind::Primary)).child(open(Kind::Quiet));
            return region.child(message(t, "circle-dot", "Design a lens", &["Start with a simple lens and change it, or open a Zemax .zmx file or a LENS.csv table.".into()], Some(actions.into_any_element())));
        };
        let lens = b.history.now();
        let top = div().flex().flex_none().flex_wrap().items_center().gap_2().p_3()
            .child(new(Kind::Quiet))
            .child(open(Kind::Quiet))
            .child(button(t, "lens-save", "Save", Some("save"), Kind::Primary, cx.listener(|s, _, _, cx| s.save_design(false, cx))).debug_selector(|| "lens-save".into()))
            .child(button(t, "lens-save-as", "Save as…", None, Kind::Quiet, cx.listener(|s, _, _, cx| s.save_design(true, cx))))
            .when(b.history.can_undo(), |d| d.child(button(t, "lens-undo", "Undo", Some("undo-2"), Kind::Quiet, cx.listener(|s, _, _, cx| s.undo_lens(false, cx))).debug_selector(|| "lens-undo".into())))
            .when(b.history.can_redo(), |d| d.child(button(t, "lens-redo", "Redo", Some("redo-2"), Kind::Quiet, cx.listener(|s, _, _, cx| s.undo_lens(true, cx)))))
            .child(button(t, "lens-focus", "Move image to best focus", None, Kind::Quiet, cx.listener(|s, _, _, cx| s.focus_lens(cx))).debug_selector(|| "lens-focus".into()))
            .child(div().id("lens-name").max_w(px(260.)).truncate().text_color(c(t.ink_2)).child(format!("{}{}", lens.name, if b.unsaved() { ", not saved" } else { "" })));
        let names = ["Beam diameter mm", if lens.object.is_some() { "Fields, heights mm" } else { "Fields, degrees" }, "Wavelengths nm"];
        let lights = div().flex().flex_none().flex_wrap().items_center().gap_3().px_3().pb_2().children(names.iter().zip(&b.lights).zip([80., 130., 180.]).map(|((name, x), wide)| {
            div().flex().items_center().gap_2()
                .child(div().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(name.to_string()))
                .child(div().flex().items_center().w(px(wide)).h(px(30.)).px_2().rounded(px(8.)).bg(c(quarter_kit::tokens::colour(t, "fill"))).child(x.input.clone()))
        }));
        let body = div().flex().flex_col().flex_1().min_h_0().px_3().pb_3().gap_2();
        let body = match &b.answer {
            Ok(a) => body.child(self.drawing(&a.drawing)).child(self.numbers(a)),
            // No old drawing or number stays under a cell that cannot be read.
            Err(e) => body.child(self.refusal("Not traced", e, Some("Correct the cell, or press Undo."))),
        };
        region.child(top).child(lights).child(body.child(self.table(b, cx)))
    }
}
