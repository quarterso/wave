//! `wave edge PICTURE, regions REGIONS.csv`: nine edges of one picture in one run, through the real program.

mod common;
#[path = "common/drawn.rs"]
mod drawn;
use common::{wavefront, Dir, Run};
use drawn::Drawn;

// Nine published MTF50 in cy/px, and what was published for their groups (https://docs.imatest.com/docs/sfr_multiroiplot): centre 0.2890, part way mean 0.2829
// and minimum 0.2566, corner mean 0.2241 and minimum 0.1871, weighted mean 0.2786 cy/px and 1444.3 LW/PH with the weights 1, 0.75 and 0.25 and 2592 lines.
// By hand (0.2890 + 0.75 x 0.2829 + 0.25 x 0.2241) / 2 = 0.2786. The edges are drawn with these MTF50; the published picture is not here.
const NINE: [(&str, &str, usize, usize, f64); 9] = [
    ("C1", "centre", 1, 1, 0.2890),
    ("P1", "part way", 1, 0, 0.2938),
    ("P2", "part way", 0, 1, 0.2566),
    ("P3", "part way", 2, 1, 0.2821),
    ("P4", "part way", 1, 2, 0.2993),
    ("K1", "corner", 0, 0, 0.1884),
    ("K2", "corner", 2, 0, 0.1871),
    ("K3", "corner", 0, 2, 0.2191),
    ("K4", "corner", 2, 2, 0.3017),
];

/// The picture of 300 x 300 pixels, without the edges named in `flat`.
fn picture(d: &Dir, flat: &str) -> String {
    let mut p = Drawn::grey(300, 300);
    for (name, _, i, j, f) in NINE {
        if name != flat {
            p.edge([100 * i, 100 * j, 100, 100], f);
        }
    }
    p.save(&d.0.join("nine.png"))
}

fn list(d: &Dir, group: bool) -> String {
    let mut t = if group { "name,x,y,width,height,group\n".to_string() } else { "name,x,y,width,height\n".to_string() };
    for (name, g, i, j, _) in NINE {
        t += &format!("{name},{},{},100,100{}\n", 100 * i, 100 * j, if group { format!(",{g}") } else { String::new() });
    }
    d.file("regions.csv", &t)
}

fn go(picture: &str, list: &str, line: &str) -> Run {
    wavefront(&["edge", picture, &format!("regions {list}, linear{line}")])
}

/// The number after a word in one line.
fn after(line: &str, word: &str) -> f64 {
    line.split(word).nth(1).unwrap_or_else(|| panic!("no {word} in {line}")).trim().split(' ').next().unwrap().parse().unwrap()
}

#[test]
fn nine_edges_give_the_published_group_means() {
    let d = Dir::new("regions-nine");
    let (p, l) = (picture(&d, ""), list(&d, true));
    let r = go(&p, &l, ", picture height 2592 px");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    for (line, word, want) in [
        ("Region K2:", "MTF50", 0.1871),
        ("Group centre:", "Mean MTF50", 0.2890),
        ("Group part way:", "Mean MTF50", 0.2829),
        ("Group part way:", "Minimum MTF50", 0.2566),
        ("Group corner:", "Mean MTF50", 0.2241),
        ("Group corner:", "Minimum MTF50", 0.1871),
        ("Weighted mean:", "MTF50", 0.2786),
    ] {
        let v = after(r.line(line), word);
        assert!((v - want).abs() < 0.002, "{line} {word} is {v} and not {want}: {}", r.out);
    }
    let w = r.line("Weighted mean:");
    let lines: f64 = w.split(" LW/PH").next().unwrap().rsplit(' ').next().unwrap().parse().unwrap();
    assert!((lines - 1444.3).abs() < 10., "{w}");
    // 0.1871 / 0.3017 = 0.620.
    assert!((after(&r.line("Minimum over maximum:").replace(',', " "), "MTF50") - 0.620).abs() < 0.01, "{}", r.out);
}

#[test]
fn limits_hold_for_each_region_for_groups_and_for_the_weighted_mean() {
    let d = Dir::new("regions-limits");
    let (p, l) = (picture(&d, ""), list(&d, true));
    let good = ", picture height 2592 px, centre mean mtf50 >= 0.27 cy/px, part way mean mtf50 >= 0.27 cy/px, corner mean mtf50 >= 0.21 cy/px, corner minimum mtf50 >= 0.17 cy/px, \
        weighted mean mtf50 >= 1390 LW/PH, min over max mtf50 >= 0.5, region C1 mtf50 >= 0.27 cy/px, mtf 0.1 cy/px >= 0.5";
    let r = go(&p, &l, good);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // Seven limits on one thing each, and one on nine regions.
    assert_eq!(r.out.lines().filter(|l| l.starts_with("PASS ")).count(), 16, "{}", r.out);
    assert!(r.out.contains("PASS weighted mean MTF50: ") && r.out.contains("against >= 1390 LW/PH"), "{}", r.out);
    // What must not pass: the corner mean of 0.2241 against 0.25, and two regions of nine under 0.2.
    let r = go(&p, &l, ", corner mean mtf50 >= 0.25 cy/px, centre mean mtf50 >= 0.27 cy/px");
    assert!(r.code == 3 && r.out.contains("FAIL corner mean MTF50: ") && r.out.contains("PASS centre mean MTF50: "), "{}{}", r.out, r.err);
    let r = go(&p, &l, ", mtf50 >= 0.2 cy/px");
    assert!(r.code == 3 && r.out.lines().filter(|l| l.starts_with("FAIL region ")).count() == 2, "{}{}", r.out, r.err);
    assert!(r.out.contains("FAIL region K1 MTF50") && r.out.contains("FAIL region K2 MTF50") && r.out.contains("PASS region P1 MTF50"), "{}", r.out);
}

// The middle of a side tile lies 100 of 212.1 pixels out, 47.1 %, and that of a corner tile 141.4 of 212.1, 66.7 %.
#[test]
fn the_place_in_the_picture_gives_the_group() {
    let d = Dir::new("regions-place");
    let (p, l) = (picture(&d, ""), list(&d, false));
    let r = go(&p, &l, "");
    assert!(r.line("Region C1:").contains("centre, 0.0 % out"), "{}{}", r.out, r.err);
    assert!(r.line("Region P3:").contains("part way, 47.1 % out"), "{}", r.out);
    // Nine tiles that fill the picture have no middle beyond 75 %, so without other borders there is no corner.
    assert!(r.line("Region K1:").contains("part way, 66.7 % out") && !r.out.contains("Group corner"), "{}", r.out);
    let r = go(&p, &l, ", borders 30 60 %");
    assert!(r.line("Region K1:").contains("corner, 66.7 % out"), "{}{}", r.out, r.err);
    assert!((after(r.line("Weighted mean:"), "MTF50") - 0.2786).abs() < 0.002, "{}", r.out);
    // With other borders the four at 47.1 % are in the centre: (0.2890 + 4 x 0.28295) / 5 = 0.2842.
    let r = go(&p, &l, ", borders 50 60 %");
    assert!((after(r.line("Group centre:"), "Mean MTF50") - 0.2842).abs() < 0.002 && !r.out.contains("Group part way"), "{}", r.out);
    // A file of 300 lines is a part of a picture of 2592: nobody knows where its middle lies.
    let r = go(&p, &l, ", picture height 2592 px");
    assert!(r.code == 2 && r.err.contains("column group"), "{}{}", r.out, r.err);
}

// One region without an edge: its group and all that is made of it are Not checked, and the run does not end with 0.
#[test]
fn a_region_without_an_edge_does_not_leave_its_group_quietly() {
    let d = Dir::new("regions-flat");
    let (p, l) = (picture(&d, "K4"), list(&d, true));
    let r = go(&p, &l, ", corner mean mtf50 >= 0.1 cy/px, weighted mean mtf50 >= 0.1 cy/px, min over max mtf50 >= 0.1, centre mean mtf50 >= 0.2 cy/px");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    for open in ["Not checked corner mean MTF50: region K4 has no MTF", "Not checked weighted mean MTF50:", "Not checked min over max MTF50:", "Not checked region K4: no MTF"] {
        assert!(r.out.contains(open), "{open}: {}", r.out);
    }
    assert!(r.out.contains("PASS centre mean MTF50"), "{}", r.out);
    // Also when no limit asks for it.
    assert_eq!(go(&p, &l, ", centre mean mtf50 >= 0.2 cy/px").code, 5);
    // A group that nobody measured is no PASS.
    let one = d.file("one.csv", "name,x,y,width,height,group\nC1,100,100,100,100,centre\n");
    let r = go(&p, &one, ", corner mean mtf50 >= 0.1 cy/px");
    assert!(r.code == 5 && r.out.contains("no region lies in the group corner"), "{}{}", r.out, r.err);
}

#[test]
fn a_list_that_cannot_be_read_is_refused() {
    let d = Dir::new("regions-bad");
    let p = picture(&d, "");
    for (text, why) in [
        ("name,x,y,width,height\nA,250,0,100,100\n", "outside the picture"),
        ("name,x,y,width,height\nA,0,0,100,100\na,0,0,100,100\n", "a name of its own"),
        ("name,x,y,width,height\nA,0.5,0,100,100\n", "whole number of pixels"),
        ("name,x,y,width\nA,0,0,100\n", "no height column"),
        ("name,x,y,width,height,group\nA,0,0,100,100,middle\n", "is no group"),
    ] {
        let r = go(&p, &d.file("bad.csv", text), "");
        assert!(r.code == 2 && r.err.contains(why), "{why}: {}{}", r.out, r.err);
    }
    let l = list(&d, true);
    for wrong in [", area 0 0 100 100", ", region Z9 mtf50 >= 0.2 cy/px", ", corner mtf50 >= 0.2 cy/px", ", min over max mtf50 >= 0.5 cy/px", ", weights 1 1", ", borders 80 20 %"] {
        assert_eq!(go(&p, &l, wrong).code, 2, "{wrong}");
    }
    // A last line without its end may be cut, so the list as a whole is no PASS.
    let cut = d.file("cut.csv", "name,x,y,width,height\nC1,100,100,100,100\nP1,100,0,100,1");
    let r = go(&p, &cut, ", mtf50 >= 0.2 cy/px");
    assert!(r.code == 5 && r.out.contains("may be cut"), "{}{}", r.out, r.err);
}
