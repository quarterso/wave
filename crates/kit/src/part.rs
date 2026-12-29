//! The page of a part: the part itself, and beside it what it measures and weighs. With an older version it shows what
//! was added and what is gone, on the part and in numbers. The same page in every app.

use std::sync::Arc;

use gpui::{AnyElement, Context, Div, Entity, FontWeight, Role, SharedString, Window, div, prelude::*, px};
use quarter_shell::theme::Theme;
use quarter_solid::compare::{cm3, mm};
use quarter_solid::measure::Whole;
use crate::FollowsFocus;
use crate::input::Input;
use quarter_solid::{Difference, Layer, MATERIALS, Shape, Size, compare, holes, read};

use crate::alive::busy_mark;
use crate::look::{c, icon, message, small_title};
use crate::solid::{SolidView, area};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Show {
    Both,
    Before,
    After,
}

struct Ready {
    shape: Arc<Shape>,
    whole: Whole,
    holes: Vec<(f64, f64, usize)>,
    older: Option<(Arc<Shape>, Difference)>,
}

enum State {
    Reading,
    Failed(String),
    Ready(Box<Ready>),
}

pub struct PartPage {
    pub theme: Theme,
    app: &'static str,
    state: State,
    pub view: Entity<SolidView>,
    show: Show,
    material: usize,
    /// The density that the person typed. It goes before the list.
    own: Entity<Input>,
    choosing: bool,
    hidden: Vec<usize>,
    /// How far an assembly is taken apart, from 0 to 1.
    apart: bool,
    ticket: u64,
    /// Only the part, for a place that says the rest itself.
    pub bare: bool,
    /// An assembly has its mass in a panel beside the page, with the densities the person gave: the page and its list of
    /// parts then tell no mass of their own with a density that nobody gave. A single part keeps the mass of the page.
    pub mass_beside: bool,
}

impl PartPage {
    pub fn new(theme: Theme, app: &'static str, cx: &mut Context<Self>) -> PartPage {
        let view = cx.new(|_| SolidView::new(theme.clone(), vec![]));
        let own = cx.new(|cx| Input::new("Other density, g/cm³", theme.clone(), cx));
        cx.subscribe(&own, |_, _, _, cx| cx.notify()).detach();
        PartPage { theme, app, state: State::Reading, view, show: Show::Both, material: 0, own, choosing: false, hidden: vec![], apart: false, ticket: 0, bare: false, mass_beside: false }
    }

    /// Reads a part, and the version before it when there is one. Reading a large one takes a while, so the window goes on.
    pub fn load(&mut self, name: String, files: impl FnOnce() -> Result<(Vec<u8>, Option<Vec<u8>>), String> + Send + 'static, cx: &mut Context<Self>) {
        self.load_by(name, files, read, cx);
    }

    /// Whether the files are still being read.
    pub fn reading(&self) -> bool {
        matches!(self.state, State::Reading)
    }

    /// [`PartPage::load`] with a reader of the caller's own, for one that takes more from the same reading of the file.
    /// It reads the newer file first, then the older one.
    pub fn load_by(&mut self, name: String, files: impl FnOnce() -> Result<(Vec<u8>, Option<Vec<u8>>), String> + Send + 'static, read: impl Fn(&str, &[u8]) -> Result<quarter_solid::Model, String> + Send + 'static, cx: &mut Context<Self>) {
        self.ticket += 1;
        let ticket = self.ticket;
        let work = cx.background_executor().spawn(async move {
            let (now, before) = files()?;
            let shape = Arc::new(Shape::new(read(&name, &now)?));
            let older = before.and_then(|b| read(&name, &b).ok()).map(|m| {
                let old = Arc::new(Shape::new(m));
                let d = compare(&old, &shape);
                (old, d)
            });
            Ok(Ready { whole: Whole::of(&shape), holes: holes(&shape), shape, older })
        });
        cx.spawn(async move |this, cx| {
            let out: Result<Ready, String> = work.await;
            this.update(cx, |s, cx| {
                if s.ticket != ticket {
                    return;
                }
                let again = matches!(s.state, State::Ready(_));
                s.state = match out {
                    Ok(r) => State::Ready(Box::new(r)),
                    Err(e) => State::Failed(e),
                };
                s.put(!again, cx);
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Light or dark.
    pub fn dress(&mut self, t: Theme, cx: &mut Context<Self>) {
        self.theme = t.clone();
        self.view.update(cx, |v, _| v.theme = t);
        self.put(false, cx);
    }

    pub fn difference(&self) -> Option<&Difference> {
        match &self.state {
            State::Ready(r) => r.older.as_ref().map(|o| &o.1),
            _ => None,
        }
    }

    fn put(&mut self, first: bool, cx: &mut Context<Self>) {
        let State::Ready(r) = &self.state else { return cx.notify() };
        let t = &self.theme;
        let rgb = |h: &str| { let x = c(h).to_rgb(); [x.r, x.g, x.b].map(|x| (x * 255.) as u8) };
        let dark = t.mode == quarter_shell::theme::Mode::Dark;
        let plain = if dark { [142, 158, 184] } else { [176, 190, 212] };
        let layers = match (&r.older, self.show) {
            (Some((old, d)), Show::Both) => {
                let mut gone = Layer::of(d.old.clone());
                (gone.ghost, gone.only, gone.tint, gone.whole) = (true, Some(2), Arc::new(d.gone.iter().map(|x| x * 2).collect()), Some((old.clone(), d.old_from.clone())));
                let mut new = Layer::of(d.new.clone());
                (new.tint, new.whole) = (d.added.clone(), Some((r.shape.clone(), d.new_from.clone())));
                vec![new, gone]
            }
            (Some((old, _)), Show::Before) => vec![Layer::of(old.clone())],
            _ => self.bodies(&r.shape),
        };
        let inks = vec![plain, if dark { [82, 190, 124] } else { [84, 178, 112] }, rgb(if dark { "#e0685c" } else { "#d8584c" })];
        self.view.update(cx, |v, cx| {
            v.inks = inks;
            v.show(layers, cx);
            if first {
                v.look_from(-35., 28., cx);
            }
        });
        cx.notify();
    }

    /// Each body on its own when some are hidden or the part is taken apart, else all of it in one.
    fn bodies(&self, s: &Arc<Shape>) -> Vec<Layer> {
        let n = s.model.bodies.len();
        if n < 2 || self.hidden.is_empty() && !self.apart {
            return vec![Layer::of(s.clone())];
        }
        let mid = quarter_solid::vec::mix(s.low, s.high, 0.5);
        (0..n).filter(|i| !self.hidden.contains(i)).map(|i| {
            let b = &s.model.bodies[i];
            let (from, to) = b.faces.clone().flat_map(|f| s.model.corners(f)).fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|k| lo[k].min(p[k])), [0, 1, 2].map(|k| hi[k].max(p[k]))));
            let mut l = Layer::of(s.clone());
            // All share one shape, and each shows its own faces.
            l.tint = Arc::new((0..s.model.faces.len()).map(|f| if b.faces.contains(&f) { 0 } else { 9 }).collect());
            l.only = Some(0);
            if self.apart {
                l.shift = quarter_solid::vec::mul(quarter_solid::vec::sub(quarter_solid::vec::mix(from, to, 0.5), mid), 0.8);
            }
            l
        }).collect()
    }

    /// The bodies by name, so twenty bolts are one line.
    fn kinds(&self, m: &quarter_solid::Model) -> Vec<(String, Vec<usize>)> {
        let mut out: Vec<(String, Vec<usize>)> = vec![];
        let mut at = std::collections::HashMap::new();
        for (i, b) in m.bodies.iter().enumerate() {
            let name = if b.name.is_empty() { format!("Part {}", i + 1) } else { b.name.clone() };
            // Two parts of one name and another size are two kinds.
            let k = *at.entry((name.clone(), b.faces.len())).or_insert_with(|| {
                out.push((name, vec![]));
                out.len() - 1
            });
            out[k].1.push(i);
        }
        out
    }

    fn side(&self, r: &Ready, cx: &Context<Self>) -> AnyElement {
        let t = &self.theme;
        let line = |a: &str, b: String| {
            div().flex().items_start().gap_2().py(px(2.)).text_size(px(crate::scale::LABEL)).child(div().flex_none().w(px(96.)).text_color(c(t.ink_3)).child(a.to_string())).child(div().flex_1().min_w_0().font_weight(FontWeight::MEDIUM).child(b))
        };
        let part = |title: &str| div().flex().flex_col().flex_none().px_3().py_2p5().child(div().pb_1().child(small_title(t, title.to_string())));
        let sides = r.shape.sides();
        let typed = self.own.read(cx).text().trim().to_string();
        // Nothing is as light as 0.01 or as heavy as 25. A comma is left to the person: 1,24 may mean either.
        let own = typed.parse::<f64>().ok().filter(|v| (0.01..=25.).contains(v));
        let (name, density, source) = if typed.is_empty() { MATERIALS[self.material] } else { ("Entered density", own.unwrap_or(f64::NAN), "") };
        let grams = |v: f64| { let g = v / 1000. * density; if !g.is_finite() { "invalid density: enter a number from 0.01 to 25, with a decimal point".into() } else if g < 1000. { format!("{g:.1} g") } else { format!("{:.2} kg", g / 1000.) } };
        let model = &r.shape.model;
        div().id("part-side").flex().flex_col().flex_none().w(px(286.)).min_h_0().overflow_y_scroll().follows_focus().bg(c(t.surface))
            .when_some(r.older.as_ref(), |d, (_, x)| {
                let mode = |id: &'static str, m: Show| {
                    let on = self.show == m;
                    crate::look::reach(t, div().id(id)).role(Role::Tab).aria_label(id).aria_selected(on).flex_1().flex().justify_center().items_center().h(px(26.)).rounded_md().cursor_pointer().child(id).when(on, |d| d.bg(c(t.surface_selected)).text_color(c(t.action_soft_ink)).font_weight(FontWeight::MEDIUM)).when(!on, |d| d.text_color(c(t.ink_2)).hover(|h| h.bg(c(t.surface_hover)))).on_click(cx.listener(move |s, _, _, cx| {
                        s.show = m;
                        s.put(false, cx);
                    }))
                };
                let key = |ink: gpui::Hsla, text: &str| div().flex().items_center().gap_1p5().text_size(px(12.)).text_color(c(t.ink_2)).child(div().size(px(9.)).rounded_sm().bg(ink)).child(text.to_string());
                d.child(div().flex().flex_none().gap_1().p_1p5().text_size(px(crate::scale::LABEL)).child(mode("Both", Show::Both)).child(mode("Before", Show::Before)).child(mode("After", Show::After)))
                    .child(
                        part("Changes")
                            .when(x.same(), |d| d.child(div().text_size(px(crate::scale::LABEL)).text_color(c(t.ink_2)).child("No change of the surface.")))
                            .children(x.lines.iter().map(|l| {
                                div().py(px(3.)).text_size(px(crate::scale::LABEL)).child(div().text_color(c(t.ink_3)).text_size(px(crate::scale::NOTE)).child(l.what.clone()))
                                    .child(div().flex().flex_wrap().items_center().gap_1p5().child(div().text_color(c(t.removed_ink)).child(l.before.clone())).child(icon("arrow-right", 11., c(t.ink_3))).child(div().text_color(c(t.added_ink)).font_weight(FontWeight::MEDIUM).child(l.after.clone())))
                            }))
                            .when(self.show == Show::Both && !x.same(), |d| d.child(div().pt_2().flex().gap_3().child(key(gpui::rgb(0x54b270).into(), "added")).child(key(gpui::rgb(0xd8584c).into(), "removed"))))
                            .child(div().pt_1p5().text_size(px(crate::scale::NOTE)).text_color(c(t.ink_3)).child(format!("Changes under {} are not shown.", mm(x.fine as f64)))),
                    )
            })
            .child(
                part("Dimensions")
                    .child(line("Overall", format!("{} × {} × {}", mm(sides[0] as f64).trim_end_matches(" mm"), mm(sides[1] as f64).trim_end_matches(" mm"), mm(sides[2] as f64))))
                    .child(line("Surface area", area(r.whole.area)))
                    .children(r.whole.volume.map(|v| line("Volume", cm3(v))))
                    .when(model.size == Size::Assumed, |d| d.child(div().pt_1().text_size(px(crate::scale::NOTE)).text_color(c(t.ink_3)).child("The file gives no unit. Millimeters assumed."))),
            )
            .child(match r.whole.volume {
                // The panel beside tells the mass, with densities from the file or a list. A second mass here, with a
                // material that nobody chose, would say another number for the same part.
                _ if self.mass_beside => part("Mass").child(div().text_size(px(crate::scale::LABEL)).text_color(c(t.ink_2)).child("In the mass panel beside the part, with the densities from the file or your list. No density is taken for granted.")),
                Some(v) => part("Mass, as a solid")
                    .child(
                        crate::look::reach(t, div().id("material")).debug_selector(|| "material".into()).role(Role::Button).aria_label("Material").aria_expanded(self.choosing).flex().items_center().gap_2().h(px(28.)).px_2().my_1().rounded_md().cursor_pointer().hover(|h| h.bg(c(t.surface_hover))).text_size(px(crate::scale::LABEL))
                            .child(div().flex_1().child(name)).child(div().text_color(c(t.ink_3)).child(if density.is_finite() { format!("{density} g/cm³") } else { "?".into() })).child(icon(if self.choosing { "chevron-up" } else { "chevron-down" }, 13., c(t.ink_3)))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.choosing = !s.choosing;
                                cx.notify();
                            })),
                    )
                    .when(self.choosing, |d| d.children(MATERIALS.iter().enumerate().map(|(i, (n, k, _))| {
                        crate::look::reach(t, div().id(*n)).role(Role::ListItem).aria_label(*n).flex().h(px(24.)).items_center().px_2().rounded_md().cursor_pointer().text_size(px(crate::scale::LABEL)).hover(|h| h.bg(c(t.surface_hover))).when(i == self.material, |d| d.text_color(c(t.action_soft_ink)).font_weight(FontWeight::MEDIUM)).child(div().flex_1().child(*n)).child(div().text_color(c(t.ink_3)).child(k.to_string()))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                (s.material, s.choosing) = (i, false);
                                s.own.update(cx, |o, cx| o.set("", cx));
                                cx.notify();
                            }))
                    })))
                    .child(div().flex().items_center().h(px(28.)).px_2().my_1().rounded_md().bg(c(t.field)).text_size(px(crate::scale::LABEL)).child(self.own.clone()))
                    .when(!source.is_empty(), |d| d.child(div().pb_1().text_size(px(crate::scale::NOTE)).text_color(c(t.ink_3)).child(format!("Density from: {source}."))))
                    .child(line("Mass", match r.older.as_ref().and_then(|o| Whole::of(&o.0).volume) {
                        Some(old) if (old - v).abs() > v * 1e-4 => format!("{}, was {}", grams(v), grams(old)),
                        _ => grams(v),
                    }).debug_selector(|| "part-mass".into()))
                    .when(r.whole.open > 0, |d| d.child(div().pt_1().text_size(px(12.)).text_color(c(t.changed_ink)).child(if r.whole.open == 1 { format!("1 of {} bodies is not closed. It is not included.", model.bodies.len()) } else { format!("{} of {} bodies are not closed. They are not included.", r.whole.open, model.bodies.len()) })))
                    .children(r.whole.centre.map(|p| line("Center of mass", format!("{} mm", p.map(|x| format!("{:.1}", (x * 10.).round() / 10. + 0.)).join(", "))))),
                None => part("Mass").child(div().text_size(px(crate::scale::LABEL)).text_color(c(t.ink_2)).child(format!("Not available. The surface is not closed: it has {} open edges.", r.shape.loose))),
            })
            .when(!r.holes.is_empty(), |d| d.child(part("Round holes").children(r.holes.iter().take(14).map(|(w, l, n)| line(&mm(*w), format!("{n} × {} deep", mm(*l)))))))
            .when(model.bodies.len() > 1, |d| {
                d.child(
                    part("Parts")
                        .child(
                            crate::look::reach(t, div().id("apart")).role(Role::CheckBox).aria_label("Exploded view").flex().items_center().gap_1p5().h(px(26.)).cursor_pointer().text_size(px(crate::scale::LABEL)).text_color(c(t.action_soft_ink)).child(icon("expand", 14., c(t.action))).child(if self.apart { "Collapse" } else { "Explode" }).on_click(cx.listener(|s, _, _, cx| {
                                (s.apart, s.show) = (!s.apart, Show::After);
                                s.put(false, cx);
                            })),
                        )
                        .children(self.kinds(model).into_iter().take(80).enumerate().map(|(i, (name, all))| {
                            let off = all.iter().all(|b| self.hidden.contains(b));
                            let many = all.len();
                            // Beside an assembly panel the list gives no grams: they would be of a material that nobody chose.
                            let one = Whole::of_body(&r.shape, all[0]).volume.filter(|_| !self.mass_beside).map(|v| grams(v));
                            crate::look::reach(t, div().id(("body", i))).debug_selector(move || format!("body {i}")).role(Role::CheckBox).aria_label(SharedString::from(name.clone())).flex().flex_none().items_center().gap_2().h(px(24.)).px_1().rounded_md().cursor_pointer().hover(|h| h.bg(c(t.surface_hover))).text_size(px(crate::scale::LABEL)).child(icon(if off { "eye-off" } else { "eye" }, 13., c(if off { t.ink_3 } else { t.action })))
                                .child(div().flex_1().min_w_0().truncate().when(off, |d| d.text_color(c(t.ink_3))).child(name))
                                .when(many > 1, |d| d.child(div().flex_none().text_color(c(t.ink_2)).child(format!("× {many}"))))
                                .children(one.map(|g| div().debug_selector(move || format!("body grams {i}")).flex_none().w(px(62.)).text_right().text_color(c(t.ink_3)).child(g)))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.hidden.retain(|h| !all.contains(h));
                                    if !off {
                                        s.hidden.extend(&all);
                                    }
                                    s.show = Show::After;
                                    s.put(false, cx);
                                }))
                        }))
                        .when(self.kinds(model).len() > 80, |d| d.child(div().text_size(px(12.)).text_color(c(t.ink_3)).child(format!("And {} more.", self.kinds(model).len() - 80)))),
                )
            })
            .when(model.missing > 0, |d| d.child(div().px_3().pt_2().text_size(px(12.)).text_color(c(t.changed_ink)).child(format!("{} {} of the file could not be read. Dimensions and mass may be wrong.", model.missing, if model.missing == 1 { "face" } else { "faces" }))))
            .child(div().px_3().py_2().text_size(px(crate::scale::NOTE)).text_color(c(t.ink_3)).child(format!("{} triangles", model.faces.len())))
            .into_any_element()
    }
}

impl Render for PartPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme.clone();
        let body: Div = match &self.state {
            State::Reading => div().size_full().flex().items_center().justify_center().gap_2().text_color(c(t.ink_3)).child(busy_mark(self.app, 18., c(t.action), cx)).child("Reading the part…"),
            State::Failed(e) => message(&t, "box", "This part could not be shown", &[e.clone()], None),
            State::Ready(r) => div().size_full().flex().min_h_0().child(div().flex_1().min_w_0().h_full().child(self.view.clone())).when(!self.bare, |d| d.child(self.side(r, cx))),
        };
        body.text_color(c(t.ink))
    }
}
