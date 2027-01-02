//! How Wave's window looks: the start page, the Check page and the Calc page. The Lens page is in `design`.

use gpui::{AnyElement, Context, Div, FontWeight, Render, Role, SharedString, Stateful, Window, div, prelude::*, px};
use quarter_kit::FollowsFocus;
use quarter_kit::report::As;
use quarter_kit::{Kind, button, c, icon, message, scale, small_title, status};

use wavefront::editor::Lens;

use crate::state::{CALC, COMMANDS, LAYOUT_SHAPE, MEASURED_SHAPE, Page, Row, SAMPLES, SPEC_SHAPE, Shown, Wavefront, Word, code_words, name_of, report_offered};

/// The pages after the start, on the rail: which, its id, its sign, its name.
pub const PAGES: [(Page, &str, &str, &str); 4] = [(Page::Lens, "tab-lens", "circle-dot", "Lens"), (Page::Check, "tab-check", "file-text", "Check"), (Page::Calc, "tab-calc", "equal", "Calc"), (Page::Jobs, "tab-jobs", "layers", "Jobs")];

impl Wavefront {
    fn bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme.clone();
        let (has_check, has_line) = (self.checked.as_ref().is_some_and(|k| k.report.is_some()), self.calc_shown.as_ref().is_some_and(|s| s.error.is_none()));
        quarter_kit::menu::keep(&self.menu, &t, quarter_kit::menu::menus(COMMANDS.iter().filter(|(id, _, _)| report_offered(id, self.page, has_check, has_line)).map(|(id, title, _)| (*id, *title, self.key_of(id, cx)))), cx);
        div().flex().flex_1().min_w_0().items_center().gap_1()
            .child(quarter_kit::titlebar::lead(&t, "wave", "Wave", self.menu.clone()))
            .child(div().flex_1())
            .child(div().w(px(6.)))
            .into_any_element()
    }

    /// The one rail at the left of every screen, the kit's as in every app: the start, the examples, the two pages, and
    /// Settings at the foot.
    fn rail(&self, window: &Window, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let tools = PAGES.iter().map(|(to, id, glyph, name)| {
            let to = *to;
            quarter_kit::pieces::rail_item(t, *id, glyph, *name, self.page == to, cx.listener(move |s, _, w, cx| s.go_to(to, w, cx))).into_any_element()
        }).collect();
        let (me, gear) = (cx.entity().downgrade(), cx.entity().downgrade());
        quarter_kit::pieces::app_rail(t, window, self.page == Page::Home, tools, None, move |_, _, cx| _ = me.update(cx, |s, cx| {
            s.page = Page::Home;
            cx.notify();
        }), move |_, cx| _ = gear.update(cx, |s, cx| s.settings("look", cx)))
    }

    /// The bar at the bottom: the build at the left, then which page, and at the right what the command line would exit with.
    fn status(&self) -> Div {
        let t = &self.theme;
        let page = PAGES.iter().find(|p| p.0 == self.page).map_or("Start", |p| p.3);
        let shown = match self.page {
            Page::Check => self.checked.as_ref().map(|k| &k.shown),
            Page::Calc => self.calc_shown.as_ref(),
            Page::Home | Page::Jobs | Page::Lens => None,
        };
        let code = shown.map(|s| div().id("exit-code").flex_none().child(format!("Result: {} (exit code {} on the command line)", code_words(s), s.code)).into_any_element());
        status::status_bar(t, [div().flex_none().child(page).into_any_element()], code)
    }

    pub fn tile(&self, id: SharedString, title: String, about: String, glyph: &'static str) -> Stateful<Div> {
        quarter_kit::pieces::tile_card(&self.theme, id, title, about, glyph)
    }

    fn first_page(&self, window: &Window, cx: &Context<Self>) -> Div {
        use quarter_kit::pieces::{examples_page, examples_shown, recent_by_day};
        let t = &self.theme;
        let room = (self.wide - 65. - 80.).max(280.);
        let cols = if room >= 900. { 3. } else if room >= 600. { 2. } else { 1. };
        let across = ((room - (cols - 1.) * scale::S4) / cols).floor().min(420.);
        let grid = |cards: Vec<Stateful<Div>>| div().flex().flex_wrap().gap(px(scale::S4)).children(cards.into_iter().map(|c| c.flex_none().min_w(px(0.)).max_w(px(across)).w(px(across))));
        let opener = cx.entity().downgrade();
        let recent = recent_by_day(t, &self.recent, |f| ("file-text", if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("zmx")) { "Lens file".to_string() } else if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) { "CSV file".to_string() } else { "Text file".to_string() }), move |f, _, cx| _ = opener.update(cx, |s, cx| s.open_any(&f, cx)));
        // Who has no file yet begins with the example, and who was here before with a file of their own.
        let (first, own) = if self.recent.is_empty() { (Kind::Primary, Kind::Quiet) } else { (Kind::Quiet, Kind::Primary) };
        let start = quarter_kit::pieces::welcome_with(t, "Design a lens: type its surfaces and watch the rays, focal length and spot size. Checking measured numbers against a spec is one of the tools.", [
            button(t, "start-new", "New lens", Some("plus"), first, cx.listener(|s, _, _, cx| s.new_lens(cx))).debug_selector(|| "start-new".into()).into_any_element(),
            button(t, "start-open", "Open lens file…", Some("folder-open"), own, cx.listener(|s, _, _, cx| s.ask_lens_file(cx))).debug_selector(|| "start-open".into()).into_any_element(),
            button(t, "start-doublet", "Example: doublet", Some("circle-dot"), Kind::Quiet, cx.listener(|s, _, _, cx| s.start_lens(Lens::doublet(), cx))).debug_selector(|| "start-doublet".into()).into_any_element(),
            button(t, "start-check", "Check against a spec…", Some("file-text"), Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_spec(cx))).into_any_element(),
            button(t, "start-example", "Example spec check", Some("layout-grid"), Kind::Quiet, cx.listener(|s, _, _, cx| s.sample("vr-lens", cx))).debug_selector(|| "start-example".into()).into_any_element(),
            button(t, "start-calc", "Type a calc line", Some("equal"), Kind::Quiet, cx.listener(|s, _, w, cx| s.go_to(Page::Calc, w, cx))).into_any_element(),
        ], recent);
        let checks: Vec<Stateful<Div>> = SAMPLES.iter().map(|(id, title, about, ..)| {
            let id = *id;
            self.tile(format!("check {id}").into(), title.to_string(), about.to_string(), "file-text").on_click(cx.listener(move |s, _, _, cx| s.sample(id, cx)))
        }).collect();
        let calcs: Vec<Stateful<Div>> = CALC.iter().enumerate().map(|(i, (title, about, line))| {
            let line = *line;
            self.tile(format!("calc {i}").into(), title.to_string(), about.to_string(), "equal").on_click(cx.listener(move |s, _, w, cx| s.calc_try(line, w, cx)))
        }).collect();
        let lenses = vec![
            self.tile("lens new".into(), "Single lens".to_string(), "One N-BK7 lens of 100 mm at f/5. The first lens to change.".to_string(), "circle-dot").on_click(cx.listener(|s, _, _, cx| s.new_lens(cx))),
            self.tile("lens doublet".into(), "Cemented doublet".to_string(), "Two glasses that bring the colours closer together, 100 mm.".to_string(), "circle-dot").on_click(cx.listener(|s, _, _, cx| s.start_lens(Lens::doublet(), cx))),
        ];
        let reports = div().flex().flex_wrap().gap_2()
            .child(button(t, "start-zmx", "Report of an example .zmx lens", Some("layers"), Kind::Quiet, cx.listener(|s, _, w, cx| s.zmx_example(w, cx))).debug_selector(|| "start-zmx".into()))
            .child(button(t, "start-lens", "Trace an example lens table", Some("layers"), Kind::Quiet, cx.listener(|s, _, w, cx| s.trace_example(w, cx))).debug_selector(|| "start-lens".into()))
            .child(button(t, "start-own-lens", "Save example lens tables…", Some("file-text"), Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_lens(cx))).debug_selector(|| "start-own-lens".into()));
        let examples = examples_page(t, "Open one and change it. Nothing leaves this computer.", div().flex().flex_col().gap(px(scale::S4))
            .child(small_title(t, "Design a lens"))
            .child(grid(lenses))
            .child(reports)
            .child(div().pt(px(scale::S4)).child(small_title(t, "Check a measured file against a spec")))
            .child(grid(checks))
            .child(div().pt(px(scale::S4)).child(small_title(t, "Calculate from a line")))
            .child(grid(calcs)));
        div().flex().flex_1().min_w_0().min_h_0().child(if examples_shown(window) { examples.into_any_element() } else { start.into_any_element() })
    }

    /// One line of a result. A verdict has its sign, its word and the rest of the line; a line that is no verdict is plain.
    fn row(&self, i: usize, r: &Row) -> Stateful<Div> {
        let t = &self.theme;
        let (glyph, ink, bg, word) = match r.word {
            Some(Word::Pass) => ("circle-check", t.added_ink, t.added_bg, "PASS"),
            Some(Word::Fail) => ("circle-x", t.removed_ink, t.removed_bg, "FAIL"),
            Some(Word::NotChecked) => ("alert", t.changed_ink, t.changed_bg, "Not checked"),
            None => ("dot", t.ink_3, t.surface, ""),
        };
        let rest = r.text.strip_prefix(word).unwrap_or(&r.text).trim().to_string();
        div().id(SharedString::from(format!("verdict {i}"))).role(Role::ListItem).aria_label(SharedString::from(r.text.clone()))
            .flex().flex_none().items_start().gap_3().p_3().rounded(px(12.)).bg(c(bg))
            .child(div().pt(px(1.)).child(icon(glyph, 16., c(ink))))
            .when(!word.is_empty(), |d| d.child(div().flex_none().w(px(96.)).font_weight(FontWeight::SEMIBOLD).text_color(c(ink)).child(word)))
            .child(div().flex_1().min_w_0().child(rest))
    }

    /// The reason that there is no result, in the colour of a warning, where the numbers would be, and what to do about it.
    pub fn refusal(&self, head: &str, why: &str, next: Option<&'static str>) -> Stateful<Div> {
        let t = &self.theme;
        div().id("refused").role(Role::Alert).aria_label(SharedString::from(why.to_string())).flex().items_start().gap_2().p_3().rounded(px(16.)).bg(c(t.changed_bg))
            .child(icon("alert", 16., c(t.changed_edge)))
            .child(div().flex().flex_col().flex_1().min_w_0().gap_1().child(format!("{head}: {why}")).children(next.map(|n| div().text_color(c(t.ink_2)).child(n))))
    }

    /// The buttons that save what is on the page.
    fn keep_buttons(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        div().flex().flex_none().gap_2()
            .child(button(t, "save-report", "Save report…", Some("file-text"), Kind::Primary, cx.listener(|s, _, _, cx| s.save_report(As::Page, cx))).debug_selector(|| "save-report".into()))
            .child(button(t, "save-excel", "Export to Excel…", None, Kind::Quiet, cx.listener(|s, _, _, cx| s.save_report(As::Excel, cx))))
    }

    /// What the files look like, for a person who has their own: a few lines of each.
    fn shapes(&self, cx: &Context<Self>) -> Stateful<Div> {
        let t = &self.theme;
        let one = |head: &'static str, about: &'static str, lines: &'static str| div().flex().flex_col().gap_1()
            .child(small_title(t, head))
            .child(div().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(about))
            .child(div().flex().flex_col().p(px(scale::S2)).rounded(px(12.)).bg(c(t.surface_sunken)).font_family(t.font_mono).text_size(px(scale::LABEL))
                .children(lines.lines().map(|l| div().child(l))));
        div().id("file-shapes").flex().flex_col().flex_none().gap_3().w(px(400.)).max_w_full()
            .child(one("Spec file (CSV)", "One requirement on each line. A limit is >=, <= or a range such as -2 .. 2 %. A line that starts with # is a comment.", SPEC_SHAPE))
            .child(one("Measured file (CSV)", "The column names first, then one number on each line, at the frequency and field the spec asks for. No decimal commas, no quotes, no Excel files.", MEASURED_SHAPE))
            .child(one("Layout of a table (text)", "For a table as a bench writes it, with one row for each frequency and one column for each field. Written once: what each column is, by the exact text of its heading. Every column is named.", LAYOUT_SHAPE))
            .child(div().flex().child(button(t, "save-example", "Save an example as files…", Some("file-text"), Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_example(cx)))))
    }

    fn check_page(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let file = |s: &Option<crate::state::Source>, none: &str| match s {
            Some(f) => f.path.as_ref().map_or_else(|| f.name.clone(), |p| name_of(p)),
            None => none.to_string(),
        };
        let (theme, for_layout) = (t.clone(), t.clone());
        let top = div().flex().flex_none().flex_wrap().items_center().gap_3().p_4()
            .child(button(t, "open-spec", "Open spec…", Some("folder-open"), Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_spec(cx))))
            .child(div().id("spec-name").max_w(px(260.)).truncate().text_color(c(t.ink_2)).child(file(&self.spec, "no spec yet")))
            .child(button(t, "open-measured", "Open measured file…", Some("folder-open"), Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_measured(cx))))
            .child(div().id("measured-name").max_w(px(260.)).truncate().text_color(c(t.ink_2)).child(file(&self.meas, "no measured file yet")))
            .child(button(t, "open-layout", "Open layout…", Some("folder-open"), Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_layout(cx)))
                .tooltip(move |_, cx| quarter_kit::tip("Only for a table that does not name the columns quantity and value: a text file that says what each column is", &for_layout, cx)))
            .child(div().id("layout-name").max_w(px(260.)).truncate().text_color(c(t.ink_2)).child(file(&self.layout, "no layout, only for a table")))
            // An example that is part of the program has no files until they are saved.
            .when(self.spec.as_ref().is_some_and(|s| s.path.is_none()), |d| d
                .child(div().id("made-up").text_color(c(t.ink_2)).child("Example with made-up numbers"))
                .child(button(t, "save-example-open", "Save these as files…", Some("file-text"), Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_example(cx)))))
            .when([&self.spec, &self.meas, &self.layout].into_iter().flatten().any(|s| s.path.is_some()), |d| d
                .child(button(t, "check-again", "Check again", Some("refresh-cw"), Kind::Quiet, cx.listener(|s, _, _, cx| s.check_again(cx))).debug_selector(|| "check-again".into())))
            .when(self.checked.as_ref().is_some_and(|k| k.report.is_some()), |d| d
                .child(button(t, "open-sign", "Open sign-off…", Some("folder-open"), Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_sign(cx)))
                    .tooltip(move |_, cx| quarter_kit::tip("If you have one: a text file with who prepared, checked and approved this, one on each line, such as Checked by: Ben Lee | 2026-12-18", &theme, cx)))
                .child(div().id("sign-name").max_w(px(200.)).truncate().text_color(c(t.ink_2)).child(file(&self.sign, "not signed"))));
        let Some(k) = &self.checked else {
            // One of the two may be open already: the page asks for the other one.
            let (title, line) = match (&self.spec, &self.meas) {
                (Some(_), _) => ("Now open the measured file", "The spec could be read. Open the file with the numbers that were measured, and each line of the spec gets its result."),
                (_, Some(_)) => ("Now open the spec", "The measured file is open. Open the spec (what the lens must do), and each line of it gets its result."),
                _ => ("Check a measured file against its spec", "Open the spec (what the lens must do) and the file with the numbers that were measured. Each line of the spec gets PASS, FAIL with its margin, or Not checked with the reason. Nothing is guessed between measured points."),
            };
            let open = if self.spec.is_none() {
                button(t, "next-spec", "Open spec…", Some("folder-open"), Kind::Primary, cx.listener(|s, _, _, cx| s.ask_spec(cx)))
            } else {
                button(t, "next-measured", "Open measured file…", Some("folder-open"), Kind::Primary, cx.listener(|s, _, _, cx| s.ask_measured(cx)))
            };
            let next = div().flex().flex_wrap().justify_center().gap_2().child(open.debug_selector(|| "check-next".into()))
                .when(self.spec.is_none() && self.meas.is_none(), |d| d.child(button(t, "next-example", "Try an example", Some("layout-grid"), Kind::Quiet, cx.listener(|s, _, _, cx| s.sample("vr-lens", cx)))));
            return quarter_kit::dock::region(t).flex().flex_col().flex_1().min_h_0().child(top)
                .child(div().id("check-empty").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus()
                    .child(message(t, "file-text", title, &[line.into()], Some(div().flex().flex_col().items_center().gap_4().child(next).child(self.shapes(cx)).into_any_element()))
                        .flex_none().h_auto().min_h_full()));
        };
        let body: AnyElement = match &k.shown.error {
            // The answer was of a file that is not as it was. No old answer stays.
            Some(why) if self.away => div().id("check-away").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().p_4()
                .child(self.refusal("Not checked", why, Some("Wave reads the file by itself once it is saved or back. To read it now, press Check again.")).flex_none()).into_any_element(),
            // A table without its layout: the two ways to get one.
            Some(why) if self.needs_layout() => div().id("check-layout").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().gap_3().p_4()
                .child(self.refusal("Nothing was checked", why, Some("If this file is the spec, open it with Open spec….")).flex_none())
                .child(div().flex().flex_none().flex_wrap().gap_2()
                    .child(button(t, "next-layout", "Open layout…", Some("folder-open"), Kind::Primary, cx.listener(|s, _, _, cx| s.ask_layout(cx))))
                    .child(button(t, "start-layout", "Start a layout from this table…", Some("file-text"), Kind::Quiet, cx.listener(|s, _, _, cx| s.ask_start_layout(cx)))).debug_selector(|| "layout-buttons".into()))
                .child(self.shapes(cx)).into_any_element(),
            // A file that cannot be read: the reason, and under it what the files look like.
            Some(why) => div().id("check-refused").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().gap_3().p_4().child(self.refusal("Nothing was checked", why, Some("Correct the file in a text editor and save it. Wave then checks it again.")).flex_none()).child(self.shapes(cx)).into_any_element(),
            None => self.results(&k.shown, 2, cx).into_any_element(),
        };
        quarter_kit::dock::region(t).flex().flex_col().flex_1().min_h_0().child(top).child(body)
    }

    /// The lines of a result from `skip` on, with the lines before them as the title: the command line prints the summary
    /// first, then each result.
    fn results(&self, s: &Shown, skip: usize, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let head = |i: usize| s.rows.get(i).map(|r| r.text.clone()).unwrap_or_default();
        let (title, sub) = if skip >= 2 { (head(0), head(1)) } else { (head(0), String::new()) };
        div().flex().flex_col().flex_1().min_h_0().px_4().pb_4().gap_2()
            .child(div().flex().flex_none().items_center().gap_3()
                .child(div().flex_1().min_w_0().child(div().id("headline").text_size(px(scale::TITLE)).font_weight(FontWeight::SEMIBOLD).child(title)).child(div().text_size(px(scale::LABEL)).text_color(c(t.ink_2)).child(sub)))
                .child(self.keep_buttons(cx)))
            .child(div().id("rows").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().follows_focus().gap_1().children(s.rows.iter().enumerate().skip(skip.max(1)).map(|(i, r)| self.row(i, r))))
    }

    fn calc_page(&self, cx: &Context<Self>) -> Div {
        let t = &self.theme;
        let line = div().flex().flex_none().items_center().gap_3().p_4()
            .child(div().flex_1().min_w_0().h(px(34.)).px_3().flex().items_center().rounded(px(10.)).bg(c(quarter_kit::tokens::colour(t, "fill"))).child(self.calc.clone()));
        let hint = div().px_4().pb_2().text_size(px(scale::LABEL)).text_color(c(t.ink_3)).child("First what it is (beam, train, fibre, coupling or display), then its numbers with commas between, and at the end a limit if you have one. A train is a row of lenses and spaces, with light from left to right. Lengths and angles need a unit.");
        let body: AnyElement = match &self.calc_shown {
            None => {
                let tries = CALC.iter().enumerate().map(|(i, (title, _, line))| button(t, SharedString::from(format!("try {i}")), *title, None, Kind::Quiet, cx.listener(move |s, _, w, cx| s.calc_try(line, w, cx))).debug_selector(move || format!("try {i}")));
                message(t, "equal", "Type a line, or start from one of these", &["Press one and change its numbers. The result is worked out at every key. A line that cannot be read says why, and shows no number.".into()], Some(div().flex().flex_wrap().justify_center().gap_2().children(tries).into_any_element())).into_any_element()
            }
            Some(s) => match &s.error {
                Some(why) => div().p_4().child(self.refusal("Not calculated", why, None)).into_any_element(),
                None => self.results(s, 1, cx).into_any_element(),
            },
        };
        quarter_kit::dock::region(t).flex().flex_col().flex_1().min_h_0().child(line).child(hint).child(body)
    }
}

impl Render for Wavefront {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.wide = f32::from(window.viewport_size().width);
        let t = self.theme.clone();
        let bar = self.bar(cx);
        // A toast, from the kit: good news goes by itself (state::say), a problem stays until it is closed.
        let me = cx.entity().downgrade();
        let notice = self.notice.clone().map(|(text, good)| {
            // A report that was saved is not opened for the person: a button on the sentence opens it.
            let action: Option<(&'static str, Box<dyn Fn(&mut Window, &mut gpui::App)>)> = quarter_kit::report::saved_for(&text).map(|p| ("Open", Box::new(move |_: &mut Window, cx: &mut gpui::App| cx.open_with_system(&p)) as Box<dyn Fn(&mut Window, &mut gpui::App)>));
            quarter_kit::pieces::toast(&t, SharedString::from(format!("toast {text}")), if good { "circle-check" } else { "alert" }, text, action, Some(Box::new(move |_, cx| {
                _ = me.update(cx, |s, cx| {
                    s.notice = None;
                    cx.notify();
                })
            })))
        });
        let body = match self.page {
            Page::Lens => self.lens_page(cx).into_any_element(),
            Page::Check => self.check_page(cx).into_any_element(),
            Page::Calc => self.calc_page(cx).into_any_element(),
            Page::Jobs => {
                let closed = self.behind.closed(self.jobs.read(cx).on).map(|why| div().flex_none().p_3().child(self.refusal("Closed", &why, None)));
                // A press can copy or save the result, so the files behind it are looked at right before it.
                quarter_kit::dock::region(&t).flex().flex_col().flex_1().min_h_0()
                    .capture_any_mouse_down(cx.listener(|s, _, _, cx| s.behind.look(&s.jobs, cx)))
                    .capture_key_down(cx.listener(|s, e: &gpui::KeyDownEvent, _, cx| if matches!(e.keystroke.key.as_str(), "enter" | "space") { s.behind.look(&s.jobs, cx) }))
                    .children(closed).child(self.jobs.clone()).into_any_element()
            }
            Page::Home => self.first_page(window, cx).into_any_element(),
        };
        let home = self.page == Page::Home;
        let inside = div()
            .size_full()
            .flex()
            .flex_col()
            .child(quarter_kit::title_bar(&t, window, bar))
            .child(
                // The rail sits right against the page: room between them read as a stripe.
                div().flex().flex_1().min_h_0()
                    .child(self.rail(window, cx))
                    .child(div().relative().flex().flex_1().min_w_0().min_h_0().bg(c(if home { t.bg } else { quarter_kit::tokens::colour(&t, "canvas") })).when(!home, |d| d.p(px(scale::GAP))).child(body).children(notice)),
            )
            .child(self.status());
        quarter_kit::frame(
            &t,
            window,
            div().id("wavefront").role(Role::Application).aria_label("Wave").key_context("Wavefront").track_focus(&self.focus).on_key_down(cx.listener(|s, e, w, cx| s.key(e, w, cx))).on_drop(cx.listener(|s, p: &gpui::ExternalPaths, _, cx| s.dropped(p.paths(), cx))).size_full().text_color(c(t.ink)).font_family(t.font_ui).text_size(px(scale::BODY)).child(inside),
        )
    }
}

/// The window in a real window of GPUI's test platform. The files are opened and a line is typed the way a person does it:
/// the menu command asks for a file, the dialog is answered, the box takes the text. What each test calls on the window's own
/// methods instead of a person's hands is said in its comment.
#[cfg(test)]
mod window_tests {
    use std::path::{Path, PathBuf};

    use gpui::Entity;
    use wavefront::editor::Column;

    use super::*;

    fn example(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../wavefront/example").join(name)
    }

    /// What the window draws of the result, from the accessibility tree that it offers to screen readers (a test cannot read
    /// pixels): the label of each result row, in the order of the page. A label is the line as the command line prints it.
    fn drawn(cx: &mut gpui::VisualTestContext) -> Vec<String> {
        cx.simulate_accessibility_activation();
        cx.run_until_parked();
        cx.update(|w, _| w.refresh());
        cx.run_until_parked();
        let json = cx.update(|w, _| w.debug_a11y_tree_json()).expect("an accessibility tree");
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let mut rows: Vec<(usize, String)> = v["nodes"].as_object().expect("nodes").values().filter(|n| n["aria"]["role"] == "ListItem").filter_map(|n| {
            let id = n["element_id"].as_str()?;
            let number = id.strip_prefix("Name(\"verdict ")?.trim_end_matches("\")").parse().ok()?;
            Some((number, n["aria"]["label"].as_str()?.to_string()))
        }).collect();
        rows.sort();
        rows.into_iter().map(|r| r.1).collect()
    }

    fn window(cx: &mut gpui::TestAppContext) -> (Entity<Wavefront>, &mut gpui::VisualTestContext) {
        cx.update(|cx| quarter_kit::settings::init("Wavefront", &[], cx));
        cx.add_window_view(|window, cx| Wavefront::new(vec![], window, cx))
    }

    /// The lines that `wave ARGS` prints, without the empty ones.
    fn command_line(args: &[&str]) -> (Vec<String>, u8) {
        let out = wavefront::run(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>());
        (out.stdout.lines().filter(|l| !l.trim().is_empty()).map(String::from).collect(), out.code)
    }

    /// A person opens the spec and the measured file of the VR lens, and the window says what the command line says:
    /// FAIL for the sharpness, Not checked for the distortion, PASS for the eye relief, in the order of the spec. Driven: the
    /// menu commands "file.spec" and "file.measured" and the answers to their file dialogs. Not driven: the dialogs
    /// themselves, and pixels (the words are read from the window's accessibility tree).
    #[gpui::test]
    fn opening_the_vr_lens_files_shows_fail_not_checked_and_pass_as_the_command_line_does(cx: &mut gpui::TestAppContext) {
        let (spec, meas) = (example("vr-lens-spec.csv"), example("vr-lens-measured.csv"));
        let (w, cx) = window(cx);
        for (command, file) in [("file.spec", spec.clone()), ("file.measured", meas.clone())] {
            w.update_in(cx, |w, win, cx| w.command(command, win, cx));
            assert!(cx.did_prompt_for_paths(), "{command} asks for a file");
            cx.simulate_path_prompt_response(move |_| Some(vec![file]));
            cx.run_until_parked();
        }
        let (cli, code) = command_line(&["check", &spec.to_string_lossy(), &meas.to_string_lossy()]);
        assert_eq!(code, 3, "the command line fails this pair");
        let shown = drawn(cx);
        assert_eq!(shown, cli[2..], "the rows are the command line's lines after its summary");
        assert!(shown.len() == 3 && shown[0].starts_with("FAIL ") && shown[1].starts_with("Not checked ") && shown[2].starts_with("PASS "), "{shown:#?}");
        let (head, exit, words) = w.read_with(cx, |w, _| {
            let k = w.checked.as_ref().expect("a check");
            (k.shown.rows.iter().take(2).map(|r| r.text.clone()).collect::<Vec<_>>(), k.shown.code, k.shown.rows.iter().skip(2).map(|r| r.word).collect::<Vec<_>>())
        });
        assert_eq!((head.as_slice(), exit), (&cli[..2], 3));
        // The sign and colour of each row follow its word.
        assert_eq!(words, [Some(Word::Fail), Some(Word::NotChecked), Some(Word::Pass)]);
    }

    /// The second pair of examples says PASS for a range of fields and FAIL for a point, as the command line does, and a file
    /// that is not text is refused with a sentence and leaves the earlier result where it was. Driven: the example tiles'
    /// own method `sample`, and the file command with its dialog answered with an Excel file name.
    #[gpui::test]
    fn the_relative_illumination_example_matches_the_command_line_and_an_excel_file_is_refused(cx: &mut gpui::TestAppContext) {
        let (spec, meas) = (example("ri-spec.csv"), example("ri-measured.csv"));
        let (w, cx) = window(cx);
        w.update_in(cx, |w, _, cx| w.sample("ri", cx));
        let (cli, _) = command_line(&["check", &spec.to_string_lossy(), &meas.to_string_lossy()]);
        assert_eq!(drawn(cx), cli[2..], "an example reads as the command line does");
        w.update_in(cx, |w, win, cx| w.command("file.spec", win, cx));
        cx.simulate_path_prompt_response(move |_| Some(vec![PathBuf::from("spec.xlsx")]));
        cx.run_until_parked();
        let (said, still) = w.read_with(cx, |w, _| (w.notice.clone(), w.checked.as_ref().map(|k| k.shown.rows.len())));
        assert!(said.is_some_and(|(t, good)| !good && t.contains("not read")), "the Excel file is refused with a reason");
        assert_eq!(still, Some(cli.len()), "the earlier result stays");
    }

    /// Files dropped with names that say nothing: the header puts each in its slot, a third is said, and the Jobs page stays.
    /// Driven: the method that the drop handler calls. Not driven: the drag itself.
    #[gpui::test]
    fn dropped_files_go_by_their_header_and_the_jobs_page_stays(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        let dir = std::env::temp_dir().join(format!("wavefront-ui-drop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let put = |n: &str, t: &str| {
            let p = dir.join(n);
            std::fs::write(&p, t).unwrap();
            p
        };
        let spec = "eye relief, >= 12 mm\n";
        let rows = "quantity,frequency,field,value,unit\neye relief,,,13,mm\n";
        let files = [put("inspection.csv", rows), put("requirements.csv", spec), put("third.csv", rows)];
        w.update_in(cx, |w, _, cx| w.dropped(&files, cx));
        cx.run_until_parked();
        let (s, m, said) = w.read_with(cx, |w, _| (w.spec.as_ref().map(|s| s.name.clone()), w.meas.as_ref().map(|s| s.name.clone()), w.notice.clone()));
        assert!(s.is_some_and(|s| s.ends_with("requirements.csv")) && m.is_some_and(|m| m.ends_with("inspection.csv")));
        assert!(said.is_some_and(|(t, good)| !good && t.contains("first two of the 3 files")));
        w.update_in(cx, |w, win, cx| w.command("view.jobs", win, cx));
        w.update_in(cx, |w, _, cx| w.dropped(&files[2..], cx));
        assert_eq!(w.read_with(cx, |w, _| w.page), Page::Jobs);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Of two dropped files the first cannot be read and the second can: the problem of the first stays said.
    #[gpui::test]
    fn a_file_that_opens_does_not_take_away_the_problem_of_the_other(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        let dir = std::env::temp_dir().join(format!("wavefront-ui-drop-two-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (semi, spec) = (dir.join("semi.csv"), dir.join("spec.csv"));
        std::fs::write(&semi, "quantity;value;unit\neye relief;13,5;mm\n").unwrap();
        std::fs::write(&spec, "eye relief, >= 12 mm\n").unwrap();
        w.update_in(cx, |w, _, cx| w.dropped(&[semi, spec], cx));
        let (opened, said) = w.read_with(cx, |w, _| (w.spec.is_some(), w.notice.clone()));
        assert!(opened && said.is_some_and(|(t, good)| !good && t.contains("semi.csv") && t.contains("semicolons")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Signed files are dropped again, with their sign-off: the result is signed, and the page does not say that it is not.
    /// Driven: the method that the drop handler calls.
    #[gpui::test]
    fn a_sign_off_dropped_with_its_files_is_not_said_to_be_taken_off(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        let files = ["vr-lens-spec.csv", "vr-lens-measured.csv", "signoff.txt"].map(example);
        for _ in 0..2 {
            w.update_in(cx, |w, _, cx| w.dropped(&files, cx));
        }
        let (signed, said) = w.read_with(cx, |w, _| (w.sign.is_some(), w.notice.clone()));
        assert!(signed && said.as_ref().is_some_and(|(_, good)| *good), "{said:?}");
        // A file of the same drop that does not open stays said.
        let dir = std::env::temp_dir().join(format!("wavefront-ui-signed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let semi = dir.join("semi.csv");
        std::fs::write(&semi, "quantity;value;unit\neye relief;13,5;mm\n").unwrap();
        w.update_in(cx, |w, _, cx| w.dropped(&[semi, files[1].clone(), files[2].clone()], cx));
        let said = w.read_with(cx, |w, _| w.notice.clone());
        assert!(said.as_ref().is_some_and(|(t, good)| !good && t.contains("semi.csv")), "{said:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A person types a calc line: the box takes it, and the result is worked out at every key, the words of `wave calc`.
    /// A line that cannot be read shows its reason and no row, so nothing in it can be read as a number. Driven: the box's
    /// own change of text as a screen reader makes it (the same event as a key). Not driven: single key presses.
    #[gpui::test]
    fn typing_a_calc_line_updates_the_result_and_an_unreadable_line_shows_only_its_reason(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        w.update_in(cx, |w, win, cx| w.command("view.calc", win, cx));
        let type_line = |line: &str, cx: &mut gpui::VisualTestContext| {
            let calc = w.read_with(cx, |w, _| w.calc.clone());
            calc.update(cx, |i, cx| i.set_by_automation(line, cx));
            cx.run_until_parked();
        };
        // Closed form from outside: z_R = pi w0^2 / lambda = 738.156 mm (tests/optics.rs of the engine), so 500 mm is held.
        let line = "beam, wavelength 1064 nm, waist 0.5 mm, rayleigh range >= 500 mm";
        type_line(line, cx);
        let (cli, code) = command_line(&["calc", line]);
        assert_eq!(code, 0);
        let shown = drawn(cx);
        assert_eq!(shown, cli[1..], "the rows are the command line's lines after the kind");
        assert!(shown.iter().any(|r| r.contains("738")) && shown.last().is_some_and(|r| r.starts_with("PASS ")), "{shown:#?}");
        // The same line with a limit that the beam does not meet: FAIL, and the exit code of the command line.
        let tight = "beam, wavelength 1064 nm, waist 0.5 mm, rayleigh range >= 800 mm";
        type_line(tight, cx);
        assert!(drawn(cx).last().is_some_and(|r| r.starts_with("FAIL ")));
        assert_eq!(w.read_with(cx, |w, _| w.calc_shown.as_ref().map(|s| s.code)), Some(3));
        // A line that cannot be read.
        type_line("beam, wavelength 1064 nm, waist five mm", cx);
        assert!(drawn(cx).is_empty(), "no row of a result");
        let (error, rows) = w.read_with(cx, |w, _| {
            let s = w.calc_shown.as_ref().expect("a result");
            (s.error.clone(), s.rows.len())
        });
        assert!(error.is_some_and(|e| !e.is_empty()) && rows == 0);
    }

    /// A window that was opened with a file still has the line of last time in its box. Driven: the same method that `new`
    /// calls, with a drafts folder of the test's own.
    #[gpui::test]
    fn the_line_of_last_time_is_kept_beside_an_opened_file(cx: &mut gpui::TestAppContext) {
        let drafts = std::env::temp_dir().join(format!("wavefront-ui-beside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&drafts);
        let typed = "beam, wavelength 1064 nm, waist 0.9 mm";
        quarter_kit::drafts::keep(&drafts, &quarter_kit::drafts::unfiled("calc"), typed, "").unwrap();
        let (w, cx) = window(cx);
        let back = w.update_in(cx, |w, _, cx| {
            w.sample("ri", cx);
            w.drafts.dir = Some(drafts.clone());
            w.bring_back(cx)
        });
        let (line, page) = w.read_with(cx, |w, cx| (w.calc.read(cx).text().to_string(), w.page));
        assert_eq!((back, line.as_str(), page), (true, typed, Page::Check), "the file's page stays in front");
        let _ = std::fs::remove_dir_all(&drafts);
    }

    /// An example pressed over a typed line: undo in the box gives the line back. Driven: the example's own method and the key.
    #[gpui::test]
    fn an_example_over_a_typed_line_can_be_undone(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        let typed = "beam, wavelength 1064 nm, waist 0.7 mm";
        w.update_in(cx, |w, _, cx| w.calc_set(typed, cx));
        w.update_in(cx, |w, win, cx| w.calc_try(CALC[0].2, win, cx));
        cx.run_until_parked();
        let line = |cx: &mut gpui::VisualTestContext| w.read_with(cx, |w, cx| w.calc.read(cx).text().to_string());
        assert_eq!(line(cx), CALC[0].2);
        assert!(w.read_with(cx, |w, _| w.notice.clone()).is_some_and(|(t, good)| good && t.contains("get it back")));
        cx.simulate_keystrokes("ctrl-z");
        cx.run_until_parked();
        assert_eq!(line(cx), typed);
    }

    /// A person without files gets two tables of a made-up lens to change, and the job that draws it is filled and run.
    #[gpui::test]
    fn an_example_lens_is_saved_as_tables_and_traced(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        let dir = std::env::temp_dir().join(format!("wavefront-ui-lens-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        w.update_in(cx, |w, _, cx| w.ask_lens(cx));
        let target = dir.clone();
        cx.simulate_path_prompt_response(move |_| Some(vec![target]));
        cx.run_until_parked();
        assert!(dir.join("example-lens.csv").is_file() && dir.join("example-index.csv").is_file());
        assert!(w.read_with(cx, |w, _| w.page == Page::Jobs && w.notice.as_ref().is_some_and(|n| n.1)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A person with an example open saves it as files, and the window then has those files open with the same result.
    /// Driven: the button's own method and the answer to its folder dialog. Not driven: the press on the button.
    #[gpui::test]
    fn the_open_example_is_saved_as_files_and_they_are_opened(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        w.update_in(cx, |w, _, cx| w.sample("ri", cx));
        let before = drawn(cx);
        let dir = std::env::temp_dir().join(format!("wavefront-ui-save-example-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        w.update_in(cx, |w, _, cx| w.ask_example(cx));
        assert!(cx.did_prompt_for_paths(), "it asks for a folder");
        let target = dir.clone();
        cx.simulate_path_prompt_response(move |_| Some(vec![target]));
        cx.run_until_parked();
        let (spec, meas, said) = w.read_with(cx, |w, _| (w.spec.as_ref().and_then(|s| s.path.clone()), w.meas.as_ref().and_then(|s| s.path.clone()), w.notice.clone()));
        assert_eq!((spec, meas), (Some(dir.join("ri-spec.csv")), Some(dir.join("ri-measured.csv"))));
        assert!(said.is_some_and(|(t, good)| good && t.starts_with("Saved ri-spec.csv and ri-measured.csv")));
        assert_eq!(drawn(cx), before, "the same result from the files");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The same line and the same two files give the same report the command line writes: it is saved through the kit's own
    /// dialog and not written by a second program of ours. Driven: the command "file.report" and the answer to its save
    /// dialog; the file is read back.
    #[gpui::test]
    fn the_report_is_saved_from_the_window_through_the_kits_dialog(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        w.update_in(cx, |w, _, cx| w.sample("vr-lens", cx));
        let dir = std::env::temp_dir().join(format!("wavefront-ui-report-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        w.update_in(cx, |w, win, cx| w.command("file.report", win, cx));
        assert!(cx.did_prompt_for_new_path(), "the report asks where to go");
        let to = dir.join("lens");
        let target = to.clone();
        cx.simulate_new_path_selection(move |_| Some(target));
        cx.run_until_parked();
        let page = std::fs::read_to_string(dir.join("lens.html")).expect("the page was written");
        assert!(page.contains("FAIL") && page.contains("Not checked") && page.contains("PASS"), "all three words are in the report");
        assert!(w.read_with(cx, |w, _| w.notice.clone()).is_some_and(|(t, good)| good && t.starts_with("Saved ")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A report saved over an older one does not write into it: a full disk or a quit leaves the old one whole. Driven: the
    /// command "file.report" and the answer to its save dialog.
    #[gpui::test]
    fn a_report_over_an_old_one_is_swapped_in(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        w.update_in(cx, |w, _, cx| w.sample("vr-lens", cx));
        let dir = std::env::temp_dir().join(format!("wavefront-ui-over-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (old, keep) = (dir.join("old.html"), dir.join("keep.html"));
        std::fs::write(&old, "the old report").unwrap();
        std::fs::hard_link(&old, &keep).unwrap();
        w.update_in(cx, |w, win, cx| w.command("file.report", win, cx));
        let target = old.clone();
        cx.simulate_new_path_selection(move |_| Some(target));
        cx.run_until_parked();
        assert_eq!(std::fs::read_to_string(&keep).unwrap(), "the old report");
        assert!(std::fs::read_to_string(&old).unwrap().contains("PASS"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A sign-off dropped on the window goes on the report, and takes no file's place. Driven: the method of the drop handler.
    #[gpui::test]
    fn a_dropped_sign_off_signs_the_result(cx: &mut gpui::TestAppContext) {
        let (spec, meas, sign) = (example("headset-spec.csv"), example("headset-measured.csv"), example("signoff.txt"));
        let (w, cx) = window(cx);
        let drop_on = |files: Vec<PathBuf>, cx: &mut gpui::VisualTestContext| {
            w.update_in(cx, |w, _, cx| w.dropped(&files, cx));
            cx.run_until_parked();
            w.read_with(cx, |w, _| (w.meas.as_ref().map(|s| s.name.clone()), w.notice.clone().unwrap_or_default()))
        };
        // Without a check there is nothing to sign.
        let (held, said) = drop_on(vec![sign.clone()], cx);
        assert!(held.is_none() && !said.1 && said.0.contains("Open a spec"), "{said:?}");
        // With the files of the check, in any order.
        let (held, _) = drop_on(vec![sign.clone(), spec, meas], cx);
        assert!(held.is_some_and(|m| m.ends_with("headset-measured.csv")));
        assert!(drawn(cx).iter().any(|l| l.contains("Ben Lee")));
        // And alone, on the open check.
        let (held, said) = drop_on(vec![sign], cx);
        assert!(held.is_some_and(|m| m.ends_with("headset-measured.csv")) && said.1 && said.0.contains("as the sign-off"), "{said:?}");
        assert!(drawn(cx).iter().any(|l| l.contains("Ben Lee")));
    }

    /// A person opens their own spec while an example is open: the made-up numbers go, and the page asks for the measured file.
    /// Driven: the menu command and the answer to its file dialog.
    #[gpui::test]
    fn an_examples_numbers_are_not_held_against_a_persons_own_spec(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        w.update_in(cx, |w, _, cx| w.sample("ri", cx));
        w.update_in(cx, |w, win, cx| w.command("file.spec", win, cx));
        cx.simulate_path_prompt_response(move |_| Some(vec![example("vr-lens-spec.csv")]));
        cx.run_until_parked();
        assert!(w.read_with(cx, |w, _| w.spec.is_some() && w.meas.is_none() && w.checked.is_none()));
        assert!(drawn(cx).is_empty(), "no result is left");
    }

    /// The first ten minutes, by presses on the buttons at their places: the example from the start page in one press, its report
    /// saved, its files saved, one number corrected and checked again, then a calc example. Driven beside the presses: the
    /// answers to the dialogs, the button Save these as files… by its method, and the change of the file on the disk.
    /// Not driven: the dialogs themselves and the text editor.
    #[gpui::test]
    fn a_first_run_goes_from_the_example_to_a_saved_report_and_a_corrected_file(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        let press = |what: &'static str, cx: &mut gpui::VisualTestContext| {
            cx.run_until_parked();
            let at = cx.debug_bounds(what).unwrap_or_else(|| panic!("{what} is on the page"));
            cx.simulate_click(at.center(), gpui::Modifiers::none());
            cx.run_until_parked();
        };
        let dir = std::env::temp_dir().join(format!("wavefront-ui-first-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        press("start-example", cx);
        let shown = drawn(cx);
        assert!(shown.len() == 3 && shown[0].starts_with("FAIL ") && shown[1].starts_with("Not checked ") && shown[2].starts_with("PASS "), "{shown:#?}");
        // The report, which says that the numbers are made up.
        press("save-report", cx);
        assert!(cx.did_prompt_for_new_path(), "the report asks where to go");
        let to = dir.join("first");
        cx.simulate_new_path_selection(move |_| Some(to));
        cx.run_until_parked();
        assert!(std::fs::read_to_string(dir.join("first.html")).expect("the page was written").contains("the numbers are made up"));
        // The example as files, and a better MTF in the measured one: 0.36 holds the limit of 0.35.
        w.update_in(cx, |w, _, cx| w.ask_example(cx));
        let folder = dir.clone();
        cx.simulate_path_prompt_response(move |_| Some(vec![folder]));
        cx.run_until_parked();
        let file = dir.join("vr-lens-measured.csv");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("mtf,30 lp/mm,0.7,0.31,"));
        std::fs::write(&file, text.replace("mtf,30 lp/mm,0.7,0.31,", "mtf,30 lp/mm,0.7,0.36,")).unwrap();
        press("check-again", cx);
        let shown = drawn(cx);
        assert!(shown[0].starts_with("PASS ") && shown[1].starts_with("Not checked "), "{shown:#?}");
        assert!(w.read_with(cx, |w, _| w.notice.clone()).is_some_and(|(t, good)| good && t.contains("changed file was read again")));
        // Calc: an example in one press.
        w.update_in(cx, |w, win, cx| w.command("view.calc", win, cx));
        press("try 0", cx);
        assert!(drawn(cx).last().is_some_and(|r| r.starts_with("PASS ")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Check again with a spec that was changed and a measured file that is gone: neither is taken, and the old result goes. The page
    /// names the file. (Until 26 December the old PASS stayed on the page with a message beside it.)
    #[gpui::test]
    fn check_again_takes_neither_file_when_one_cannot_be_read(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        let dir = std::env::temp_dir().join(format!("wavefront-ui-again-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (spec, meas) = (dir.join("spec.csv"), dir.join("measured.csv"));
        std::fs::write(&spec, "eye relief, >= 12 mm\n").unwrap();
        std::fs::write(&meas, "quantity,frequency,field,value,unit\neye relief,,,13,mm\n").unwrap();
        w.update_in(cx, |w, _, cx| {
            w.set_spec(&spec, cx);
            w.set_measured(&meas, cx);
        });
        assert!(drawn(cx)[0].starts_with("PASS "));
        std::fs::write(&spec, "eye relief, >= 100 mm\n").unwrap();
        std::fs::remove_file(&meas).unwrap();
        w.update_in(cx, |w, _, cx| w.check_again(cx));
        let (text, said) = w.read_with(cx, |w, _| (w.spec.as_ref().map(|s| s.text.clone()), w.notice.clone()));
        assert_eq!(text.as_deref(), Some("eye relief, >= 12 mm\n"));
        assert!(said.is_some_and(|(t, good)| !good && t.contains("nothing was checked again")));
        assert!(drawn(cx).is_empty() && !w.read_with(cx, |w, _| w.checked.as_ref().is_some_and(|k| k.report.is_some())));
        assert_eq!(reason(&w, cx).as_deref(), Some("measured.csv is no longer there."));
        let _ = std::fs::remove_dir_all(&dir);
    }

    const ROWS: &str = "quantity,frequency,field,value,unit\neye relief,,,13,mm\n";

    /// Why the page has no result.
    fn reason(w: &Entity<Wavefront>, cx: &mut gpui::VisualTestContext) -> Option<String> {
        w.read_with(cx, |w, _| w.checked.as_ref().and_then(|k| k.shown.error.clone()))
    }

    fn said(w: &Entity<Wavefront>, cx: &mut gpui::VisualTestContext) -> (String, bool) {
        w.read_with(cx, |w, _| w.notice.clone()).unwrap_or_default()
    }

    /// The next look of the clock.
    fn tick(cx: &mut gpui::VisualTestContext) {
        cx.executor().advance_clock(quarter_kit::inputs::EVERY);
        cx.run_until_parked();
    }

    /// The spec and the measured file of a person, open in a window, with a PASS: 13 mm against at least 12 mm. The folder is the
    /// third.
    fn own_files<'a>(name: &str, cx: &'a mut gpui::TestAppContext) -> ([PathBuf; 3], Entity<Wavefront>, &'a mut gpui::VisualTestContext) {
        let dir = std::env::temp_dir().join(format!("wavefront-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (spec, meas) = (dir.join("spec.csv"), dir.join("measured.csv"));
        std::fs::write(&spec, "eye relief, >= 12 mm\n").unwrap();
        std::fs::write(&meas, ROWS).unwrap();
        let (w, cx) = window(cx);
        w.update_in(cx, |w, _, cx| {
            w.set_spec(&spec, cx);
            w.set_measured(&meas, cx);
        });
        assert!(drawn(cx)[0].starts_with("PASS "));
        ([spec, meas, dir], w, cx)
    }

    /// A spec is saved in an editor, and nobody clicks: the PASS goes at the next look, and the FAIL is there at the one after. Driven:
    /// the clock and the change on the disk. Not driven: the editor.
    #[gpui::test]
    fn a_changed_spec_gives_the_new_answer_without_a_click(cx: &mut gpui::TestAppContext) {
        let ([spec, _, dir], w, cx) = own_files("live-spec", cx);
        tick(cx);
        assert!(drawn(cx)[0].starts_with("PASS "), "nothing changed");
        std::fs::write(&spec, "eye relief, >= 100 mm\n").unwrap();
        tick(cx);
        assert!(drawn(cx).is_empty());
        assert_eq!(reason(&w, cx).as_deref(), Some("spec.csv changed on disk."));
        assert_eq!(w.read_with(cx, |w, _| w.checked.as_ref().map(|k| k.shown.code)), Some(5));
        tick(cx);
        assert!(drawn(cx)[0].starts_with("FAIL "));
        assert_eq!(said(&w, cx), ("spec.csv changed on disk, so it was read again.".to_string(), true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The measured file goes, comes back half, and is then whole again. There is a PASS only at the end.
    #[gpui::test]
    fn a_file_that_is_gone_or_half_written_gives_no_pass_and_then_the_answer_comes_back(cx: &mut gpui::TestAppContext) {
        let ([_, meas, dir], w, cx) = own_files("live-gone", cx);
        std::fs::remove_file(&meas).unwrap();
        for _ in 0..3 {
            tick(cx);
            assert!(drawn(cx).is_empty());
            assert_eq!(reason(&w, cx).as_deref(), Some("measured.csv is no longer there."));
        }
        std::fs::write(&meas, "quantity,frequency,fie").unwrap();
        for _ in 0..3 {
            tick(cx);
            assert!(drawn(cx).is_empty());
        }
        std::fs::write(&meas, ROWS).unwrap();
        tick(cx);
        tick(cx);
        assert!(drawn(cx)[0].starts_with("PASS "));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Names that were typed for one measured file do not stand under another one. They stay when the file only went for a moment.
    #[gpui::test]
    fn a_changed_measured_file_takes_the_sign_off_away_and_says_so(cx: &mut gpui::TestAppContext) {
        let ([_, meas, dir], w, cx) = own_files("live-signed", cx);
        w.update_in(cx, |w, _, cx| w.set_sign(&example("signoff.txt"), cx));
        let signed = |cx: &mut gpui::VisualTestContext| drawn(cx).iter().any(|l| l.contains("Ben Lee"));
        assert!(signed(cx));
        std::fs::remove_file(&meas).unwrap();
        tick(cx);
        tick(cx);
        assert!(!signed(cx));
        std::fs::write(&meas, ROWS).unwrap();
        tick(cx);
        tick(cx);
        assert!(signed(cx), "the same numbers are back");
        std::fs::write(&meas, ROWS.replace("13", "13.5")).unwrap();
        tick(cx);
        tick(cx);
        assert!(!signed(cx) && drawn(cx)[0].starts_with("PASS "));
        let (text, good) = said(&w, cx);
        assert!(!good && text.starts_with("measured.csv changed on disk") && text.contains("The sign-off was taken off"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A report is not made of an answer that the person has not seen, and not of files that changed while its dialog stood open.
    /// Driven: the command and the answer to its dialog.
    #[gpui::test]
    fn no_report_is_written_of_files_that_changed(cx: &mut gpui::TestAppContext) {
        let ([spec, meas, dir], w, cx) = own_files("live-report", cx);
        std::fs::write(&spec, "eye relief, >= 100 mm\n").unwrap();
        w.update_in(cx, |w, win, cx| w.command("file.report", win, cx));
        assert!(!cx.did_prompt_for_new_path());
        assert!(drawn(cx)[0].starts_with("FAIL "));
        let (text, good) = said(&w, cx);
        assert!(!good && text.starts_with("spec.csv changed on disk") && text.contains("No report was made"), "{text}");
        // Seen now, so it is offered. The measured file changes before the place is chosen.
        w.update_in(cx, |w, win, cx| w.command("file.report", win, cx));
        assert!(cx.did_prompt_for_new_path());
        std::fs::write(&meas, ROWS.replace("13", "113")).unwrap();
        let to = dir.join("late");
        cx.simulate_new_path_selection(move |_| Some(to));
        cx.run_until_parked();
        assert!(!dir.join("late.html").exists());
        assert!(said(&w, cx).0.contains("Not saved: measured.csv changed on disk"), "{:?}", said(&w, cx));
        assert!(drawn(cx)[0].starts_with("PASS "));
        // And nobody signs for a file that changed.
        std::fs::write(&meas, ROWS).unwrap();
        w.update_in(cx, |w, _, cx| w.set_sign(&example("signoff.txt"), cx));
        assert!(w.read_with(cx, |w, _| w.sign.is_none()) && said(&w, cx).0.contains("The sign-off was not opened"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file is opened while another one is gone or was changed a moment ago: the old text of that one is not judged.
    #[gpui::test]
    fn opening_a_file_looks_at_the_others_too(cx: &mut gpui::TestAppContext) {
        let ([spec, meas, dir], w, cx) = own_files("live-other", cx);
        let (loose, other) = (dir.join("loose.csv"), dir.join("other.csv"));
        std::fs::write(&loose, "eye relief, >= 1 mm\n").unwrap();
        std::fs::write(&other, ROWS).unwrap();
        std::fs::remove_file(&meas).unwrap();
        for _ in 0..2 {
            // The second time the file is known to be gone.
            w.update_in(cx, |w, _, cx| w.set_spec(&loose, cx));
            assert!(drawn(cx).is_empty());
            assert_eq!(reason(&w, cx).as_deref(), Some("measured.csv is no longer there."));
        }
        w.update_in(cx, |w, _, cx| w.set_measured(&other, cx));
        assert!(drawn(cx)[0].starts_with("PASS "));
        w.update_in(cx, |w, _, cx| w.set_spec(&spec, cx));
        std::fs::write(&spec, "eye relief, >= 100 mm\n").unwrap();
        w.update_in(cx, |w, _, cx| w.set_measured(&other, cx));
        assert!(drawn(cx)[0].starts_with("FAIL "));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The person types a calc line while a file changes: the page and the line stay. And a window that was behind has the new
    /// answer as soon as it comes to the front, before the clock.
    #[gpui::test]
    fn a_change_leaves_the_typed_line_and_is_seen_when_the_window_comes_back(cx: &mut gpui::TestAppContext) {
        let ([spec, _, dir], w, cx) = own_files("live-calc", cx);
        w.update_in(cx, |w, win, cx| w.command("view.calc", win, cx));
        let calc = w.read_with(cx, |w, _| w.calc.clone());
        calc.update(cx, |i, cx| i.set_by_automation("beam, wavel", cx));
        std::fs::write(&spec, "eye relief, >= 100 mm\n").unwrap();
        tick(cx);
        tick(cx);
        let (page, line, code) = w.read_with(cx, |w, cx| (w.page, w.calc.read(cx).text().to_string(), w.checked.as_ref().map(|k| k.shown.code)));
        assert_eq!((page, line.as_str(), code), (Page::Calc, "beam, wavel", Some(3)));
        cx.deactivate_window();
        std::fs::write(&spec, "eye relief, >= 2 mm\n").unwrap();
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        let front = cx.update(|window, _| window.is_window_active());
        assert_eq!((front, w.read_with(cx, |w, _| w.checked.as_ref().map(|k| k.shown.code))), (true, Some(0)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An editor beside Wave has the keys: the old PASS goes all the same, and the new answer comes without a click.
    #[gpui::test]
    fn a_window_behind_another_one_follows_its_files_too(cx: &mut gpui::TestAppContext) {
        let ([spec, _, dir], w, cx) = own_files("live-behind", cx);
        cx.deactivate_window();
        assert!(!cx.update(|window, _| window.is_window_active()));
        std::fs::write(&spec, "eye relief, >= 100 mm\n").unwrap();
        tick(cx);
        assert!(drawn(cx).is_empty());
        assert_eq!(reason(&w, cx).as_deref(), Some("spec.csv changed on disk."));
        tick(cx);
        assert!(drawn(cx)[0].starts_with("FAIL "));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The dialog for a sign-off stands open while the measured file is saved again, and the clock reads it behind the dialog. Nobody
    /// signs for that result. Driven: the command, the clock and the answer to the dialog.
    #[gpui::test]
    fn no_sign_off_goes_on_a_result_that_came_up_behind_its_dialog(cx: &mut gpui::TestAppContext) {
        let ([_, meas, dir], w, cx) = own_files("live-sign-dialog", cx);
        w.update_in(cx, |w, win, cx| w.command("file.sign", win, cx));
        std::fs::write(&meas, ROWS.replace("13", "13.5")).unwrap();
        tick(cx);
        tick(cx);
        let sign = example("signoff.txt");
        cx.simulate_path_prompt_response(move |_| Some(vec![sign]));
        cx.run_until_parked();
        assert!(w.read_with(cx, |w, _| w.sign.is_none()));
        let (text, good) = said(&w, cx);
        assert!(!good && text.starts_with("measured.csv changed on disk") && text.contains("The sign-off was not opened"), "{text}");
        // Seen now: the same file is opened.
        w.update_in(cx, |w, win, cx| w.command("file.sign", win, cx));
        let sign = example("signoff.txt");
        cx.simulate_path_prompt_response(move |_| Some(vec![sign]));
        cx.run_until_parked();
        assert!(w.read_with(cx, |w, _| w.sign.is_some()) && drawn(cx).iter().any(|l| l.contains("Ben Lee")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A person opens a spec, a table of a bench and its layout, and the window says what the command line says, with the list of
    /// columns above the results. Then a number in the table, a limit in the spec and a meaning in the layout are changed on
    /// the disk, one after the other, and Check again takes each. By hand: the worse curve at field 0.7 is 0.33 of 0.35.
    /// Driven: the menu commands and the answers to their dialogs. Not driven: the text editor.
    #[gpui::test]
    fn a_table_with_a_layout_is_judged_on_the_check_page(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        let dir = std::env::temp_dir().join(format!("wavefront-ui-layout-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (spec, table, layout) = (dir.join("spec.csv"), dir.join("table.txt"), dir.join("layout.txt"));
        let (limits, columns) = ("mtf, 30 lp/mm, field 0.7, >= 0.35\n", "separator = tab\nheading starts with = Frequency\nfrequency column = Frequency, unit lp/mm\ncolumn \"T\" = mtf, field 0.7, tangential\ncolumn \"S\" = mtf, field 0.7, sagittal\n");
        // UTF-16 with its mark, as some programs export it.
        let export = |text: &str| -> Vec<u8> { std::iter::once(0xFEFF).chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect() };
        std::fs::write(&spec, limits).unwrap();
        std::fs::write(&table, export("Frequency\tT\tS\n30\t0.41\t0.33\n")).unwrap();
        std::fs::write(&layout, columns).unwrap();
        let open = |command: &str, file: PathBuf, cx: &mut gpui::VisualTestContext| {
            w.update_in(cx, |w, win, cx| w.command(command, win, cx));
            assert!(cx.did_prompt_for_paths(), "{command} asks for a file");
            cx.simulate_path_prompt_response(move |_| Some(vec![file]));
            cx.run_until_parked();
        };
        open("file.spec", spec.clone(), cx);
        open("file.measured", table.clone(), cx);
        assert_eq!(w.read_with(cx, |w, _| w.checked.as_ref().and_then(|k| k.shown.error.clone())).as_deref(), Some(crate::state::NEEDS_LAYOUT));
        assert!(drawn(cx).is_empty() && cx.debug_bounds("layout-buttons").is_some());
        open("file.layout", layout.clone(), cx);
        let (cli, code) = command_line(&["check", &spec.to_string_lossy(), &table.to_string_lossy(), "--layout", &layout.to_string_lossy()]);
        assert_eq!(code, 3);
        let shown = drawn(cx);
        assert_eq!(shown, cli[2..]);
        assert!(shown.iter().any(|l| l.contains("\"S\": mtf, field 0.7, sagittal")) && shown.last().is_some_and(|l| l.starts_with("FAIL ")), "{shown:#?}");
        // The report has the SHA-256 of the three files as they are on the disk.
        let sums = w.read_with(cx, |w, _| w.checked.as_ref().and_then(|k| k.report.as_ref()).map(|r| r.sources.iter().map(|s| s.sha256.clone()).collect::<Vec<_>>())).expect("a report");
        assert_eq!(sums, [&spec, &table, &layout].map(|f| quarter_report::sha256(&std::fs::read(f).unwrap())));
        // Check again reads all three. 0.36 passes 0.35, a limit of 0.40 fails it, and a cell read as field 1.0 leaves one curve.
        let again = |cx: &mut gpui::VisualTestContext| {
            w.update_in(cx, |w, _, cx| w.check_again(cx));
            drawn(cx).last().cloned().unwrap_or_default()
        };
        std::fs::write(&table, export("Frequency\tT\tS\n30\t0.41\t0.36\n")).unwrap();
        assert!(again(cx).starts_with("PASS "));
        std::fs::write(&spec, limits.replace("0.35", "0.40")).unwrap();
        assert!(again(cx).starts_with("FAIL "));
        std::fs::write(&layout, columns.replace("0.7, sagittal", "1.0, sagittal")).unwrap();
        assert!(again(cx).starts_with("Not checked "));
        // A measured file that names its own columns needs no layout, so the layout is closed.
        open("file.measured", example("vr-lens-measured.csv"), cx);
        assert!(w.read_with(cx, |w, _| w.layout.is_none() && w.checked.as_ref().is_some_and(|k| k.report.is_some())));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The three files dropped at once, with the layout first: each goes to its place. Driven: the method of the drop handler.
    #[gpui::test]
    fn a_spec_a_table_and_a_layout_can_be_dropped_together(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        let files = ["bench-layout.txt", "bench-table.txt", "bench-spec.csv"].map(example);
        w.update_in(cx, |w, _, cx| w.dropped(&files, cx));
        let (cli, code) = command_line(&["check", &files[2].to_string_lossy(), &files[1].to_string_lossy(), "--layout", &files[0].to_string_lossy()]);
        assert_eq!((drawn(cx).as_slice(), code), (&cli[2..], 3));
    }

    /// A layout is started from the open table: the file has every heading and no meaning, it is opened, and nothing is checked
    /// with it until a person has filled it in. A file that is there is not written over. Driven: the command and the answer
    /// to its save dialog.
    #[gpui::test]
    fn a_layout_is_started_from_the_table_and_an_unfinished_one_is_refused(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        let dir = std::env::temp_dir().join(format!("wavefront-ui-layout-start-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Without a table there are no headings, and no dialog.
        w.update_in(cx, |w, win, cx| w.command("file.layout-start", win, cx));
        assert!(!cx.did_prompt_for_new_path());
        w.update_in(cx, |w, _, cx| {
            w.set_spec(&example("bench-spec.csv"), cx);
            w.set_measured(&example("bench-table.txt"), cx);
        });
        let save = |to: PathBuf, cx: &mut gpui::VisualTestContext| {
            w.update_in(cx, |w, win, cx| w.command("file.layout-start", win, cx));
            assert!(cx.did_prompt_for_new_path(), "it asks where to go");
            cx.simulate_new_path_selection(move |_| Some(to));
            cx.run_until_parked();
        };
        let file = dir.join("mine.txt");
        save(dir.join("mine"), cx);
        let text = std::fs::read_to_string(&file).expect("the layout was written");
        assert!(["Frequency", "T 0", "S 0", "T 0.7", "S 0.7", "Dist", "Remark"].iter().all(|h| text.lines().any(|l| l == format!("column \"{h}\" ="))), "{text}");
        let (open, why) = w.read_with(cx, |w, _| (w.layout.as_ref().and_then(|l| l.path.clone()), w.checked.as_ref().and_then(|k| k.shown.error.clone())));
        assert_eq!(open.as_deref(), Some(file.as_path()));
        assert!(drawn(cx).is_empty() && why.is_some_and(|e| e.contains("is blank")));
        // Filled in on the disk, and checked again.
        std::fs::write(&file, std::fs::read_to_string(example("bench-layout.txt")).unwrap()).unwrap();
        w.update_in(cx, |w, _, cx| w.check_again(cx));
        assert!(drawn(cx).iter().any(|l| l.starts_with("FAIL ")));
        // The same name again: the filled in file stays.
        save(file.clone(), cx);
        assert!(w.read_with(cx, |w, _| w.notice.clone()).is_some_and(|(t, good)| !good && t.contains("never written over")));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), std::fs::read_to_string(example("bench-layout.txt")).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The result goes into a message with one key: with the failures and what was not checked, and no question.
    #[gpui::test]
    fn the_result_is_copied_as_text(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        w.update_in(cx, |w, _, cx| w.sample("vr-lens", cx));
        w.update_in(cx, |w, win, cx| { let f = w.focus.clone(); win.focus(&f, cx) });
        cx.run_until_parked();
        cx.simulate_keystrokes("ctrl-shift-c");
        cx.run_until_parked();
        assert!(!cx.did_prompt_for_new_path(), "no question about a file");
        let t = cx.read_from_clipboard().and_then(|i| i.text()).expect("something is copied");
        assert!(["FAIL  ", "PASS  ", "Not checked  "].iter().all(|word| t.lines().any(|l| l.starts_with(word))), "{t}");
        assert!(w.read_with(cx, |w, _| w.notice.clone()).is_some_and(|(t, good)| good && t.contains("copied")));
    }

    /// The end of a long error was cut off with dots, and it says what to do. Now it stands on as many lines as it needs.
    #[gpui::test]
    fn a_long_error_is_shown_whole(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        let high = |text: String, cx: &mut gpui::VisualTestContext| {
            w.update_in(cx, |w, _, cx| w.say(text, false, cx));
            cx.run_until_parked();
            cx.debug_bounds("toast").expect("the message is drawn").size.height
        };
        let short = high("Not read.".into(), cx);
        let long = high("lens.csv could not be opened. ".repeat(12), cx);
        assert!(long > short * 1.5, "{long:?} is no higher than {short:?}");
    }

    /// A person opens the headset files, then a sign-off, in the window. Field of view, pixels per degree, white point, colour,
    /// wavefront error, Strehl ratio and MTF in cycles per degree read as on the command line, and the names stand under them.
    /// Another measured file takes the names off. Driven: the menu commands and the answers to their file dialogs.
    #[gpui::test]
    fn the_headset_files_and_a_sign_off_read_as_on_the_command_line(cx: &mut gpui::TestAppContext) {
        let (spec, meas, sign) = (example("headset-spec.csv"), example("headset-measured.csv"), example("signoff.txt"));
        let (w, cx) = window(cx);
        let open = |command: &str, file: PathBuf, cx: &mut gpui::VisualTestContext| {
            w.update_in(cx, |w, win, cx| w.command(command, win, cx));
            assert!(cx.did_prompt_for_paths(), "{command} asks for a file");
            cx.simulate_path_prompt_response(move |_| Some(vec![file]));
            cx.run_until_parked();
        };
        // Without a check there is nothing to sign, and no dialog.
        w.update_in(cx, |w, win, cx| w.command("file.sign", win, cx));
        assert!(!cx.did_prompt_for_paths());
        open("file.spec", spec.clone(), cx);
        open("file.measured", meas.clone(), cx);
        let files = [spec.to_string_lossy().into_owned(), meas.to_string_lossy().into_owned(), sign.to_string_lossy().into_owned()];
        let (cli, code) = command_line(&["check", &files[0], &files[1]]);
        assert_eq!(code, 3);
        let shown = drawn(cx);
        assert_eq!(shown, cli[2..]);
        for (word, what) in [("PASS ", "Field of view horizontal"), ("Not checked ", "Field of view vertical"), ("FAIL ", "Pixels per degree"), ("PASS ", "White point"), ("PASS ", "Colour uniformity"), ("PASS ", "Colour temperature"), ("PASS ", "Wavefront error rms"), ("PASS ", "Wavefront error peak to valley"), ("PASS ", "Strehl ratio"), ("PASS ", "MTF 30 lp/mm, field 0:"), ("Not checked ", "MTF 30 lp/mm, field 0.7:")] {
            assert!(shown.iter().any(|l| l.starts_with(word) && l.contains(what)), "{word}{what}: {shown:#?}");
        }
        let verdicts = |w: &Entity<Wavefront>, cx: &mut gpui::VisualTestContext| w.read_with(cx, |w, _| w.checked.as_ref().map(|k| k.shown.rows.iter().filter(|r| r.word.is_some()).count()));
        let before = verdicts(&w, cx);
        open("file.sign", sign, cx);
        let (cli, _) = command_line(&["check", &files[0], &files[1], "--sign", &files[2]]);
        let signed = drawn(cx);
        assert_eq!(signed, cli[2..]);
        assert!(signed.iter().any(|l| l.starts_with("Checked by: Ben Lee") && l.ends_with("2026-12-18")) && signed.iter().any(|l| l.contains("bench 3")), "{signed:#?}");
        assert_eq!(verdicts(&w, cx), before, "a line of the sign-off block is no verdict");
        // Another file: nobody signed for that one.
        open("file.measured", example("vr-lens-measured.csv"), cx);
        assert!(!drawn(cx).iter().any(|l| l.contains("Ben Lee")), "the names are gone");
        assert!(w.read_with(cx, |w, _| w.notice.clone()).is_some_and(|(t, good)| !good && t.contains("taken off")));
        // A file that is no sign-off is refused with its reason, and the rows stay.
        let rows = drawn(cx);
        open("file.sign", example("vr-lens-spec.csv"), cx);
        assert!(w.read_with(cx, |w, _| w.notice.clone()).is_some_and(|(t, good)| !good && t.contains("should read")));
        assert_eq!(drawn(cx), rows);
    }

    /// The two new calc examples, by the tiles' own method, read as on the command line: the pupils of a stop between two lenses
    /// (by hand 12.5 mm, tests/layout.rs of the engine) and the pixels per degree (2064 / 96 = 21.5).
    #[gpui::test]
    fn the_pupil_and_pixel_examples_read_as_on_the_command_line(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        for (title, words) in [("Pupils of a lens", ["entrance pupil diameter 12.5 mm", "exit pupil position    -12.5 mm"]), ("Pixels per degree", ["average pixels per degree 21.5 ppd", "PASS "])] {
            let line = CALC.iter().find(|c| c.0 == title).expect("the tile").2;
            w.update_in(cx, |w, _, cx| w.calc_set(line, cx));
            let shown = drawn(cx);
            let (cli, code) = command_line(&["calc", line]);
            assert_eq!((shown.as_slice(), code), (&cli[1..], 0));
            for want in words {
                assert!(shown.iter().any(|l| l.contains(want)), "{want}: {shown:#?}");
            }
        }
    }

    /// From the start page to a lens of one's own: New lens, a radius typed, undo, save, and the saved file opened by a
    /// new window as from the command line. Driven: the presses, the change of a box as a screen reader makes it, and the
    /// answer to the save dialog.
    #[gpui::test]
    fn a_new_lens_is_edited_undone_saved_and_opened_again(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        let press = |what: &'static str, cx: &mut gpui::VisualTestContext| {
            cx.run_until_parked();
            let at = cx.debug_bounds(what).unwrap_or_else(|| panic!("{what} is on the page"));
            cx.simulate_click(at.center(), gpui::Modifiers::none());
            cx.run_until_parked();
        };
        let focal = |cx: &mut gpui::VisualTestContext| w.read_with(cx, |w, _| w.bench.as_ref().and_then(|b| b.answer.as_ref().ok()).and_then(|a| a.focal));
        press("start-new", cx);
        assert_eq!(w.read_with(cx, |w, _| w.page), Page::Lens);
        let before = focal(cx).expect("a focal length");
        assert!((before - 100.).abs() < 1., "{before}");
        assert!(cx.debug_bounds("lens-drawing").is_some());
        w.update_in(cx, |w, _, cx| w.change_lens(|l| l.set_cell(0, Column::Radius, "80"), cx));
        assert!(focal(cx).is_some_and(|f| f > before + 10.));
        press("lens-undo", cx);
        assert_eq!(focal(cx), Some(before));
        press("add 0", cx);
        assert_eq!(w.read_with(cx, |w, _| w.bench.as_ref().map(|b| b.history.now().surfaces.len())), Some(3));
        press("remove 1", cx);
        let dir = std::env::temp_dir().join(format!("wavefront-ui-design-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        press("lens-save", cx);
        assert!(cx.did_prompt_for_new_path(), "a new lens asks where to go");
        let to = dir.join("mine");
        cx.simulate_new_path_selection(move |_| Some(to));
        cx.run_until_parked();
        let file = dir.join("mine.zmx");
        assert!(file.is_file());
        assert_eq!(w.read_with(cx, |w, _| w.bench.as_ref().map(|b| b.unsaved())), Some(false));
        let (other, cx) = cx.add_window_view(|window, cx| Wavefront::new(vec![file.clone()], window, cx));
        let (page, again) = other.read_with(cx, |w, _| (w.page, w.bench.as_ref().and_then(|b| b.answer.as_ref().ok()).and_then(|a| a.focal)));
        assert_eq!(page, Page::Lens);
        assert!(again.is_some_and(|f| (f - before).abs() < 1e-3), "{again:?} against {before}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The window does not go with a lens that is in no file. Save cannot write a cell that cannot be read: it names the cell and
    /// the window stays. A lens that was saved goes without a question. Driven: the close button's own method, the buttons of the
    /// question and the answer to the save dialog.
    #[gpui::test]
    fn closing_with_a_lens_that_is_not_saved_asks_and_keeps_what_save_cannot_write(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        let dir = std::env::temp_dir().join(format!("wavefront-ui-close-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let close = |answer: usize, cx: &mut gpui::VisualTestContext| {
            cx.update(|w, cx| quarter_kit::titlebar::close(w, cx));
            assert_eq!(cx.windows().len(), 1, "the window does not go by itself");
            assert!(cx.update(|w, _| quarter_kit::ask::is_open(w)), "the window asks before it closes");
            cx.update(|w, cx| quarter_kit::ask::answer(answer, w, cx));
            cx.run_until_parked();
        };
        w.update_in(cx, |w, _, cx| {
            w.new_lens(cx);
            w.change_lens(|l| l.set_cell(0, Column::Radius, "6o"), cx);
            w.page = Page::Home;
        });
        close(0, cx);
        assert_eq!((cx.windows().len(), w.read_with(cx, |w, _| w.page)), (1, Page::Home), "Cancel changes nothing");
        close(2, cx);
        assert!(!cx.did_prompt_for_new_path());
        assert_eq!((cx.windows().len(), w.read_with(cx, |w, _| w.page)), (1, Page::Lens), "what Save cannot write stays open");
        assert!(w.read_with(cx, |w, _| w.notice.clone()).is_some_and(|(t, good)| !good && t.starts_with("Not saved: surface 1: the radius")));
        w.update_in(cx, |w, _, cx| w.change_lens(|l| l.set_cell(0, Column::Radius, "80"), cx));
        close(2, cx);
        assert!(cx.did_prompt_for_new_path(), "a new lens asks where to go");
        assert_eq!(cx.windows().len(), 1);
        let to = dir.join("mine.zmx");
        cx.simulate_new_path_selection(move |_| Some(to));
        cx.run_until_parked();
        // Saved again in the question, into the file that it has now, and the window goes.
        w.update_in(cx, |w, _, cx| w.change_lens(|l| l.set_cell(0, Column::Radius, "85"), cx));
        close(2, cx);
        assert_eq!(cx.windows().len(), 0);
        assert_eq!(Lens::open(&dir.join("mine.zmx")).unwrap().0.surfaces[0].radius, "85");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A lens that another one took the place of is one Undo back, and goes with the window too: it is asked about, and Save brings it
    /// to the front and saves it. Driven: the close button's own method, the buttons of the question and the answers to the dialogs.
    #[gpui::test]
    fn closing_asks_also_about_the_lens_that_another_one_took_the_place_of(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        let dir = std::env::temp_dir().join(format!("wavefront-ui-close-behind-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (first, second) = (dir.join("first.zmx"), dir.join("second.zmx"));
        let radius = |text: &str, cx: &mut gpui::VisualTestContext| w.update_in(cx, |w, _, cx| w.change_lens(|l| l.set_cell(0, Column::Radius, text), cx));
        let saved = |file: &PathBuf| Lens::open(file).unwrap().0.surfaces[0].radius.clone();
        let close_and_save = |cx: &mut gpui::VisualTestContext| {
            cx.update(|w, cx| quarter_kit::titlebar::close(w, cx));
            assert_eq!(cx.windows().len(), 1, "the window does not go by itself");
            assert!(cx.update(|w, _| quarter_kit::ask::is_open(w)), "the window asks before it closes");
            cx.update(|w, cx| quarter_kit::ask::answer(2, w, cx));
            cx.run_until_parked();
        };
        w.update_in(cx, |w, _, cx| w.new_lens(cx));
        radius("80", cx);
        w.update_in(cx, |w, _, cx| w.start_lens(Lens::doublet(), cx));
        close_and_save(cx);
        assert!(cx.did_prompt_for_new_path(), "the lens from before asks where to go");
        assert_eq!(cx.windows().len(), 1);
        let to = first.clone();
        cx.simulate_new_path_selection(move |_| Some(to));
        cx.run_until_parked();
        assert_eq!(saved(&first), "80");
        // Both lenses have a file now, and both have a change that is not in it.
        radius("81", cx);
        w.update_in(cx, |w, _, cx| w.new_lens(cx));
        w.update_in(cx, |w, win, cx| w.command("lens.save-as", win, cx));
        let to = second.clone();
        cx.simulate_new_path_selection(move |_| Some(to));
        cx.run_until_parked();
        radius("91", cx);
        close_and_save(cx);
        assert_eq!(cx.windows().len(), 0, "nothing is left to lose");
        assert_eq!((saved(&first), saved(&second)), ("81".to_string(), "91".to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A lens that is in its file is not asked about when Undo brings it back from behind another lens. Driven: the command of the
    /// menu and the close button's own method.
    #[gpui::test]
    fn a_lens_that_undo_brings_back_from_its_file_is_not_asked_about(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        let dir = std::env::temp_dir().join(format!("wavefront-ui-undo-close-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.zmx");
        std::fs::write(&file, Lens::doublet().to_zmx().unwrap()).unwrap();
        w.update_in(cx, |w, _, cx| {
            w.open_lens(&file, cx);
            w.new_lens(cx);
        });
        w.update_in(cx, |w, win, cx| w.command("lens.undo", win, cx));
        assert_eq!(w.read_with(cx, |w, _| w.bench.as_ref().map(|b| (b.history.now().surfaces.len(), b.unsaved()))), Some((3, false)));
        assert!(w.read_with(cx, |w, cx| w.unsaved_work(cx).is_empty()), "nothing of it comes back at the next start");
        cx.update(|w, cx| quarter_kit::titlebar::close(w, cx));
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 0, "it goes without a question");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Save as to a second file, Undo, a change and Save: the second file is written, and the first one stays as it was. Driven: the
    /// commands of the menu and the answers to their dialogs.
    #[gpui::test]
    fn undo_after_save_as_does_not_lead_save_back_to_the_first_file(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        let dir = std::env::temp_dir().join(format!("wavefront-ui-save-as-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (first, second) = (dir.join("first.zmx"), dir.join("second.zmx"));
        let save_as = |to: PathBuf, cx: &mut gpui::VisualTestContext| {
            w.update_in(cx, |w, win, cx| w.command("lens.save-as", win, cx));
            assert!(cx.did_prompt_for_new_path(), "it asks where to go");
            cx.simulate_new_path_selection(move |_| Some(to));
            cx.run_until_parked();
        };
        let radius = |text: &str, cx: &mut gpui::VisualTestContext| w.update_in(cx, |w, _, cx| w.change_lens(|l| l.set_cell(0, Column::Radius, text), cx));
        w.update_in(cx, |w, _, cx| w.new_lens(cx));
        save_as(first.clone(), cx);
        let before = std::fs::read_to_string(&first).unwrap();
        radius("70", cx);
        save_as(second.clone(), cx);
        w.update_in(cx, |w, win, cx| w.command("lens.undo", win, cx));
        radius("65", cx);
        w.update_in(cx, |w, win, cx| w.command("lens.save", win, cx));
        cx.run_until_parked();
        assert!(!cx.did_prompt_for_new_path());
        assert_eq!(std::fs::read_to_string(&first).unwrap(), before, "the first file stays");
        assert_eq!(Lens::open(&second).unwrap().0.surfaces[0].radius, "65");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A lens table with an index table beside it is saved as .zmx: Save names the glass whose indices are not in that file, and the
    /// window that is closing stays so that it can be read. Driven: the commands, the answer to the save dialog and the close question.
    #[gpui::test]
    fn saving_a_lens_with_its_own_indices_names_the_glass(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        let dir = std::env::temp_dir().join(format!("wavefront-ui-own-glass-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let lens = dir.join("my-lens.csv");
        std::fs::write(&lens, "surface,radius_mm,thickness_mm,glass,semi_diameter_mm\n1,50,4,house,10\n2,inf,95,air,10\n").unwrap();
        std::fs::write(dir.join("my-index.csv"), "glass,wavelength_nm,index\nhouse,550,1.5\nair,550,1\n").unwrap();
        w.update_in(cx, |w, _, cx| w.open_lens(&lens, cx));
        w.update_in(cx, |w, win, cx| w.command("lens.save", win, cx));
        assert!(cx.did_prompt_for_new_path(), "a lens that was opened asks where to go");
        let (to, file) = (dir.join("out.zmx"), dir.join("out.zmx"));
        cx.simulate_new_path_selection(move |_| Some(to));
        cx.run_until_parked();
        assert!(file.is_file());
        let told = |cx: &mut gpui::VisualTestContext| w.read_with(cx, |w, _| w.notice.clone()).is_some_and(|(t, good)| !good && t.starts_with("Saved ") && t.contains("The indices of HOUSE are not in it"));
        assert!(told(cx));
        w.update_in(cx, |w, _, cx| {
            w.notice = None;
            w.change_lens(|l| l.set_cell(0, Column::Radius, "60"), cx);
        });
        cx.update(|w, cx| quarter_kit::titlebar::close(w, cx));
        cx.update(|w, cx| quarter_kit::ask::answer(2, w, cx)); // Save, in the kit's own question
        cx.run_until_parked();
        assert!(cx.windows().len() == 1 && told(cx), "the sentence can be read");
        cx.update(|w, cx| quarter_kit::titlebar::close(w, cx));
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 0, "it is saved, so the next close asks nothing");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An example over a lens that was not saved says that Undo brings it back, as New lens does, and Undo does. Driven: the press
    /// on the example and the command of the menu.
    #[gpui::test]
    fn an_example_over_an_unsaved_lens_says_how_to_get_it_back(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        w.update_in(cx, |w, _, cx| {
            w.new_lens(cx);
            w.change_lens(|l| l.set_cell(0, Column::Radius, "80"), cx);
            w.page = Page::Home;
            cx.notify();
        });
        cx.run_until_parked();
        let at = cx.debug_bounds("start-doublet").expect("the example is on the start page");
        cx.simulate_click(at.center(), gpui::Modifiers::none());
        cx.run_until_parked();
        assert_eq!(w.read_with(cx, |w, _| w.bench.as_ref().map(|b| b.history.now().name.clone())).as_deref(), Some("Example doublet"));
        assert!(w.read_with(cx, |w, _| w.notice.clone()).is_some_and(|(t, _)| t.contains("was not saved. Press Undo")));
        w.update_in(cx, |w, win, cx| w.command("lens.undo", win, cx));
        assert_eq!(w.read_with(cx, |w, _| w.bench.as_ref().map(|b| b.history.now().surfaces[0].radius.clone())).as_deref(), Some("80"));
    }

    /// Typing in a box of the table works the lens out again at once, and a half typed number takes the numbers away.
    #[gpui::test]
    fn a_cell_that_is_typed_in_updates_the_lens(cx: &mut gpui::TestAppContext) {
        let (w, cx) = window(cx);
        w.update_in(cx, |w, _, cx| w.new_lens(cx));
        cx.run_until_parked();
        let read = |cx: &mut gpui::VisualTestContext| w.read_with(cx, |w, _| {
            let b = w.bench.as_ref().expect("a lens");
            (b.history.now().surfaces[0].radius.clone(), b.answer.as_ref().ok().and_then(|a| a.focal), b.history.can_undo())
        });
        let box_of_radius = w.read_with(cx, |w, _| w.bench.as_ref().expect("a lens").box_at(0, Column::Radius));
        box_of_radius.update(cx, |i, cx| i.set_by_automation("-", cx));
        cx.run_until_parked();
        assert_eq!(read(cx), ("-".to_string(), None, true));
        box_of_radius.update(cx, |i, cx| i.set_by_automation("70", cx));
        cx.run_until_parked();
        assert!(read(cx).1.is_some_and(|f| f > 105.));
        w.update_in(cx, |w, win, cx| w.command("lens.undo", win, cx));
        cx.run_until_parked();
        assert_eq!(read(cx).0, "60", "the letters of one cell are one step");
        assert_eq!(box_of_radius.read_with(cx, |i, _| i.text().to_string()), "60");
    }

    /// One layout from the kit, no sizes of our own: the rail is the kit's with a sign for each page, the build is in the
    /// status bar, the files of the mark are the approved ones, and every text is a size of the one scale.
    #[test]
    fn the_window_is_one_layout_from_the_kit() {
        let view = include_str!("view.rs").split("#[cfg(test)]").next().unwrap();
        assert!(view.contains("pieces::app_rail(") && view.contains("pieces::welcome_with(") && view.contains("status::status_bar("));
        for (name, src) in [("view.rs", include_str!("view.rs")), ("state.rs", include_str!("state.rs")), ("main.rs", include_str!("main.rs")), ("jobs.rs", include_str!("jobs.rs")), ("design.rs", include_str!("design.rs"))] {
            let src = src.split("#[cfg(test)]").next().unwrap();
            assert_eq!(quarter_kit::scale::off_scale(src), Vec::<String>::new(), "{name}");
        }
        let signs: Vec<&str> = PAGES.iter().map(|p| p.2).collect();
        assert_eq!(signs.iter().collect::<std::collections::BTreeSet<_>>().len(), signs.len(), "every page has a sign of its own");
        // The mark is the approved icon's own paths, not a drawing of ours.
        let icon = include_str!("../../wavefront/assets/wavefront.svg");
        let mark = include_str!("../assets/wavefront.svg");
        for path in ["M6 4.5C10.5 9 10.5 15 6 19.5", "M12 7.5C14.6 10 14.6 14 12 16.5"] {
            assert!(icon.contains(path) && mark.contains(path), "{path}");
        }
        assert!(include_str!("../build.rs").contains("../wavefront/assets/wavefront.ico"), "the icon is the command line's");
    }
}
