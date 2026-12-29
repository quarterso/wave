//! `wave edge 1.png 2.png 3.png, ...`: several pictures of one unit, through the real program. Every picture is drawn, and its MTF is known by formula. No
//! picture of a real camera is here.

mod common;
#[path = "common/drawn.rs"]
mod drawn;
use common::{wavefront, Dir, Run};
use drawn::Drawn;

/// One edge of 100 x 100 pixels in each picture: 1.png, 2.png and so on.
fn pictures(d: &Dir, mtf50: &[f64]) -> Vec<String> {
    mtf50
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let mut p = Drawn::grey(100, 100);
            p.edge([0, 0, 100, 100], *f);
            p.save(&d.0.join(format!("{}.png", i + 1)))
        })
        .collect()
}

fn go(files: &[String], more: &[&str]) -> Run {
    let words: Vec<&str> = std::iter::once("edge").chain(files.iter().map(String::as_str)).chain(more.iter().copied()).collect();
    wavefront(&words)
}

/// The three numbers of "MTF50 of the edge: 0.2498 cy/px, 0.2267 to 0.2768 cy/px with its doubt".
fn half(out: &str) -> [f64; 3] {
    let l = out.lines().find(|l| l.starts_with("MTF50 of the edge: ")).unwrap_or_else(|| panic!("no MTF50 in {out}"));
    let n: Vec<f64> = l.split(": ").nth(1).unwrap().split([' ', ',']).filter_map(|w| w.parse().ok()).collect();
    [n[0], n[1], n[2]]
}

// By formula. The MTF of a Gaussian blur is exp(-ln 2 (f / MTF50)^2). For the three values 0.24, 0.25 and 0.26 their mean m(f) is 0.5 at 0.2498 cy/px. With their
// standard deviation s(f), Student's t of 4.303 for three values and 0.01 for the method, m - root((4.303 s / root 3)^2 + 0.01^2) is 0.5 at 0.2267 and the same
// with + at 0.2768. Worked out in Python. One picture of 0.25 alone reads from 0.2464 to 0.2536.
#[test]
fn how_much_three_pictures_differ_is_in_the_doubt() {
    let d = Dir::new("repeats-three");
    let files = pictures(&d, &[0.24, 0.25, 0.26]);
    let r = go(&files, &["whole picture, linear"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    for (got, want) in half(&r.out).iter().zip([0.2498, 0.2267, 0.2768]) {
        assert!((got - want).abs() < 0.002, "{got} is not {want}: {}", r.out);
    }
    let one = go(&files[1..2], &["whole picture, linear"]);
    for (got, want) in half(&one.out).iter().zip([0.25, 0.2464, 0.2536]) {
        assert!((got - want).abs() < 0.002, "{got} is not {want}: {}", one.out);
    }
    // Each picture is named with its own number.
    for (name, want) in [("1.png", 0.24), ("2.png", 0.25), ("3.png", 0.26)] {
        let v: f64 = r.line(&format!("Picture {name}: MTF50 ")).split(' ').nth(3).unwrap().parse().unwrap();
        assert!((v - want).abs() < 0.002, "{}", r.out);
    }
    // 0.235 holds in each picture alone, and the three differ too much to say it of the camera.
    for f in &files {
        assert_eq!(go(std::slice::from_ref(f), &["whole picture, linear, mtf50 >= 0.235 cy/px"]).code, 0, "{f}");
    }
    let r = go(&files, &["whole picture, linear, mtf50 >= 0.235 cy/px"]);
    assert!(r.code == 5 && r.out.contains("Too close to call"), "{}{}", r.out, r.err);
    // An ordinary limit has its answer.
    let r = go(&files, &["whole picture, linear, mtf50 >= 0.22 cy/px"]);
    assert!(r.code == 0 && r.out.contains("PASS MTF50") && r.out.contains("in 3 pictures"), "{}{}", r.out, r.err);
    let r = go(&files, &["whole picture, linear, mtf50 >= 0.29 cy/px"]);
    assert!(r.code == 3 && r.out.contains("FAIL MTF50"), "{}{}", r.out, r.err);
}

// What must not pass: five sharp pictures and one that is out of focus. By the formula above the mean is 0.2886 and reaches from 0.2614 to 0.3191, over the limit
// of 0.25, and the sixth picture alone has 0.24.
#[test]
fn one_soft_picture_is_not_lost_in_the_mean() {
    let d = Dir::new("repeats-soft");
    let files = pictures(&d, &[0.298, 0.299, 0.300, 0.301, 0.302, 0.24]);
    let line = "whole picture, linear, mtf50 >= 0.25 cy/px";
    let r = go(&files, &[line]);
    assert!(r.code == 5 && r.line("Not checked MTF50").contains("6.png alone fails") && !r.out.contains("PASS"), "{}{}", r.out, r.err);
    let r = go(&files[..5], &[line]);
    assert!(r.code == 0 && r.out.contains("PASS MTF50"), "{}{}", r.out, r.err);
    // The same in a list of regions, and for a group.
    let list = d.file("r.csv", "name,x,y,width,height,group\nC,0,0,100,100,centre\n");
    let r = go(&files, &[&format!("regions {list}, linear, centre mean mtf50 >= 0.25 cy/px, mtf50 >= 0.25 cy/px")]);
    assert!(r.code == 5 && r.out.matches("6.png alone fails").count() == 2 && !r.out.contains("PASS"), "{}{}", r.out, r.err);
}

// The same with two lone pixels in the soft picture, whose MTF50 is 0.25 by formula. With all its pixels it reads up to 0.2538 and fails 0.255 alone. With the two left
// out it reads up to 0.2606, which is too close to call. That must not make a PASS of the mean, which reads 0.2908 and 0.2636 at the least. By a copy of the method in Python.
#[test]
fn a_soft_picture_with_a_lone_pixel_is_not_lost_in_the_mean() {
    let d = Dir::new("repeats-lone");
    let mut files = pictures(&d, &[0.298, 0.299, 0.300, 0.301, 0.302]);
    let mut p = Drawn::grey(100, 100);
    p.edge([0, 0, 100, 100], 0.25);
    p.v[50 * 100 + 50] = 0.;
    p.v[20 * 100 + 48] = 1.;
    files.push(p.save(&d.0.join("6.png")));
    let line = "whole picture, linear, mtf50 >= 0.255 cy/px";
    let r = go(&files[5..], &[line]);
    assert!(r.code == 5 && r.out.contains("Too close to call") && r.out.contains("2 pixels in or beside the rise of the edge were left out"), "{}{}", r.out, r.err);
    let r = go(&files, &[line]);
    assert!(r.code == 5 && r.line("Not checked MTF50").contains("6.png alone can fail") && !r.out.contains("PASS"), "{}{}", r.out, r.err);
    // Far from the limit the mean has its answer.
    let r = go(&files, &["whole picture, linear, mtf50 >= 0.2 cy/px"]);
    assert!(r.code == 0 && r.out.contains("PASS MTF50") && r.out.contains("Warning: in 6.png 2 pixels in or beside"), "{}{}", r.out, r.err);
}

/// A centre and two corners in one picture, and a tile without an edge when `lost`.
fn field(d: &Dir, name: &str, three: [f64; 3], lost: bool) -> String {
    let mut p = Drawn::grey(300, 100);
    for (i, f) in three.iter().enumerate().take(if lost { 2 } else { 3 }) {
        p.edge([100 * i, 0, 100, 100], *f);
    }
    p.save(&d.0.join(name))
}

const LIST: &str = "name,x,y,width,height,group\nC,0,0,100,100,centre\nK1,100,0,100,100,corner\nK2,200,0,100,100,corner\n";

// By hand. The corner means are (0.20 + 0.18) / 2 = 0.19, 0.20 and 0.21: mean 0.20, standard deviation 0.01. The weighted means with the weights 1 and 0.25 are
// (0.29 + 0.25 x 0.19) / 1.25 = 0.27, 0.28 and 0.29.
#[test]
fn the_page_has_every_picture_with_the_mean_and_the_deviation() {
    let d = Dir::new("repeats-page");
    let files: Vec<String> = [("1.png", [0.29, 0.20, 0.18]), ("2.png", [0.30, 0.21, 0.19]), ("3.png", [0.31, 0.22, 0.20])].into_iter().map(|(n, f)| field(&d, n, f, false)).collect();
    let list = d.file("regions.csv", LIST);
    let to = |name: &str| d.0.join(name).to_string_lossy().into_owned();
    let (page, book) = (to("report.html"), to("report.xlsx"));
    let line = format!("regions {list}, linear, unit 0042, centre mean mtf50 >= 0.26 cy/px, corner mean mtf50 >= 0.16 cy/px");
    let r = go(&files, &[&line, "--to", &page, "--to", &book]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("Unit 0042. 3 regions in 3 pictures of 300 x 100 pixels."), "{}", r.out);
    let text = std::fs::read_to_string(&page).unwrap();
    for f in files.iter().chain([&list]) {
        assert!(text.contains(&quarter_report::sha256_file(std::path::Path::new(f)).unwrap()), "{f}");
    }
    assert!(text.contains("the first of 3 pictures, 1.png") && text.contains("Sharpness of unit 0042: 3 pictures"), "{text}");
    assert_eq!((text.matches("good\">PASS").count(), text.matches("bad\">FAIL").count()), (2, 0));
    let table = text.split("<h2>Pictures</h2>").nth(1).unwrap().split("</table>").next().unwrap();
    let row = |name: &str| -> Vec<f64> { table.split("<tr>").find(|r| r.contains(&format!(">{name}<"))).unwrap_or_else(|| panic!("no {name} in {table}")).split(['<', '>']).filter_map(|w| w.trim().parse().ok()).collect() };
    // Lowest, centre, corner and weighted. No region lies part way, so there is no number for it.
    for (name, want) in [("1.png", [0.18, 0.29, 0.19, 0.27]), ("Mean", [0.19, 0.30, 0.20, 0.28]), ("Standard deviation", [0.01; 4])] {
        let got = row(name);
        assert!(got.len() == 4 && got.iter().zip(want).all(|(g, w)| (g - w).abs() < 0.002), "{name}: {got:?}");
    }
    assert!(std::fs::read(&book).unwrap().starts_with(b"PK"));
    // The corner mean reaches up to 0.227 by the formula of the first test, so 0.24 fails.
    let r = go(&files, &[&format!("regions {list}, linear, centre mean mtf50 >= 0.26 cy/px, corner mean mtf50 >= 0.24 cy/px")]);
    assert!(r.code == 3 && r.out.contains("FAIL corner mean MTF50") && r.out.contains("PASS centre mean MTF50"), "{}{}", r.out, r.err);
}

#[test]
fn an_edge_that_one_picture_does_not_have_is_not_checked() {
    let d = Dir::new("repeats-lost");
    let files = [field(&d, "1.png", [0.30, 0.25, 0.24], false), field(&d, "2.png", [0.31, 0.26, 0.24], true), field(&d, "3.png", [0.30, 0.26, 0.25], false)];
    let list = d.file("regions.csv", LIST);
    let r = go(&files, &[&format!("regions {list}, linear, corner mean mtf50 >= 0.1 cy/px, centre mean mtf50 >= 0.2 cy/px")]);
    assert!(r.code == 5 && r.line("Not checked region K2").contains("in 2.png "), "{}{}", r.out, r.err);
    assert!(r.out.contains("Not checked corner mean MTF50") && r.out.contains("PASS centre mean MTF50"), "{}", r.out);
    // One edge, with a limit and without one.
    for line in ["area 200 0 100 100, linear, mtf50 >= 0.1 cy/px", "area 200 0 100 100, linear"] {
        let r = go(&files, &[line]);
        assert!(r.code == 5 && r.line("Not checked ").contains("in 2.png ") && !r.out.contains("PASS"), "{}{}", r.out, r.err);
    }
}

/// Four dark squares, or three.
fn chart(d: &Dir, name: &str, mtf50: f64, count: usize) -> String {
    let mut p = Drawn::grey(1000, 600);
    p.v.fill(0.8);
    for (x, y) in [(300., 200.), (700., 200.), (300., 400.), (700., 400.)].into_iter().take(count) {
        p.square((x, y), 110., 5., mtf50);
    }
    p.save(&d.0.join(name))
}

#[test]
fn a_square_that_one_picture_misses_is_not_checked() {
    let d = Dir::new("repeats-chart");
    let (a, b) = (chart(&d, "a.png", 0.300, 4), chart(&d, "b.png", 0.301, 4));
    let line = "find 4 squares, linear, mtf50 >= 0.2 cy/px";
    let r = go(&[a.clone(), b], &[line]);
    assert!(r.code == 0 && r.out.lines().filter(|l| l.starts_with("PASS region ")).count() == 16, "{}{}", r.out, r.err);
    let r = go(&[a.clone(), chart(&d, "c.png", 0.302, 3)], &[line]);
    assert!(r.code == 5 && r.out.contains("c.png: 3 squares were found and 4 were typed") && r.out.contains("in c.png no region with this name was found"), "{}{}", r.out, r.err);
    // The camera was moved by 150 pixels: as many squares with the same names, and the areas are 77 pixels at the most, so none is the same edge.
    let mut p = Drawn::grey(1000, 600);
    p.v.fill(0.8);
    for at in [(450., 200.), (850., 200.), (450., 400.), (850., 400.)] {
        p.square(at, 110., 5., 0.302);
    }
    let r = go(&[a, p.save(&d.0.join("d.png"))], &[line]);
    assert!(r.code == 5 && r.out.contains("in d.png the region with this name lies somewhere else") && !r.out.contains("PASS region "), "{}{}", r.out, r.err);
}

// The same picture twice would say that nothing differs. The second file here is the first one saved again, so its SHA-256 is a different one.
#[test]
fn a_wrong_set_of_pictures_is_refused() {
    let d = Dir::new("repeats-wrong");
    let files = pictures(&d, &[0.30, 0.29]);
    let copy = d.0.join("copy.png").to_string_lossy().into_owned();
    let bytes = std::fs::read(&files[0]).unwrap();
    // A block of text before the end mark: its length, "tEXt", what it holds and its CRC-32, worked out with zlib in Python.
    let end = bytes.len() - 12;
    let again = [&bytes[..end], &[0, 0, 0, 3], b"tEXta\0b", &[220, 73, 162, 59], &bytes[end..]].concat();
    std::fs::write(&copy, again).unwrap();
    let mut wide = Drawn::grey(120, 100);
    wide.edge([0, 0, 120, 100], 0.30);
    let wide = wide.save(&d.0.join("wide.png"));
    let not_there = d.0.join("4.png").to_string_lossy().into_owned();
    for (second, why) in [(&files[0], "the same pixels"), (&copy, "copy.png has the same pixels as 1.png"), (&wide, "of the same size"), (&not_there, "4.png")] {
        let r = go(&[files[0].clone(), second.clone()], &["area 0 0 100 100, linear, mtf50 >= 0.1 cy/px"]);
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains(why), "{second}: {}{}", r.out, r.err);
    }
    // Commas between the names are read too.
    let r = wavefront(&["edge", &format!("{},", files[0]), &format!("{},", files[1]), "whole picture, linear, mtf50 >= 0.1 cy/px"]);
    assert!(r.code == 0 && r.out.contains("in 2 pictures"), "{}{}", r.out, r.err);
}
