//! Prints the faces of the first solid of a STEP file: number, kind, area in mm², pieces of edges that are not there.

fn main() {
    for f in std::env::args().skip(1) {
        let text = std::fs::read(&f).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        for (id, kind, area, gone) in quarter_solid::step::faces(&text).unwrap_or_default() {
            println!("{id}\t{kind}\t{}\t{gone}", area.map_or("none".into(), |a| format!("{a:.5}")));
        }
    }
}
