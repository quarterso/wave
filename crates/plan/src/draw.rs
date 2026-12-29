//! Paints a drawing into a picture, layer by layer.

use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

use crate::{P, Plan, Shape, Side};

pub struct Look<'a> {
    /// The point in the middle of the picture, and pixels for a millimetre.
    pub at: P,
    pub scale: f32,
    pub paper: [u8; 3],
    /// A net and a part (plus one) that are lit; all else steps back.
    pub lit: Option<(u32, u32)>,
    pub font: Option<&'a [u8]>,
    /// Other colours for the layers, such as for a dark window.
    pub inks: Option<&'a [[u8; 3]]>,
}

pub struct Picture {
    pub w: usize,
    pub h: usize,
    /// Blue, green, red and 255 for each point, as the window wants it.
    pub pixels: Vec<u8>,
}

impl Picture {
    pub fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.w + x) * 4;
        [self.pixels[i + 2], self.pixels[i + 1], self.pixels[i]]
    }
}

/// Letters as outlines.
struct Pen<'a> {
    to: &'a mut PathBuilder,
    at: (f32, f32),
    scale: f32,
    turn: (f32, f32),
}

impl Pen<'_> {
    fn on(&self, x: f32, y: f32) -> (f32, f32) {
        let (x, y) = (self.at.0 + x * self.scale, self.at.1 - y * self.scale);
        (x * self.turn.1 + y * self.turn.0, y * self.turn.1 - x * self.turn.0)
    }
}

/// The turn is about the place of the text, so the pen works around that and the path is moved there at the end.
impl ttf_parser::OutlineBuilder for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let p = self.on(x, y);
        self.to.move_to(p.0, p.1);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.on(x, y);
        self.to.line_to(p.0, p.1);
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        let (a, p) = (self.on(a, b), self.on(x, y));
        self.to.quad_to(a.0, a.1, p.0, p.1);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        let (a, c, p) = (self.on(a, b), self.on(c, d), self.on(x, y));
        self.to.cubic_to(a.0, a.1, c.0, c.1, p.0, p.1);
    }
    fn close(&mut self) {
        self.to.close();
    }
}

/// How far the others step back when something is lit.
const BACK: f32 = 0.2;

pub fn draw(p: &Plan, look: &Look, w: usize, h: usize) -> Picture {
    let (w, h) = (w.clamp(1, 8192), h.clamp(1, 8192));
    let colour = |c: [u8; 3], a: f32| Color::from_rgba(f32::from(c[0]) / 255., f32::from(c[1]) / 255., f32::from(c[2]) / 255., a).unwrap_or(Color::BLACK);
    let Some(mut all) = Pixmap::new(w as u32, h as u32) else { return Picture { w: 1, h: 1, pixels: vec![255; 4] } };
    all.fill(colour(look.paper, 1.));
    let on = |q: P| ((q.0 - look.at.0) * look.scale + w as f32 / 2., (q.1 - look.at.1) * look.scale + h as f32 / 2.);
    // What can be seen, in millimetres.
    let (far_x, far_y) = (w as f32 / look.scale / 2., h as f32 / look.scale / 2.);
    let seen = |r: &(P, P)| r.1.0 >= look.at.0 - far_x && r.0.0 <= look.at.0 + far_x && r.1.1 >= look.at.1 - far_y && r.0.1 <= look.at.1 + far_y;
    let face = look.font.and_then(|f| ttf_parser::Face::parse(f, 0).ok());
    let mut of: Vec<Vec<usize>> = vec![vec![]; p.layers.len()];
    for (i, t) in p.items.iter().enumerate() {
        if p.layers.get(t.layer as usize).is_some_and(|l| l.on) && seen(&t.room) {
            of[t.layer as usize].push(i);
        }
    }
    let is_lit = |i: usize| look.lit.is_none_or(|(net, part)| { let t = &p.items[i]; (net != 0 && t.net == net) || (part != 0 && t.part == part) });
    for (n, list) in of.iter().enumerate().filter(|l| !l.1.is_empty()) {
        let l = &p.layers[n];
        let ink = look.inks.and_then(|i| i.get(n)).copied().unwrap_or(l.ink);
        // Things on one layer do not darken each other, so a see-through layer is painted whole first.
        for lit in [false, true] {
            let mine: Vec<usize> = list.iter().copied().filter(|i| is_lit(*i) == lit).collect();
            if mine.is_empty() {
                continue;
            }
            let cover = if lit { if look.lit.is_some() { l.cover.max(0.9) } else { l.cover } } else { BACK * l.cover };
            let mut paint = Paint::default();
            paint.set_color(colour(ink, 1.));
            let mut own = if cover < 0.999 { Pixmap::new(w as u32, h as u32) } else { None };
            let to = own.as_mut().unwrap_or(&mut all);
            let mut lines: Vec<(f32, PathBuilder)> = vec![];
            let mut areas = PathBuilder::new();
            let mut words = PathBuilder::new();
            for i in mine {
                match &p.items[i].shape {
                    Shape::Line { points, wide } => {
                        // Never thinner than a person can see.
                        let wide = (wide * look.scale).max(0.8);
                        let wide = (wide * 8.).round() / 8.;
                        let k = lines.iter().position(|l| l.0 == wide).unwrap_or_else(|| {
                            lines.push((wide, PathBuilder::new()));
                            lines.len() - 1
                        });
                        for (j, q) in points.iter().enumerate() {
                            let q = on(*q);
                            if j == 0 { lines[k].1.move_to(q.0, q.1) } else { lines[k].1.line_to(q.0, q.1) }
                        }
                        if let [q] = points.as_slice() {
                            let q = on(*q);
                            lines[k].1.line_to(q.0 + 0.01, q.1);
                        }
                    }
                    Shape::Area(loops) => {
                        if loops.len() == 1 {
                            let l = &loops[0];
                            // All the same way around, or two that overlap would open each other.
                            let turn = l.iter().zip(l.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>() < 0.;
                            for j in 0..l.len() {
                                let q = on(l[if turn { l.len() - 1 - j } else { j }]);
                                if j == 0 { areas.move_to(q.0, q.1) } else { areas.line_to(q.0, q.1) }
                            }
                            areas.close();
                        } else {
                            // One with holes is painted by itself, since two that overlap would open each other.
                            let mut b = PathBuilder::new();
                            for l in loops {
                                for (j, q) in l.iter().enumerate() {
                                    let q = on(*q);
                                    if j == 0 { b.move_to(q.0, q.1) } else { b.line_to(q.0, q.1) }
                                }
                                b.close();
                            }
                            if let Some(b) = b.finish() {
                                to.fill_path(&b, &paint, FillRule::EvenOdd, Transform::identity(), None);
                            }
                        }
                    }
                    Shape::Text { at, text, high, turn, across, up } => {
                        let Some(face) = &face else { continue };
                        // Too small to read is only a smear.
                        if high * look.scale < 3.5 {
                            continue;
                        }
                        let cap = f32::from(face.capital_height().unwrap_or(700));
                        let scale = high * look.scale / cap;
                        let width = |l: &str| l.chars().map(|c| face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)).map_or(0., f32::from)).sum::<f32>() * scale;
                        let rows: Vec<&str> = text.lines().collect();
                        let step = high * look.scale * 1.6;
                        let tall = high * look.scale + step * (rows.len().max(1) - 1) as f32;
                        let place = on(*at);
                        let (s, c) = turn.to_radians().sin_cos();
                        let mut b = PathBuilder::new();
                        for (j, row) in rows.iter().enumerate() {
                            let mut x = match across { Side::Start => 0., Side::Middle => -width(row) / 2., Side::End => -width(row) };
                            let y = match up { Side::Start => 0., Side::Middle => -tall / 2., Side::End => -tall } + high * look.scale + step * j as f32;
                            for ch in row.chars() {
                                if let Some(g) = face.glyph_index(ch) {
                                    face.outline_glyph(g, &mut Pen { to: &mut b, at: (x, y), scale, turn: (s, c) });
                                    x += f32::from(face.glyph_hor_advance(g).unwrap_or(0)) * scale;
                                }
                            }
                        }
                        if let Some(path) = b.finish().and_then(|b| b.transform(Transform::from_translate(place.0, place.1))) {
                            words.push_path(&path);
                        }
                    }
                }
            }
            if let Some(a) = areas.finish() {
                to.fill_path(&a, &paint, FillRule::Winding, Transform::identity(), None);
            }
            for (wide, b) in lines {
                if let Some(b) = b.finish() {
                    to.stroke_path(&b, &paint, &Stroke { width: wide, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() }, Transform::identity(), None);
                }
            }
            if let Some(b) = words.finish() {
                to.fill_path(&b, &paint, FillRule::Winding, Transform::identity(), None);
            }
            if let Some(own) = own {
                all.draw_pixmap(0, 0, own.as_ref(), &PixmapPaint { opacity: cover, ..PixmapPaint::default() }, Transform::identity(), None);
            }
        }
    }
    let mut pixels = all.take();
    pixels.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
    Picture { w, h, pixels }
}
