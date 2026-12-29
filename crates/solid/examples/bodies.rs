//! Prints each body of a part: name, volume in mm³ (0 when it does not close), open edges.

use quarter_solid::measure::Whole;
use quarter_solid::{Body, Model, Shape, read};

fn main() {
    for f in std::env::args().skip(1) {
        let Some(m) = std::fs::read(&f).ok().and_then(|b| read(&f, &b).ok()) else { continue };
        for b in &m.bodies {
            let one = Model { points: m.points.clone(), faces: m.faces[b.faces.clone()].to_vec(), bodies: vec![Body { faces: 0..b.faces.len(), ..b.clone() }], ..Model::default() };
            let s = Shape::new(one);
            println!("{}\t{:.4}\t{}", b.name, Whole::of(&s).volume.unwrap_or(0.), s.loose);
            if std::env::var_os("GAPS").is_some() {
                s.edges.iter().filter(|e| e.open).take(12).for_each(|e| println!("\t\t{:?} {:?}", e.a, e.b));
            }
        }
    }
}
