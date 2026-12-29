//! A flat drawing: lines, areas and words on layers. A circuit board and a schematic are such drawings. This crate
//! holds one, says what lies under a point, and paints it into a picture. It knows nothing of windows.
//!
//! x goes to the right and y down, in millimetres.

mod draw;

pub use draw::{Look, Picture, draw};

pub type P = (f32, f32);

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A line through these points, with round ends.
    Line { points: Vec<P>, wide: f32 },
    /// What lies inside an odd number of these loops.
    Area(Vec<Vec<P>>),
    Text { at: P, text: String, high: f32, turn: f32, across: Side, up: Side },
}

/// Which side of a text its place is at.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Side {
    /// Left, or top.
    Start,
    #[default]
    Middle,
    End,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub shape: Shape,
    pub layer: u16,
    /// Its place in [`Plan::nets`]. 0 is none.
    pub net: u32,
    /// Its place in [`Plan::parts`], plus one. 0 is none.
    pub part: u32,
    /// Left and top, right and bottom.
    pub room: (P, P),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub name: String,
    pub ink: [u8; 3],
    /// Half of what is behind it can be seen through it at 0.5.
    pub cover: f32,
    pub on: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Part {
    pub name: String,
    pub value: String,
    pub form: String,
    pub at: P,
    pub room: (P, P),
    /// On the back of a board.
    pub back: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    /// Painted in this order.
    pub layers: Vec<Layer>,
    pub items: Vec<Item>,
    pub nets: Vec<String>,
    pub parts: Vec<Part>,
    pub room: (P, P),
    /// What is in the file and not in the drawing, in words.
    pub left_out: Vec<String>,
}

const NOTHING: (P, P) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));

fn grow(r: &mut (P, P), p: P, by: f32) {
    r.0 = (r.0.0.min(p.0 - by), r.0.1.min(p.1 - by));
    r.1 = (r.1.0.max(p.0 + by), r.1.1.max(p.1 + by));
}

impl Plan {
    pub fn new(layers: Vec<Layer>) -> Plan {
        Plan { layers, nets: vec![String::new()], room: NOTHING, ..Plan::default() }
    }

    pub fn add(&mut self, shape: Shape, layer: u16, net: u32, part: u32) {
        let mut room = NOTHING;
        match &shape {
            Shape::Line { points, wide } => points.iter().for_each(|p| grow(&mut room, *p, wide / 2.)),
            Shape::Area(l) => l.iter().flatten().for_each(|p| grow(&mut room, *p, 0.)),
            // Roughly: a letter is six tenths of its height wide.
            Shape::Text { at, text, high, .. } => grow(&mut room, *at, high * (0.6 * text.chars().count() as f32 + 0.5)),
        }
        if !(room.0.0 <= room.1.0 && room.0.1.is_finite() && room.1.1.is_finite()) {
            return;
        }
        // Words may reach far out, and a drawing is not made larger for them.
        if !matches!(shape, Shape::Text { .. }) {
            grow(&mut self.room, room.0, 0.);
            grow(&mut self.room, room.1, 0.);
        }
        if let Some(p) = (part as usize).checked_sub(1).and_then(|i| self.parts.get_mut(i)).filter(|_| !matches!(shape, Shape::Text { .. })) {
            if p.room == (P::default(), P::default()) {
                p.room = NOTHING;
            }
            grow(&mut p.room, room.0, 0.);
            grow(&mut p.room, room.1, 0.);
        }
        self.items.push(Item { shape, layer, net, part, room });
    }

    /// The place of a net by its name, made when it is new.
    pub fn net(&mut self, name: &str) -> u32 {
        if name.is_empty() {
            return 0;
        }
        let at = self.nets.iter().position(|n| n == name).unwrap_or_else(|| {
            self.nets.push(name.into());
            self.nets.len() - 1
        });
        at as u32
    }

    /// What lies under a point: the topmost thing within `near` of it, on the layers that are shown. A thin line
    /// wins over an area, because it is harder to hit.
    pub fn at(&self, p: P, near: f32) -> Option<usize> {
        let (mut line, mut area): (Option<(usize, u16)>, Option<(usize, u16, f32)>) = (None, None);
        for (i, t) in self.items.iter().enumerate() {
            let r = t.room;
            if !self.layers.get(t.layer as usize).is_some_and(|l| l.on) || p.0 < r.0.0 - near || p.1 < r.0.1 - near || p.0 > r.1.0 + near || p.1 > r.1.1 + near {
                continue;
            }
            match &t.shape {
                Shape::Line { points, wide } => {
                    if points.windows(2).any(|w| apart(p, w[0], w[1]) <= wide / 2. + near) && line.is_none_or(|l| t.layer >= l.1) {
                        line = Some((i, t.layer));
                    }
                }
                Shape::Area(loops) => {
                    let size = (r.1.0 - r.0.0) * (r.1.1 - r.0.1);
                    // The smaller one is the one that was meant: a pad, and not the copper around it.
                    if inside(p, loops) && area.is_none_or(|a| size < a.2 || (size == a.2 && t.layer >= a.1)) {
                        area = Some((i, t.layer, size));
                    }
                }
                Shape::Text { .. } => {}
            }
        }
        match (line, area) {
            // A pad over a line belongs to the same net most of the time, and says more.
            (Some(l), Some(a)) if a.2 < 25. && a.1 >= l.1 => Some(a.0),
            (Some(l), _) => Some(l.0),
            (None, a) => a.map(|a| a.0),
        }
    }
}

fn apart(p: P, a: P, b: P) -> f32 {
    let (d, v) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
    let t = ((d.0 * v.0 + d.1 * v.1) / (d.0 * d.0 + d.1 * d.1).max(1e-12)).clamp(0., 1.);
    (v.0 - d.0 * t).hypot(v.1 - d.1 * t)
}

fn inside(p: P, loops: &[Vec<P>]) -> bool {
    let mut odd = false;
    for l in loops {
        for (i, a) in l.iter().enumerate() {
            let b = l[(i + 1) % l.len()];
            if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
                odd = !odd;
            }
        }
    }
    odd
}

/// A circle as a loop.
pub fn circle(at: P, r: f32) -> Vec<P> {
    let n = (12. + r.abs().sqrt() * 18.).min(120.) as usize;
    (0..n).map(|i| { let a = i as f32 / n as f32 * std::f32::consts::TAU; (at.0 + r * a.cos(), at.1 + r * a.sin()) }).collect()
}

/// The points of an arc through three of them. Three in a line are a line.
pub fn arc(a: P, m: P, b: P) -> Vec<P> {
    let (ax, ay, mx, my, bx, by) = (f64::from(a.0), f64::from(a.1), f64::from(m.0), f64::from(m.1), f64::from(b.0), f64::from(b.1));
    let d = 2. * (ax * (my - by) + mx * (by - ay) + bx * (ay - my));
    if d.abs() < 1e-9 {
        return vec![a, b];
    }
    let (sa, sm, sb) = (ax * ax + ay * ay, mx * mx + my * my, bx * bx + by * by);
    let (cx, cy) = ((sa * (my - by) + sm * (by - ay) + sb * (ay - my)) / d, (sa * (bx - mx) + sm * (ax - bx) + sb * (mx - ax)) / d);
    let r = (ax - cx).hypot(ay - cy);
    let (from, mid, to) = ((ay - cy).atan2(ax - cx), (my - cy).atan2(mx - cx), (by - cy).atan2(bx - cx));
    let turn = std::f64::consts::TAU;
    let up = |x: f64| (x - from).rem_euclid(turn);
    // The way around that passes the middle point.
    let sweep = if up(mid) <= up(to) { up(to) } else { up(to) - turn };
    let n = ((sweep.abs() / 0.12) as usize).clamp(4, 120);
    (0..=n).map(|i| { let t = from + sweep * i as f64 / n as f64; ((cx + r * t.cos()) as f32, (cy + r * t.sin()) as f32) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Plan {
        let layer = |name: &str, ink| Layer { name: name.into(), ink, cover: 1., on: true };
        let mut p = Plan::new(vec![layer("back", [0, 0, 255]), layer("front", [255, 0, 0])]);
        p.parts.push(Part { name: "R1".into(), ..Part::default() });
        let gnd = p.net("GND");
        p.add(Shape::Area(vec![vec![(0., 0.), (100., 0.), (100., 50.), (0., 50.)], circle((50., 25.), 5.)]), 0, gnd, 0);
        let sig = p.net("SIG");
        p.add(Shape::Line { points: vec![(10., 10.), (40., 10.)], wide: 0.5 }, 1, sig, 0);
        p.add(Shape::Area(vec![vec![(39., 9.), (42., 9.), (42., 11.), (39., 11.)]]), 1, sig, 1);
        p.add(Shape::Text { at: (20., 40.), text: "hello".into(), high: 4., turn: 0., across: Side::Middle, up: Side::Middle }, 1, 0, 0);
        p
    }

    #[test]
    fn a_point_finds_what_a_person_meant() {
        let mut p = plan();
        let net = |p: &Plan, q| p.at(q, 0.2).map(|i| p.nets[p.items[i].net as usize].clone());
        assert_eq!(net(&p, (20., 10.1)).as_deref(), Some("SIG"), "the line over the copper");
        assert_eq!(net(&p, (80., 40.)).as_deref(), Some("GND"));
        assert_eq!(net(&p, (50., 25.)), None, "there is a hole");
        assert_eq!(p.at((41., 10.), 0.2).map(|i| p.items[i].part), Some(1));
        p.layers[1].on = false;
        assert_eq!(net(&p, (20., 10.1)).as_deref(), Some("GND"));
        assert_eq!(p.parts[0].room, ((39., 9.), (42., 11.)));
    }

    #[test]
    fn arcs_go_the_way_their_middle_says() {
        let a = arc((1., 0.), (0., 1.), (-1., 0.));
        assert!(a.iter().all(|p| (p.0.hypot(p.1) - 1.).abs() < 1e-5 && p.1 > -1e-5));
        let b = arc((1., 0.), (0., -1.), (-1., 0.));
        assert!(b.iter().all(|p| p.1 < 1e-5));
        let c = arc((1., 0.), (-1., 0.), (0., 1.));
        assert!(c.len() > a.len(), "three quarters of a circle");
        assert_eq!(arc((0., 0.), (1., 1.), (2., 2.)).len(), 2);
    }

    #[test]
    fn a_picture_has_its_layers_in_order() {
        let p = plan();
        let look = Look { at: (50., 25.), scale: 4., paper: [255, 255, 255], lit: None, font: None, inks: None };
        let pic = draw(&p, &look, 400, 200);
        let at = |x: f32, y: f32| pic.at((x * 4.) as usize, (y * 4.) as usize);
        assert_eq!(at(80., 40.), [0, 0, 255]);
        assert_eq!(at(20., 10.), [255, 0, 0]);
        assert_eq!(at(50., 25.), [255, 255, 255]);
        let lit = draw(&p, &Look { lit: Some((2, 0)), ..look }, 400, 200);
        let far = |c: [u8; 3]| c.iter().zip([0, 0, 255]).map(|(a, b)| (i32::from(*a) - b).abs()).sum::<i32>();
        assert!(far(lit.at(320, 160)) > 200, "the other net steps back");
        assert_eq!(lit.at(80, 40), [255, 0, 0]);
    }
}
