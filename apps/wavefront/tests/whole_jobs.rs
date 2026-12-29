//! Two jobs of the list of the field, each done whole from two files to the words and the exit code. All numbers are made up.
//!
//! Row 108: field of view and angular resolution over the field, against limits.
//! Row 109: display brightness and uniformity at the eye, in absolute units, over a whole map of points.
//!
//! What these jobs are not, so that the tests are not read as more: nothing is measured or traced here, the numbers are the
//! ones a person brings; a point of the map has one name (TL, C, BR), not two coordinates, and no picture of the map is drawn.
//!
//! Worked in Python, not by the Rust: 40 fL x 3.4262591 = 137.050364 cd/m2. Of the nine readings the lowest is BR and the
//! highest C (150): 112 / 150 = 74.67 %, and with BR at 100, 100 / 150 = 66.67 %.

mod common;
use common::{check, Run};

/// The result line of one requirement (the headline may name a requirement too, and is no result line).
fn result<'a>(r: &'a Run, what: &str) -> &'a str {
    r.out.lines().find(|l| ["PASS ", "FAIL ", "Not checked "].iter().any(|w| l.starts_with(w)) && l.contains(what)).unwrap_or_else(|| panic!("no result for {what:?} in:\n{}{}", r.out, r.err))
}

const VIEW: &str = "field of view, horizontal, >= 95 deg\nfield of view, vertical, >= 90 deg\nfield of view, diagonal, >= 110 deg\npixels per degree, whole field, >= 18 ppd, 5 points\n";

fn view(vertical: &str, top: Option<&str>) -> String {
    let top = top.map_or(String::new(), |t| format!("pixels per degree,,T,{t},ppd\n"));
    format!("field of view horizontal,,,96,deg\nfield of view vertical,,,{vertical},deg\nfield of view diagonal,,,112,deg\npixels per degree,,C,21.5,ppd\npixels per degree,,L,19,ppd\npixels per degree,,R,18.5,ppd\n{top}pixels per degree,,B,20,ppd\n")
}

#[test]
fn row_108_field_of_view_and_angular_resolution_over_the_field() {
    let r = check("j108a", VIEW, &view("89", Some("17.2")), &[]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let h = result(&r, "Field of view horizontal");
    assert!(h.starts_with("PASS ") && h.contains("96") && h.contains("+1"), "{h}");
    let v = result(&r, "Field of view vertical");
    assert!(v.starts_with("FAIL ") && v.contains("89") && v.contains("-1"), "{v}");
    let d = result(&r, "Field of view diagonal");
    assert!(d.starts_with("PASS ") && d.contains("112") && d.contains("+2"), "{d}");
    // The worst point of the field decides, and is named.
    let p = result(&r, "Pixels per degree");
    assert!(p.starts_with("FAIL ") && p.contains("worst 17.2 ppd at T of 5 measured points"), "{p}");
    // Everything holds.
    let r = check("j108b", VIEW, &view("91", Some("18.2")), &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // One point of the field was not measured: the four that hold do not speak for the fifth.
    let r = check("j108c", VIEW, &view("91", None), &[]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    let p = result(&r, "Pixels per degree");
    assert!(p.starts_with("Not checked ") && p.contains("4 distinct points were measured, the spec asks for 5"), "{p}");
}

const LIGHT: &str = "luminance, whole field, >= 110 cd/m2, 9 points\nluminance uniformity, min/max, >= 70 %, 9 points\nluminance, point C, 140 .. 160 cd/m2\n";

/// The map as a meter gives it: most in cd/m2, one in fL, one in nits.
fn map(bottom_right: Option<&str>) -> String {
    let br = bottom_right.map_or(String::new(), |v| format!("luminance,,BR,{v},cd/m2\n"));
    format!("luminance,,TL,120,cd/m2\nluminance,,TC,40,fL\nluminance,,TR,118,cd/m2\nluminance,,ML,130,cd/m2\nluminance,,C,150,nits\nluminance,,MR,128,cd/m2\nluminance,,BL,116,cd/m2\nluminance,,BC,132,cd/m2\n{br}")
}

#[test]
fn row_109_brightness_and_uniformity_over_the_whole_map_in_absolute_units() {
    let r = check("j109a", LIGHT, &map(Some("112")), &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let w = result(&r, "Luminance whole field");
    assert!(w.starts_with("PASS ") && w.contains("lowest 112 cd/m² at BR of 9 measured points") && w.contains("+2 cd/m²"), "{w}");
    let u = result(&r, "Luminance uniformity");
    assert!(u.starts_with("PASS ") && u.contains("at BR") && u.contains("at C") && u.contains("of 9 points") && u.contains("74.7 %"), "{u}");
    assert!(result(&r, "Luminance point C").starts_with("PASS "), "{}", r.out);
    // A dim corner fails the brightness and the uniformity, and is named.
    let r = check("j109b", LIGHT, &map(Some("100")), &[]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let w = result(&r, "Luminance whole field");
    assert!(w.starts_with("FAIL ") && w.contains("lowest 100 cd/m² at BR"), "{w}");
    let u = result(&r, "Luminance uniformity");
    assert!(u.starts_with("FAIL ") && u.contains("66.7 %"), "{u}");
    // A map with a hole in it is not the whole field.
    let r = check("j109c", LIGHT, &map(None), &[]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    for what in ["Luminance whole field", "Luminance uniformity"] {
        let l = result(&r, what);
        assert!(l.starts_with("Not checked ") && l.contains("8 distinct points were measured, the spec asks for 9"), "{l}");
    }
}
