//! `wave edge FOLDER, units 4, ...`: many units against the same limits, through the real program. Every edge has a known MTF50 by formula.

mod common;
#[path = "common/drawn.rs"]
mod drawn;
use std::io::Read;

use common::{wavefront, Dir, Run};
use drawn::Drawn;

/// One edge of 100 x 100 pixels for each unit.
fn unit(d: &Dir, name: &str, mtf50: f64) {
    let mut p = Drawn::grey(100, 100);
    p.edge([0, 0, 100, 100], mtf50);
    p.save(&d.0.join(name));
}

fn go(d: &Dir, line: &str) -> Run {
    wavefront(&["edge", d.0.to_str().unwrap(), line])
}

/// The words before the first colon of each line about a unit, in their order.
fn order(r: &Run) -> Vec<String> {
    r.out.lines().filter(|l| ["PASS ", "FAIL ", "Not checked "].iter().any(|w| l.starts_with(w))).map(|l| l.split(": ").next().unwrap().to_string()).collect()
}

const LINE: &str = "whole picture, linear, mtf50 >= 0.2 cy/px";

#[test]
fn a_good_lot_passes_with_the_least_margin_first() {
    let d = Dir::new("lot-good");
    for (name, f) in [("SN1.png", 0.30), ("SN2.png", 0.24), ("SN3.png", 0.27)] {
        unit(&d, name, f);
    }
    d.file("notes.txt", "made on Monday\n");
    let r = go(&d, &format!("units 3, {LINE}"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("3 units: no unit failed.") && r.out.contains("no picture: notes.txt"), "{}", r.out);
    assert_eq!(order(&r), ["PASS unit SN2", "PASS unit SN3", "PASS unit SN1"]);
    // Without the number of units the lot still has its answer, with a note.
    let r = go(&d, LINE);
    assert!(r.code == 0 && r.out.contains("type units 24"), "{}{}", r.out, r.err);
    // Without a limit there are numbers and no PASS.
    let r = go(&d, "whole picture, linear");
    assert!(r.code == 0 && r.out.contains("no limit was typed") && !r.out.contains("PASS"), "{}{}", r.out, r.err);
    let v: f64 = r.line("Unit SN2: ").split("MTF50 ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
    assert!((v - 0.24).abs() < 0.002, "{}", r.out);
}

// One unit at 0.18 under a limit of 0.2, one farther under it, and a page and a workbook that say the same. By hand: the mean of 0.30, 0.24, 0.18 and 0.12 is
// 0.21, and their standard deviation is the root of (0.09^2 + 0.03^2 + 0.03^2 + 0.09^2) / 3 = 0.0775.
#[test]
fn units_that_fail_stand_first_and_the_page_says_the_same() {
    let d = Dir::new("lot-bad");
    for (name, f) in [("A1.png", 0.30), ("A2.png", 0.18), ("A3.png", 0.24), ("A4.png", 0.12)] {
        unit(&d, name, f);
    }
    let out = Dir::new("lot-bad-out");
    let to = |name: &str| out.0.join(name).to_string_lossy().into_owned();
    let (page, book) = (to("lot.html"), to("lot.xlsx"));
    let r = wavefront(&["edge", d.0.to_str().unwrap(), &format!("units 4, {LINE}"), "--to", &page, "--to", &book]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert_eq!(order(&r), ["FAIL unit A4", "FAIL unit A2", "PASS unit A3", "PASS unit A1"]);
    assert!(r.out.starts_with("2 of 4 units failed."), "{}", r.out);
    let text = std::fs::read_to_string(&page).unwrap();
    assert!(text.contains("2 of 4 units failed") && text.contains("<h2>Units</h2>") && text.contains("<h2>What failed or was not checked</h2>") && text.contains("Released by"), "{text}");
    assert_eq!((text.matches("bad\">FAIL").count(), text.matches("good\">PASS").count()), (2, 2));
    let row = text.split("<h2>Over the lot</h2>").nth(1).unwrap().split("</table>").next().unwrap();
    let numbers: Vec<f64> = row.split(" cy/px").filter_map(|s| s.rsplit(['>', ' ']).next().and_then(|w| w.parse().ok())).collect();
    assert_eq!(numbers.len(), 4, "{row}");
    for (got, want) in numbers.iter().zip([0.12, 0.21, 0.30, 0.0775]) {
        assert!((got - want).abs() < 0.002, "{numbers:?}");
    }
    for name in ["A1.png", "A4.png"] {
        assert!(text.contains(&quarter_report::sha256_file(&d.0.join(name)).unwrap()), "{name}");
    }
    // The workbook has a sheet with every limit.
    let mut z = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut names = String::new();
    z.by_name("xl/workbook.xml").unwrap().read_to_string(&mut names).unwrap();
    assert!(names.contains("name=\"Units\"") && names.contains("name=\"Every limit\"") && names.contains("name=\"Over the lot\""), "{names}");
}

// What must not pass: each of these units could be a bad one.
#[test]
fn a_unit_that_was_not_measured_is_not_checked() {
    let d = Dir::new("lot-open");
    unit(&d, "B1.png", 0.30);
    unit(&d, "B2.png", 0.28);
    let line = format!("units 2, {LINE}");
    assert_eq!(go(&d, &line).code, 0);
    // A file cut short.
    let whole = std::fs::read(d.0.join("B1.png")).unwrap();
    let cut = d.0.join("B3.png");
    std::fs::write(&cut, &whole[..whole.len() / 2]).unwrap();
    let r = go(&d, &format!("units 3, {LINE}"));
    assert!(r.code == 5 && order(&r)[0] == "Not checked unit B3" && r.out.starts_with("1 of 3 units not checked, none failed."), "{}{}", r.out, r.err);
    // The same picture under two names: nobody knows which unit was not measured.
    std::fs::copy(d.0.join("B1.png"), &cut).unwrap();
    let r = go(&d, &format!("units 3, {LINE}"));
    assert!(r.code == 5 && r.out.contains("the same file as that of B1") && r.out.contains("the same file as that of B3"), "{}{}", r.out, r.err);
    std::fs::remove_file(&cut).unwrap();
    // A raw file that nobody saved as a picture.
    let raw = d.file("B4.dng", "raw");
    let r = go(&d, &format!("units 3, {LINE}"));
    assert!(r.code == 5 && r.out.contains("Not checked unit B4.dng"), "{}{}", r.out, r.err);
    std::fs::remove_file(raw).unwrap();
    // A unit is missing.
    let r = go(&d, &format!("units 3, {LINE}"));
    assert!(r.code == 5 && r.out.contains("2 units lie in the folder and 3 were typed"), "{}{}", r.out, r.err);
    // With an area, a picture of another size may show something else there.
    let mut p = Drawn::grey(120, 100);
    p.edge([0, 0, 100, 100], 0.26);
    p.save(&d.0.join("B5.png"));
    let r = go(&d, "units 3, area 0 0 100 100, linear, mtf50 >= 0.2 cy/px");
    assert!(r.code == 5 && r.out.contains("Not checked unit B5") && r.out.contains("120 x 100 pixels"), "{}{}", r.out, r.err);
}

// What must not leave quietly: a picture whose name ends in another way than usual.
#[test]
fn a_picture_with_another_ending_is_a_unit_too() {
    let d = Dir::new("lot-endings");
    for (name, f) in [("SN1.png", 0.30), ("SN2.png", 0.28), ("SN3.png", 0.26)] {
        unit(&d, name, f);
    }
    // What lies beside pictures and is none stays without harm, and so does a raw file or a copy that belongs to one of them.
    for name in ["notes.txt", "SN1.xmp", "SN2.pef", "report.pdf"] {
        d.file(name, "words\n");
    }
    std::fs::copy(d.0.join("SN1.png"), d.0.join("SN1.png.bak")).unwrap();
    let r = go(&d, LINE);
    assert!(r.code == 0 && r.out.starts_with("3 units: no unit failed.") && r.out.contains("no picture: SN1.xmp, notes.txt, report.pdf"), "{}{}", r.out, r.err);
    // A JPEG that was saved as .jfif is a unit. This one is in colour and no channel was typed, so it is Not checked. Below it is read.
    let jpeg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/edge-420.jpg");
    for name in ["SN7.jfif", "SN7.JPE"] {
        std::fs::copy(&jpeg, d.0.join(name)).unwrap();
        let r = go(&d, LINE);
        assert!(r.code == 5 && order(&r)[0] == "Not checked unit SN7" && r.out.starts_with("1 of 4 units not checked"), "{name}: {}{}", r.out, r.err);
        std::fs::remove_file(d.0.join(name)).unwrap();
    }
    let alone = Dir::new("lot-jfif");
    std::fs::copy(&jpeg, alone.0.join("SN7.jfif")).unwrap();
    let r = go(&alone, "units 1, area 60 20 100 100, srgb, channel luminance, mtf50 >= 0.22 cy/px");
    assert!(r.code == 0 && order(&r) == ["PASS unit SN7"], "{}{}", r.out, r.err);
    // Kinds that are not read: by the ending, and by the first bytes when the ending says nothing.
    for name in ["SN7.pef", "SN7.srw", "SN7.x3f", "SN7.3fr", "SN7.iiq", "SN7.jxl", "SN7.avif", "SN7"] {
        let one = d.0.join(name);
        std::fs::copy(&jpeg, &one).unwrap();
        let r = go(&d, LINE);
        assert!(r.code == 5 && order(&r)[0] == format!("Not checked unit {name}") && r.out.starts_with("1 of 4 units not checked"), "{name}: {}{}", r.out, r.err);
        std::fs::remove_file(one).unwrap();
    }
}

// SN2 has two pictures and SN3 has none. Three pictures are not three units.
#[test]
fn two_pictures_of_one_unit_do_not_stand_for_a_missing_one() {
    let d = Dir::new("lot-twice");
    unit(&d, "SN1.png", 0.30);
    unit(&d, "SN2.png", 0.28);
    std::fs::copy(d.0.join("SN2.png"), d.0.join("SN2.tif")).unwrap();
    let r = go(&d, &format!("units 3, {LINE}"));
    assert!(r.code == 5 && r.out.contains("3 pictures of 2 units lie in the folder and 3 units were typed"), "{}{}", r.out, r.err);
    // With the right number both pictures are held, and the lot has its answer.
    let r = go(&d, &format!("units 2, {LINE}"));
    assert!(r.code == 0 && r.out.starts_with("3 pictures of 2 units: no unit failed."), "{}{}", r.out, r.err);
    assert_eq!(order(&r).len(), 3);
}

// The picture of SN1 saved again for SN2, in 8 bit and in 16: another file with the same pixels.
#[test]
fn a_picture_that_was_saved_again_is_the_same_picture() {
    let d = Dir::new("lot-again");
    let mut p = Drawn::grey(100, 100);
    p.edge([0, 0, 100, 100], 0.30);
    let eight: Vec<u8> = p.v.iter().map(|v| (v * 255.).round() as u8).collect();
    let sixteen: Vec<u8> = eight.iter().flat_map(|v| [*v, *v]).collect();
    for (name, depth, bytes) in [("SN1.png", png::BitDepth::Eight, &eight), ("SN2.png", png::BitDepth::Sixteen, &sixteen)] {
        let mut e = png::Encoder::new(std::fs::File::create(d.0.join(name)).unwrap(), 100, 100);
        e.set_color(png::ColorType::Grayscale);
        e.set_depth(depth);
        e.write_header().unwrap().write_image_data(bytes).unwrap();
    }
    let r = go(&d, &format!("units 2, {LINE}"));
    assert!(r.code == 5 && r.out.contains("the same pixels as the picture of SN1") && r.out.contains("the same pixels as the picture of SN2"), "{}{}", r.out, r.err);
    unit(&d, "SN2.png", 0.29);
    let r = go(&d, &format!("units 2, {LINE}"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

// The second tray of the lot lies in a folder of its own.
#[test]
fn a_folder_with_more_pictures_is_told() {
    let d = Dir::new("lot-trays");
    unit(&d, "SN1.png", 0.30);
    unit(&d, "SN2.png", 0.28);
    // An older picture of a unit that is there, and a folder without a picture, are no obstacle.
    for name in ["old", "words"] {
        std::fs::create_dir(d.0.join(name)).unwrap();
    }
    unit(&d, "old/SN1.png", 0.10);
    d.file("words/notes.txt", "made on Monday\n");
    let r = go(&d, LINE);
    assert!(r.code == 0 && r.out.contains("old (a folder, whose files were not read)"), "{}{}", r.out, r.err);
    std::fs::create_dir(d.0.join("tray 2")).unwrap();
    unit(&d, "tray 2/SN7.png", 0.10);
    let r = go(&d, LINE);
    assert!(r.code == 5 && r.line("Not checked folder tray 2").contains("SN7.png"), "{}{}", r.out, r.err);
    // The number says whether the lot is whole.
    assert_eq!(go(&d, &format!("units 2, {LINE}")).code, 0);
    assert_eq!(go(&d, &format!("units 3, {LINE}")).code, 5);
}

// A bad unit where Wave does not look: the folder c is the fourth one down, and three are looked through.
#[test]
fn a_folder_that_was_not_looked_through_is_told() {
    let d = Dir::new("lot-deep");
    unit(&d, "SN1.png", 0.30);
    unit(&d, "SN2.png", 0.28);
    std::fs::create_dir_all(d.0.join("tray/a/b/c")).unwrap();
    unit(&d, "tray/a/b/c/SN7.png", 0.10);
    let r = go(&d, LINE);
    assert!(r.code == 5 && r.line("Not checked folder tray").contains("more than 3 folders deep") && r.out.contains("no unit failed. A folder beside them was not looked through"), "{}{}", r.out, r.err);
    assert_eq!(go(&d, &format!("units 2, {LINE}")).code, 0);
    // One folder higher it is found.
    std::fs::rename(d.0.join("tray/a/b/c/SN7.png"), d.0.join("tray/a/b/SN7.png")).unwrap();
    let r = go(&d, LINE);
    assert!(r.code == 5 && r.line("Not checked folder tray").contains("SN7.png"), "{}{}", r.out, r.err);
}

// A folder that this person may not open, one whose names can be read and nothing more, and a link to a folder in such a one.
#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_opened_is_told() {
    use std::os::unix::fs::PermissionsExt;
    let d = Dir::new("lot-shut");
    unit(&d, "SN1.png", 0.30);
    let shut = d.0.join("shut");
    std::fs::create_dir_all(shut.join("inner")).unwrap();
    unit(&d, "shut/inner/SN7.png", 0.10);
    std::os::unix::fs::symlink(shut.join("inner"), d.0.join("link")).unwrap();
    let may = |mode: u32| std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(mode)).unwrap();
    for mode in [0o000, 0o444] {
        may(mode);
        // The administrator may open everything.
        let open = std::fs::metadata(shut.join("inner")).is_ok();
        let r = go(&d, LINE);
        may(0o755);
        for name in ["shut", "link"] {
            assert!(r.code == 5 && r.line(&format!("Not checked folder {name}")).contains(if open { "SN7.png" } else { "cannot be opened" }), "{mode:o}, {name}: {}{}", r.out, r.err);
        }
    }
}

#[test]
fn a_wrong_call_on_a_folder_is_refused() {
    let d = Dir::new("lot-wrong");
    let r = go(&d, LINE);
    assert!(r.code == 2 && r.err.contains("no PNG, TIFF or JPEG lies in this folder"), "{}", r.err);
    unit(&d, "C1.png", 0.30);
    for (line, why) in [
        ("unit 7, whole picture, linear", "the name of its file"),
        ("units none, whole picture, linear", "write it as units 24"),
        ("units 1, units 1, whole picture, linear", "given twice"),
        // The same mistake on every picture is a wrong call.
        ("whole picture, linear, channel green", "has no channels"),
        ("area 90 90 100 100, linear", "outside the picture"),
    ] {
        let r = go(&d, line);
        assert!(r.code == 2 && r.err.contains(why), "{line}: {}{}", r.out, r.err);
    }
    let to = d.0.join("found.csv");
    assert_eq!(wavefront(&["edge", d.0.to_str().unwrap(), "find squares, linear", "--to", to.to_str().unwrap()]).code, 2);
}

// Groups in a lot: the corner mean of the second unit is (0.21 + 0.17) / 2 = 0.19 against 0.2, by hand, and its other limits hold.
#[test]
fn a_lot_is_held_on_its_groups() {
    let d = Dir::new("lot-groups");
    let out = Dir::new("lot-groups-list");
    let list = out.file("regions.csv", "name,x,y,width,height,group\nC,0,0,100,100,centre\nK1,100,0,100,100,corner\nK2,200,0,100,100,corner\n");
    for (name, three) in [("D1.png", [0.30, 0.25, 0.24]), ("D2.png", [0.31, 0.21, 0.17])] {
        let mut p = Drawn::grey(300, 100);
        for (i, f) in three.iter().enumerate() {
            p.edge([100 * i, 0, 100, 100], *f);
        }
        p.save(&d.0.join(name));
    }
    let r = go(&d, &format!("units 2, regions {list}, linear, centre mean mtf50 >= 0.27 cy/px, corner mean mtf50 >= 0.2 cy/px"));
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert_eq!(order(&r), ["FAIL unit D2", "PASS unit D1"]);
    assert!(r.line("FAIL unit D2").contains("corner mean MTF50"), "{}", r.out);
}
