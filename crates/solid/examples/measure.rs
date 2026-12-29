//! Prints what parts measure, one a line: name, bodies, volume in mm³, triangles, open edges, faces not drawn, seconds.
//! `cargo run --release -p quarter-solid --example measure -- FILE...`

use quarter_solid::measure::Whole;
use quarter_solid::{Shape, read};

fn main() {
    for f in std::env::args().skip(1) {
        let name = f.rsplit('/').next().unwrap_or(&f).to_string();
        let t = std::time::Instant::now();
        match std::fs::read(&f).map_err(|e| e.to_string()).and_then(|b| read(&name, &b)) {
            Ok(m) => {
                let (bodies, missing) = (m.bodies.len(), m.missing);
                let read = t.elapsed().as_secs_f64();
                let s = Shape::new(m);
                let ready = t.elapsed().as_secs_f64();
                let found = quarter_solid::holes(&s).len();
                eprintln!("read {read:.2}, ready {ready:.2}, {found} kinds of holes {:.2}", t.elapsed().as_secs_f64());
                let v = Whole::of(&s).volume;
                println!("{name}\t{bodies}\t{:.4}\t{}\t{}\t{missing}\t{:.2}", v.unwrap_or(0.), s.model.faces.len(), s.loose, t.elapsed().as_secs_f64());
            }
            Err(e) => println!("{name}\tREFUSED\t{e}"),
        }
    }
}
